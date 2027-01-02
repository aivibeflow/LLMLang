//! Lexical bindings only. Rule identity, signature and edition stay with the
//! enclosing occurrence. No slot is serialized in the scalar-v1 wire format.
use super::{invalid, Result, Sort};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Origin {
    Parameter(u32),
    Payload(u32),
    Result,
}

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Scalar(Sort),
    Slice { exclusive: bool },
    // Reserve the declaration slot during shape inspection. Never readable.
    Opaque,
}

#[derive(Clone, Default)]
pub(super) struct Bindings(BTreeMap<String, (Origin, Kind)>);

impl Bindings {
    pub(super) fn has_opaque(&self) -> bool {
        self.0.values().any(|(_, kind)| matches!(kind, Kind::Opaque))
    }

    pub(super) fn contains(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    // Only called while building the ordered signature, before extending
    // the entry scope with a result or arm-local payload.
    pub(super) fn next_slot(&self) -> Option<u32> {
        self.0.len().try_into().ok()
    }

    pub(super) fn parameter(&mut self, name: &str, kind: Kind) -> Result<()> {
        let slot = self
            .next_slot()
            .ok_or_else(|| invalid("too many contract parameters"))?;
        if self.contains(name) {
            return Err(invalid(format!("duplicate contract parameter {name:?}")));
        }
        self.0.insert(name.into(), (Origin::Parameter(slot), kind));
        Ok(())
    }

    pub(super) fn bind_result(&mut self, sort: Sort) {
        self.0
            .insert("result".into(), (Origin::Result, Kind::Scalar(sort)));
    }

    pub(super) fn payload(&mut self, name: &str, slot: u32, sort: Sort) -> Result<()> {
        if self.contains(name) {
            return Err(invalid("pattern captures a contract parameter"));
        }
        self.0
            .insert(name.into(), (Origin::Payload(slot), Kind::Scalar(sort)));
        Ok(())
    }

    pub(super) fn scalar(&self, name: &str) -> Option<(Origin, Sort)> {
        match *self.0.get(name)? {
            (origin, Kind::Scalar(sort)) => Some((origin, sort)),
            _ => None,
        }
    }

    pub(super) fn slice(&self, name: &str) -> Option<(u32, bool)> {
        match *self.0.get(name)? {
            (Origin::Parameter(slot), Kind::Slice { exclusive }) => Some((slot, exclusive)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract_frontend::{clauses, compile, compile_scoped, Term};
    use serde_json::json;

    #[test]
    fn legacy_identity_and_scope_are_stable() {
        let data = json!({
            "parameters":[["z","U8"],["len","USize"]], "returns":"USize",
            "requires":["len >= z"],"ensures":["result == len"],"errors":{}
        });
        let contract = compile(&data).unwrap();
        assert_eq!(
            contract.hash,
            "sha256:8a4299d6edeb4cec474834407274906eb5893498c76bbaad013646c900322176"
        );
        assert_eq!(
            contract.ir["requires"][0]["args"][0],
            json!({"op":"variable","type":"Int","name":"len"})
        );
        assert!(compile_scoped(&data, false).is_err());
        for (field, bad) in [
            ("requires", json!(["len(z) >= z"])),
            ("requires", json!(["result >= z"])),
            ("errors", json!({"E":["result == z"]})),
            (
                "parameters",
                json!([["z", "U8"], ["len", "USize"], ["z", "U8"]]),
            ),
            ("parameters", json!([["z", "U8"], ["len", "Bool"]])),
            ("parameters", json!([["z", "U8"], ["len", "ByteSlice"]])),
            (
                "parameters",
                json!([["z", "U8"], ["len", "USize"], ["result", "I64"]]),
            ),
            (
                "parameters",
                json!([["z", "U8"], ["len", "USize"], ["quotient", "I64"]]),
            ),
        ] {
            let mut changed = data.clone();
            changed[field] = bad;
            assert!(compile(&changed).is_err(), "{changed}");
        }
    }

    #[test]
    fn ordinary_clauses_retain_slot_and_result_origin_before_encoding() {
        let mut symbols = Bindings::default();
        symbols.parameter("z", Kind::Scalar(Sort::Int)).unwrap();
        symbols.parameter("a", Kind::Scalar(Sort::Bool)).unwrap();
        symbols.bind_result(Sort::Bool);
        let ts = clauses(&json!(["a == result"]), &symbols, "ensures").unwrap();
        let Term::Apply("==", _, args, _) = &ts[0] else {
            panic!()
        };
        assert!(matches!(
            args[..],
            [
                Term::Variable(_, Sort::Bool, Origin::Parameter(1)),
                Term::Variable(_, Sort::Bool, Origin::Result)
            ]
        ));
    }
}
