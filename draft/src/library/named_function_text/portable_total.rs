//! Closed portable total helpers used by pthread policy and integer formatting.
use super::{ordinary_scalar, AstEnvelope, NamedFunctionText, ScalarCallableForm};
use crate::{invalid, FunctionSignature, Result};
use serde_json::Value;

fn decision(signature: &str) -> Option<(&'static str, &'static str)> {
    match signature {
        "(handle_present: Bool, entry_present: Bool, has_attributes: Bool) -> I32" => Some((
            "dd68274c677e97feefb24002279d701fffdfd5bbd332e4ba5076973980cc3017",
            "{ if handle_present { if entry_present { if has_attributes { return 95i32; } return 0i32; } } return 22i32; }",
        )),
        "(self_join: Bool) -> I32" => Some((
            "1970e582b51666af6e4e523a12c677a6fe67443d9b8bed875fa80bcca2655fd8",
            "{ if self_join { return 35i32; } return 3i32; }",
        )),
        "(status: I32, output_present: Bool) -> Bool" => Some((
            "49c248a72ff77b4ba03f3145f657e98c7b3c4768e1be590860212c031848725b",
            "{ if output_present { return (status == 0i32); } return false; }",
        )),
        "(value: I64) -> U64" => Some((
            "eea5b395009280156a98d0da9c72acea74ec36aa63b100b049050a65b47c53c3",
            "{ if (value >= 0) { let nonnegative: U64 = value; return nonnegative; } let one_less: U64 = (0 - (value + 1)); return (one_less + 1u64); }",
        )),
        _ => None,
    }
}

fn replay(signature: &str, contract: &str, text: &str) -> Result<Value> {
    let (pin, inner) =
        decision(signature).ok_or_else(|| invalid("unknown portable total helper"))?;
    if contract != pin || text != format!("{{ total_scalar({inner}) }}") {
        return Err(invalid("changed portable total helper contract or source"));
    }
    let mut envelope: AstEnvelope =
        serde_json::from_value(ordinary_scalar::replay(signature, inner, &[])?)?;
    envelope.body = envelope
        .body
        .with_callable_form(ScalarCallableForm::Total)?;
    Ok(serde_json::to_value(envelope)?)
}

impl NamedFunctionText {
    pub fn from_portable_total(
        owner: &str,
        signature: &FunctionSignature,
        contract: &str,
        ir: &Value,
    ) -> Result<(Self, Value)> {
        let prototype = ordinary_scalar::signature_text(signature)?;
        let required = if prototype == "(value: I64) -> U64" {
            "stdlib"
        } else {
            "libc"
        };
        if owner != required {
            return Err(invalid("wrong portable total helper owner"));
        }
        let (_, inner) = decision(&prototype).ok_or_else(|| invalid("unknown portable total helper"))?;
        let ordinary = ordinary_scalar::replay(&prototype, inner, &[])?;
        let rendered = ordinary_scalar::render_named(ir, &ordinary)?;
        let text = format!("{{ total_scalar({rendered}) }}");
        let body = replay(&prototype, contract, &text)?;
        let mut named = Self::from_ordinary_scalar(ir, signature, &ordinary)?
            .ok_or_else(|| invalid("missing portable total helper text"))?;
        named.text = text;
        Ok((named, body))
    }

    pub(super) fn portable_total(&self, signature: &str, contract: &str) -> Result<Option<Value>> {
        if !self.text.starts_with("{ total_scalar(") {
            return Ok(None);
        }
        if !self.scalar_references.is_empty() {
            return Err(invalid("portable total helper cannot have calls"));
        }
        replay(signature, contract, &self.text).map(Some)
    }
}
