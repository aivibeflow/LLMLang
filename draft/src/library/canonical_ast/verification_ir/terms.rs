//! Non-admitting, solver-independent relational terms. The v2 QF_LIA
//! envelope belongs to its original decoder and is never upgraded here.
//! Integer literals outside the signed-i64/unsigned-u64 wire range are
//! unsupported. Int expressions denote mathematical integers.
use crate::{invalid, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub mod finite;
pub mod scan;

pub const VERSION: &str = "llmlang.relational-obligation/3";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sort {
    Bool,
    Int,
    BV8,
    #[serde(rename = "Array:Bool")]
    Bools,
    #[serde(rename = "Array:Int")]
    Ints,
    #[serde(rename = "Array:BV8")]
    Bytes,
}

impl Sort {
    fn element(self) -> Option<Self> {
        match self {
            Self::Bools => Some(Self::Bool),
            Self::Ints => Some(Self::Int),
            Self::Bytes => Some(Self::BV8),
            _ => None,
        }
    }
}

/// Field order matches canonical sorted keys of the common term grammar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Term {
    pub args: Vec<Term>,
    pub atom: Value,
    pub op: String,
    pub sort: Sort,
}

#[derive(Clone, Copy, PartialEq)]
enum Scope {
    Free,
    Limit,
    Body,
}

impl Term {
    pub fn apply(op: &str, sort: Sort, args: Vec<Self>) -> Self {
        Self {
            args,
            atom: Value::Null,
            op: op.into(),
            sort,
        }
    }

    pub fn symbol(name: &str, sort: Sort) -> Self {
        Self {
            atom: name.into(),
            ..Self::apply("symbol", sort, vec![])
        }
    }

    pub fn integer(value: u64) -> Self {
        Self {
            atom: value.into(),
            ..Self::apply("int", Sort::Int, vec![])
        }
    }

    /// Validate a companion expression against the exact declarations of
    /// an existing typed obligation. Its premises are not assumptions here.
    pub fn validate_in(&self, obligation: &Obligation) -> Result<()> {
        let names = obligation.declarations().iter()
            .map(|(name, sort)| (name.as_str(), *sort)).collect();
        self.validate_symbols(&names)
    }

    pub(super) fn validate_symbols(&self, names: &BTreeMap<&str, Sort>) -> Result<()> {
        self.check(names, Scope::Free, 0).map(|_| ())
    }

    fn check(&self, names: &BTreeMap<&str, Sort>, scope: Scope, depth: usize) -> Result<Sort> {
        use Sort::*;
        let fail = || invalid("unsupported or ill-sorted relational term");
        if depth > 64 {
            return Err(fail());
        }
        let child = |t: &Self, s| t.check(names, s, depth + 1);
        if self.op == "prefix" {
            let [limit, body] = self.args.as_slice() else {
                return Err(fail());
            };
            // One lexical slot, unavailable in the limit. Neither branch may nest.
            if scope != Scope::Free
                || !self.atom.is_null()
                || self.sort != Bool
                || child(limit, Scope::Limit)? != Int
                || child(body, Scope::Body)? != Bool
            {
                return Err(fail());
            }
            return Ok(Bool);
        }
        let sorts = self
            .args
            .iter()
            .map(|t| child(t, scope))
            .collect::<Result<Vec<_>>>()?;
        let valid = match (self.op.as_str(), sorts.as_slice(), self.sort) {
            ("symbol", [], s) => self.atom.as_str().and_then(|n| names.get(n)) == Some(&s),
            ("bool", [], Bool) => self.atom.is_boolean(),
            ("int", [], Int) => self.atom.is_i64() || self.atom.is_u64(),
            _ if !self.atom.is_null() => false,
            ("bound", [], Int) => scope == Scope::Body,
            ("select", [a, Int], s) => a.element() == Some(s),
            ("store", [a, Int, v], s) => *a == s && a.element() == Some(*v),
            ("eq", [a, b], Bool) => a == b && a.element().is_none(),
            ("lt" | "le" | "gt", [Int, Int], Bool) => true,
            ("add" | "sub", [Int, Int], Int) | ("neg", [Int], Int) => true,
            ("mul", [Int, Int], Int) => self.args.iter().any(|t| t.op == "int"),
            ("and" | "or", xs, Bool) => xs.len() >= 2 && xs.iter().all(|s| *s == Bool),
            ("not", [Bool], Bool) | ("implies", [Bool, Bool], Bool) => true,
            ("ite", [Bool, a, b], s @ (Bool | Int)) => *a == s && *b == s,
            _ => false,
        };
        if !valid {
            return Err(fail());
        }
        Ok(self.sort)
    }
}

/// Structural validation only. A valid violation formula conveys no verdict.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Obligation(String, Vec<(String, Sort)>, Vec<Term>, String, Term);

impl Obligation {
    pub fn new(
        declarations: Vec<(String, Sort)>,
        premises: Vec<Term>,
        violation: Term,
    ) -> Result<Self> {
        let q = Self(
            VERSION.into(),
            declarations,
            premises,
            "violation".into(),
            violation,
        );
        q.validate()?;
        Ok(q)
    }

    pub fn declarations(&self) -> &[(String, Sort)] {
        &self.1
    }
    pub fn premises(&self) -> &[Term] {
        &self.2
    }
    pub fn violation(&self) -> &Term {
        &self.4
    }

    fn validate(&self) -> Result<()> {
        if self.0 != VERSION || self.3 != "violation" {
            return Err(invalid("unsupported relational grammar or polarity"));
        }
        let mut names = BTreeMap::new();
        for (name, sort) in &self.1 {
            if name.is_empty()
                || name.as_bytes()[0].is_ascii_digit()
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                || names.insert(name.as_str(), *sort).is_some()
            {
                return Err(invalid("invalid or duplicate relational declaration"));
            }
        }
        for root in self.2.iter().chain([&self.4]) {
            if root.check(&names, Scope::Free, 0)? != Sort::Bool {
                return Err(invalid("expected Boolean obligation root"));
            }
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>> {
        self.validate()?;
        Ok(serde_json::to_vec(self)?)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > 1_000_000 {
            return Err(invalid("oversized relational obligation"));
        }
        let (version, names, premises, polarity, root) = serde_json::from_slice(bytes)?;
        let q = Self(version, names, premises, polarity, root);
        if q.encode()? != bytes {
            return Err(invalid("noncanonical relational obligation"));
        }
        Ok(q)
    }
}

#[cfg(test)]
mod tests;
