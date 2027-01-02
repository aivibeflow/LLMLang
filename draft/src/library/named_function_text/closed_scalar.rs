//! Closed scalar proof forms use the ordinary statement grammar under the
//! payload signature. Only the proof and checked arithmetic see this signature.
//! The stored prototype, public ABI and function identity retain the wrapper.
use super::{ordinary_scalar, AstEnvelope, NamedFunctionText, ScalarBody, ScalarCallableForm};
use crate::{canonical_ast::AST_ENCODING_VERSION, invalid, FunctionSignature, Result};
use serde_json::Value;
use std::borrow::Cow;

fn payload_signature(
    signature: FunctionSignature,
    form: ScalarCallableForm,
) -> Result<FunctionSignature> {
    let body = match form {
        ScalarCallableForm::Total => signature,
        ScalarCallableForm::OverflowOption => signature.arithmetic_option_payload()?,
        _ => return Err(invalid("expected a closed scalar proof form")),
    };
    // Check the original qualifiers. Ordinary scalar text also supports
    // erased entry prototypes, which are not valid in a closed proof form.
    body.clone().into_scalar()?;
    Ok(body)
}

impl NamedFunctionText {
    pub fn from_closed_scalar(
        signature: &FunctionSignature,
        ir: &Value,
        projected: ScalarBody,
    ) -> Result<(Self, Value)> {
        let form = projected.callable_form;
        let payload = payload_signature(signature.clone(), form)?;
        let ordinary = AstEnvelope {
            encoding_version: AST_ENCODING_VERSION,
            body: projected
                .clone()
                .with_callable_form(ScalarCallableForm::Ordinary)?,
        };
        let mut named = Self::from_ordinary_scalar(ir, &payload, &serde_json::to_value(ordinary)?)?
            .ok_or_else(|| invalid("closed scalar statements require reversible scalar text"))?;
        named.text = match form {
            ScalarCallableForm::Total => format!("{{ total_scalar({}) }}", named.text),
            ScalarCallableForm::OverflowOption => {
                let expression = named
                    .text
                    .strip_prefix("{ return ")
                    .and_then(|v| v.strip_suffix("; }"))
                    .ok_or_else(|| invalid("expected a single checked arithmetic return"))?;
                format!("{{ return try_arithmetic({expression}); }}")
            }
            _ => unreachable!(),
        };
        let expected = serde_json::to_value(AstEnvelope {
            encoding_version: AST_ENCODING_VERSION,
            body: projected,
        })?;
        let prototype = crate::function_signature_text(&signature.typed)?;
        if named.closed_scalar(&prototype)?.as_ref() != Some(&expected) {
            return Err(invalid("closed scalar text changes its checked body"));
        }
        named.scalar_signature = Some(prototype);
        Ok((named, expected))
    }

    pub(super) fn closed_scalar(&self, signature: &str) -> Result<Option<Value>> {
        let (form, inner) = if let Some(inner) = self.text.strip_prefix("{ total_scalar(") {
            let block = inner
                .strip_suffix(") }")
                .ok_or_else(|| invalid("invalid total scalar wrapper"))?;
            (ScalarCallableForm::Total, Cow::Borrowed(block))
        } else if let Some(inner) = self.text.strip_prefix("{ return try_arithmetic(") {
            let expr = inner
                .strip_suffix("); }")
                .ok_or_else(|| invalid("invalid arithmetic option wrapper"))?;
            (
                ScalarCallableForm::OverflowOption,
                Cow::Owned(format!("{{ return {expr}; }}")),
            )
        } else {
            return Ok(None);
        };
        if !self.scalar_references.is_empty()
            || self.record_field_type.is_some()
            || self.record_constructor_type_hash.is_some()
        {
            return Err(invalid(
                "closed scalar cannot retain call or record references",
            ));
        }
        let payload = payload_signature(ordinary_scalar::stored_signature(signature)?, form)?;
        let prototype = crate::function_signature_text(&payload.typed)?;
        let mut envelope: AstEnvelope =
            serde_json::from_value(ordinary_scalar::replay(&prototype, &inner, &[])?)?;
        envelope.body = envelope.body.with_callable_form(form)?;
        Ok(Some(serde_json::to_value(envelope)?))
    }
}
