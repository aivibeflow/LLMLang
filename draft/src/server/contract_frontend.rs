//! Parse and normalize the scalar-v1 contract expressions emitted in proof receipts.

use super::{scalar_backend::valid_identifier, Result, ServerError};
use num_bigint::BigUint;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{borrow::Cow, collections::BTreeMap};

mod bindings;
pub(crate) mod integer_domain;
use bindings::{Bindings, Kind, Origin};
pub mod outcome_effect;

const MAX_NESTING: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Bool,
    Int,
}

impl Sort {
    fn name(self) -> &'static str {
        match self {
            Self::Bool => "Bool",
            Self::Int => "Int",
        }
    }

    fn from_type(kind: &str) -> Result<Self> {
        match kind {
            "Bool" => Ok(Self::Bool),
            "I8" | "I16" | "I32" | "I64" | "U8" | "U16" | "U32" | "U64" | "USize" => Ok(Self::Int),
            _ => Err(invalid(format!(
                "unsupported scalar contract type {kind:?}"
            ))),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
enum Term {
    Bool(bool),
    Int(String),
    Variable(String, Sort, Origin),
    EntryLength(String, u32),
    Apply(&'static str, Sort, Vec<Term>, usize),
}

impl Term {
    fn sort(&self) -> Sort {
        match self {
            Self::Bool(_) => Sort::Bool,
            Self::EntryLength(..) => Sort::Int,
            Self::Int(_) => Sort::Int,
            Self::Variable(_, sort, _) | Self::Apply(_, sort, _, _) => *sort,
        }
    }

    fn apply(op: &'static str, expected: Sort, output: Sort, operands: Vec<Term>) -> Result<Self> {
        if let Some(bad) = operands.iter().find(|operand| operand.sort() != expected) {
            let expected = if expected == Sort::Int {
                "I64"
            } else {
                expected.name()
            };
            let actual = if bad.sort() == Sort::Int {
                "I64"
            } else {
                bad.sort().name()
            };
            return Err(invalid(format!(
                "contract operand must be {expected}, got {actual}"
            )));
        }
        let operands = if matches!(op, "and" | "or") {
            operands
                .into_iter()
                .flat_map(|term| match term {
                    Self::Apply(nested, _, operands, _) if nested == op => operands,
                    term => vec![term],
                })
                .collect()
        } else {
            operands
        };
        let depth = operands.iter().map(Self::depth).max().unwrap_or(0) + 1;
        if depth > MAX_NESTING {
            return Err(invalid("scalar contract expression nesting limit exceeded"));
        }
        Ok(Self::Apply(op, output, operands, depth))
    }

    fn depth(&self) -> usize {
        match self {
            Self::Apply(_, _, _, depth) => *depth,
            _ => 1,
        }
    }

    fn canonical(&self) -> String {
        match self {
            Self::EntryLength(name, _) => format!("len({name})"),
            Self::Bool(true) => "True".into(),
            Self::Bool(false) => "False".into(),
            Self::Int(value) | Self::Variable(value, _, _) => value.clone(),
            Self::Apply(op, _, operands, _) => {
                let canonical = operands.iter().map(Self::canonical).collect::<Vec<_>>();
                match *op {
                    "not" => format!("(not {})", canonical[0]),
                    "negate" => format!("(-{})", canonical[0]),
                    "quotient" => format!("quotient({})", canonical.join(",")),
                    op => format!("({})", canonical.join(&format!(" {op} "))),
                }
            }
        }
    }

    fn ir(&self) -> Value {
        match self {
            Self::EntryLength(name, _) => json!({"op":"entry_len","type":"Int","name":name}),
            Self::Bool(value) => json!({"op":"literal", "type":"Bool", "value":value}),
            Self::Int(value) => json!({"op":"literal", "type":"Int", "value":value}),
            Self::Variable(name, sort, _) => json!({"op":"variable", "type":sort.name(), "name":name}),
            Self::Apply(op, sort, operands, _) => json!({
                "op":op, "type":sort.name(), "args":operands.iter().map(Self::ir).collect::<Vec<_>>(),
            }),
        }
    }
}

fn invalid(message: impl Into<String>) -> ServerError {
    ServerError::new("ValidationFailed", message)
}

// Preserve the layout accepted by the predicate expression grammar. Comments
// and physical line continuations do not contribute to the contract IR.
pub(super) fn expression_layout(source: &str) -> Result<Cow<'_, str>> {
    let bad_layout = || invalid("invalid contract expression layout");
    if source.as_bytes().contains(&b'\x0b') {
        return Err(bad_layout());
    }
    if !source.contains(['#', '\\', '\n', '\r', '\x0c']) {
        if source.starts_with([' ', '\t']) {
            return Err(bad_layout());
        }
        return Ok(Cow::Borrowed(source));
    }

    let normalized = source.replace("\r\n", "\n").replace('\r', "\n");
    let mut bytes = normalized.bytes().peekable();
    let mut result = Vec::with_capacity(normalized.len());
    let mut parentheses = 0_usize;
    let mut has_tokens = false;
    let mut finished = false;
    let mut at_start = true;
    let mut indented = false;
    let mut continued = false;
    while let Some(byte) = bytes.next() {
        match byte {
            b'#' => while bytes.next_if(|next| *next != b'\n').is_some() {},
            b'\\' if bytes.next_if_eq(&b'\n').is_some() => {
                at_start = true;
                indented = false;
                continued = true;
                result.push(b' ');
            }
            b'\n' => {
                if parentheses == 0 && has_tokens {
                    finished = true;
                }
                at_start = true;
                indented = false;
                continued = false;
                result.push(b' ');
            }
            b' ' | b'\t' | b'\x0c' => {
                if at_start {
                    indented = byte != b'\x0c';
                }
                result.push(byte);
            }
            _ => {
                if finished || (at_start && parentheses == 0 && indented && !continued) {
                    return Err(bad_layout());
                }
                if byte == b'(' {
                    parentheses += 1;
                } else if byte == b')' {
                    parentheses = parentheses.saturating_sub(1);
                }
                has_tokens = true;
                at_start = false;
                result.push(byte);
            }
        }
    }
    Ok(Cow::Owned(
        String::from_utf8(result).expect("contract layout preserves UTF-8"),
    ))
}

fn token_prefix(source: &str) -> Option<(&str, &str)> {
    let source = source.trim_start_matches(|character: char| character.is_ascii_whitespace());
    let first = *source.as_bytes().first()?;
    let size = if first.is_ascii_alphanumeric() || first == b'_' {
        source
            .bytes()
            .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            .count()
    } else if matches!(first, b'=' | b'!' | b'<' | b'>') && source.as_bytes().get(1) == Some(&b'=')
    {
        2
    } else {
        source.chars().next()?.len_utf8()
    };
    Some(source.split_at(size))
}

struct Parser<'a, 'b> {
    remaining: &'a str,
    next: Option<&'a str>,
    symbols: &'b Bindings,
    entry_lengths: bool,
}

impl<'a, 'b> Parser<'a, 'b> {
    fn new(source: &'a str, symbols: &'b Bindings) -> Self {
        let mut parser = Self {
            remaining: source,
            next: None,
            entry_lengths: false,
            symbols,
        };
        parser.take();
        parser
    }

    fn take(&mut self) -> Option<&'a str> {
        let previous = self.next.take();
        if let Some((token, tail)) = token_prefix(self.remaining) {
            self.next = Some(token);
            self.remaining = tail;
        }
        previous
    }

    fn eat(&mut self, token: &str) -> bool {
        if self.next == Some(token) {
            self.take();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, token: &str) -> Result<()> {
        self.eat(token)
            .then_some(())
            .ok_or_else(|| invalid(format!("expected {token:?} in scalar contract expression")))
    }

    fn expression(&mut self, precedence: u8, depth: usize) -> Result<Term> {
        if depth > MAX_NESTING {
            return Err(invalid("scalar contract expression nesting limit exceeded"));
        }
        let mut result = match self.take() {
            Some("not") if precedence <= 3 => Term::apply(
                "not",
                Sort::Bool,
                Sort::Bool,
                vec![self.expression(3, depth + 1)?],
            )?,
            Some("-") => Term::apply(
                "negate",
                Sort::Int,
                Sort::Int,
                vec![self.expression(7, depth + 1)?],
            )?,
            Some("(") => {
                let nested = self.expression(0, depth + 1)?;
                self.expect(")")?;
                nested
            }
            Some("True") => Term::Bool(true),
            Some("False") => Term::Bool(false),
            Some("len") if self.entry_lengths && self.next == Some("(") => {
                self.expect("(")?;
                let name = self.take().ok_or_else(|| invalid("missing slice"))?;
                let (slot, _) = self.symbols.slice(name)
                    .ok_or_else(|| invalid("expected borrowed byte slice"))?;
                self.expect(")")?;
                Term::EntryLength(name.to_owned(), slot)
            }
            Some("quotient") => {
                self.expect("(")?;
                let left = self.expression(0, depth + 1)?;
                self.expect(",")?;
                let right = self.expression(0, depth + 1)?;
                self.eat(",");
                self.expect(")")?;
                Term::apply("quotient", Sort::Int, Sort::Int, vec![left, right])?
            }
            Some(raw) if raw.as_bytes().first().is_some_and(u8::is_ascii_digit) => {
                Term::Int(parse_int(raw)?)
            }
            Some(name) => {
                let (origin, sort) = self.symbols.scalar(name)
                    .ok_or_else(|| invalid(format!("unbound contract operand {name:?}")))?;
                Term::Variable(name.to_owned(), sort, origin)
            }
            None => return Err(invalid("expected a scalar contract operand")),
        };
        while let Some((binding, op)) = self.next.and_then(binary_operator) {
            if binding < precedence {
                break;
            }
            self.take();
            if binding == 4 {
                let mut comparisons = Vec::new();
                let mut left = result;
                let mut comparison = op;
                loop {
                    let right = self.expression(binding + 1, depth + 1)?;
                    let sort = if matches!(comparison, "==" | "!=") {
                        left.sort()
                    } else {
                        Sort::Int
                    };
                    comparisons.push(Term::apply(
                        comparison,
                        sort,
                        Sort::Bool,
                        vec![left, right.clone()],
                    )?);
                    match self.next.and_then(binary_operator) {
                        Some((4, next)) => {
                            self.take();
                            left = right;
                            comparison = next;
                        }
                        _ => break,
                    }
                }
                result = if comparisons.len() == 1 {
                    comparisons.pop().unwrap()
                } else {
                    Term::apply("and", Sort::Bool, Sort::Bool, comparisons)?
                };
            } else {
                let right = self.expression(binding + 1, depth + 1)?;
                let sort = if binding <= 2 { Sort::Bool } else { Sort::Int };
                result = Term::apply(op, sort, sort, vec![result, right])?;
            }
        }
        Ok(result)
    }
}

fn binary_operator(token: &str) -> Option<(u8, &'static str)> {
    Some(match token {
        "or" => (1, "or"),
        "and" => (2, "and"),
        "==" => (4, "=="),
        "!=" => (4, "!="),
        "<" => (4, "<"),
        "<=" => (4, "<="),
        ">" => (4, ">"),
        ">=" => (4, ">="),
        "+" => (5, "+"),
        "-" => (5, "-"),
        "*" => (6, "*"),
        _ => return None,
    })
}

pub(super) fn parse_int(raw: &str) -> Result<String> {
    let (radix, digits) =
        if let Some(digits) = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")) {
            (16, digits.strip_prefix('_').unwrap_or(digits))
        } else if let Some(digits) = raw.strip_prefix("0o").or_else(|| raw.strip_prefix("0O")) {
            (8, digits.strip_prefix('_').unwrap_or(digits))
        } else if let Some(digits) = raw.strip_prefix("0b").or_else(|| raw.strip_prefix("0B")) {
            (2, digits.strip_prefix('_').unwrap_or(digits))
        } else {
            (10, raw)
        };
    if digits.is_empty()
        || digits.starts_with('_')
        || digits.ends_with('_')
        || digits.contains("__")
    {
        return Err(invalid("invalid scalar contract integer literal"));
    }
    let digits = digits
        .bytes()
        .filter(|byte| *byte != b'_')
        .collect::<Vec<_>>();
    if radix == 10 && digits.first() == Some(&b'0') && digits.iter().any(|byte| *byte != b'0') {
        return Err(invalid(
            "leading zeros are not permitted in decimal contract literals",
        ));
    }
    BigUint::parse_bytes(&digits, radix)
        .map(|integer| integer.to_str_radix(10))
        .ok_or_else(|| invalid("invalid scalar contract integer literal"))
}

fn clauses(data: &Value, symbols: &Bindings, context: &str) -> Result<Vec<Term>> {
    data.as_array()
        .ok_or_else(|| invalid(format!("{context} must be an array of expressions")))?
        .iter()
        .map(|clause| {
            let source = clause
                .as_str()
                .ok_or_else(|| invalid(format!("{context} expressions must be strings")))?;
            let layout = expression_layout(source)?;
            let mut parser = Parser::new(&layout, symbols);
            let expression = parser.expression(0, 0).map_err(|error| {
                invalid(format!(
                    "invalid scalar contract expression {source:?}: {}",
                    error.message
                ))
            })?;
            if parser.next.is_some() {
                return Err(invalid(format!(
                    "invalid scalar contract expression {source:?}"
                )));
            }
            if expression.sort() != Sort::Bool {
                return Err(invalid(format!("{context} expressions must be Bool")));
            }
            Ok(expression)
        })
        .collect()
}

pub(super) struct Contract {
    pub hash: String,
    pub ir: Value,
}

// Slice projections are recognized only in call position.
fn reserved_parameter(name: &str) -> bool {
    matches!(name, "result" | "quotient")
}

pub(super) fn compile(data: &Value) -> Result<Contract> {
    compile_scoped(data, true)
}

/// A sum return has no scalar name in the source predicate language.
pub(super) fn compile_scoped(data: &Value, scalar_result: bool) -> Result<Contract> {
    let params = data["parameters"]
        .as_array()
        .ok_or_else(|| invalid("expected ordered contract parameters"))?;
    let mut symbols = Bindings::default();
    let mut parameter_ir = Vec::new();
    for parameter in params {
        let name = parameter[0]
            .as_str()
            .ok_or_else(|| invalid("expected contract parameter name"))?;
        if reserved_parameter(name) {
            return Err(invalid(format!(
                "reserved contract parameter name {name:?}"
            )));
        }
        let kind = parameter[1]
            .as_str()
            .ok_or_else(|| invalid("expected contract parameter type"))?;
        symbols.parameter(name, Kind::Scalar(Sort::from_type(kind)?))?;
        parameter_ir.push(json!({"name": name, "type": kind}));
    }
    let returns = data["returns"]
        .as_str()
        .ok_or_else(|| invalid("expected contract result type"))?;
    let mut result_symbols = symbols.clone();
    if scalar_result {
        result_symbols.bind_result(Sort::from_type(returns)?);
    }
    let requires = clauses(&data["requires"], &symbols, "requires")?;
    let ensures = clauses(&data["ensures"], &result_symbols, "ensures")?;
    let errors = data["errors"]
        .as_object()
        .ok_or_else(|| invalid("expected declared contract errors"))?
        .iter()
        .map(|(name, guards)| {
            if !valid_identifier(name) {
                return Err(invalid(format!("invalid contract error name {name:?}")));
            }
            Ok((name, clauses(guards, &symbols, &format!("error {name}"))?))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    let canonical_clauses = |terms: &[Term]| terms.iter().map(Term::canonical).collect::<Vec<_>>();
    let ir_clauses = |terms: &[Term]| terms.iter().map(Term::ir).collect::<Vec<_>>();
    let canonical = json!({
        "parameters": params, "returns": returns, "requires": canonical_clauses(&requires),
        "ensures": canonical_clauses(&ensures), "profile": "scalar-v1",
        "errors": errors.iter().map(|(name, guards)| json!([name, canonical_clauses(guards)])).collect::<Vec<_>>(),
    });
    let bytes = serde_json::to_vec(&canonical)?;
    let mut digest = Sha256::new();
    digest.update(b"LLMLang Contract IR\x00");
    digest.update(&bytes);
    let hash = format!("sha256:{:x}", digest.finalize());
    let ir = json!({
        "schema":"llmlang-contract-ir/scalar-v1", "parameters": parameter_ir, "returns": returns,
        "requires": ir_clauses(&requires), "ensures": ir_clauses(&ensures),
        "errors": errors.iter().map(|(name, guards)| (name, ir_clauses(guards))).collect::<BTreeMap<_, _>>(),
    });
    Ok(Contract { hash, ir })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contract_layout_preserves_canonical_identity() {
        let contract = |expression| {
            json!({
                "parameters": [["value", "I64"]],
                "returns": "I64",
                "ensures": [expression],
                "requires": [],
                "errors": {},
            })
        };
        let plain = compile(&contract("result == value")).unwrap();
        for expression in [
            "result == value # checksum",
            "(result\n == value)",
            concat!("result == ", "\\", "\n value"),
            "  # explanation\nresult == value",
        ] {
            assert_eq!(compile(&contract(expression)).unwrap().hash, plain.hash);
        }
        for expression in [
            "  result == value",
            "result\n == value",
            "result == value\nTrue",
        ] {
            assert!(compile(&contract(expression)).is_err());
        }
    }
}
