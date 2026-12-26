//! Closed comparison of the complete portable validator with its original call pins.

use super::{
    frame_validator, AstEnvelope, ScalarBody, ACTIVE_BOOTSTRAP_CAPACITY,
    ACTIVE_BOOTSTRAP_FRAME_LAYOUT, ACTIVE_BOOTSTRAP_SIGNED_READ, ACTIVE_BOOTSTRAP_STRIDE,
    ARCHIVED_BOOTSTRAP_CAPACITY, ARCHIVED_BOOTSTRAP_SIGNED_READ, ARCHIVED_BOOTSTRAP_STRIDE,
    AST_ENCODING_VERSION, BOOTSTRAP_LENGTH_CONTRACT,
};
use crate::{invalid, Result};
use serde_json::{json, Value};

pub(crate) const KIND: &str = "archived_frame_validator_comparison";
pub const ARCHIVED_LAYOUT: &str =
    "5719c493aed854c2dff5b4cdd11f541cdacd00f8639f7f709dac159558f0f274";
pub const PROVIDERS: [(&str, &str); 4] = [
    (ARCHIVED_BOOTSTRAP_CAPACITY, ACTIVE_BOOTSTRAP_CAPACITY),
    (ARCHIVED_LAYOUT, ACTIVE_BOOTSTRAP_FRAME_LAYOUT),
    (ARCHIVED_BOOTSTRAP_STRIDE, ACTIVE_BOOTSTRAP_STRIDE),
    (ARCHIVED_BOOTSTRAP_SIGNED_READ, ACTIVE_BOOTSTRAP_SIGNED_READ),
];

/// Restore the four original references in the complete checked typed structure.
///
/// The ordinary projector recognizes the canonical structure under its current
/// provider identities. The comparison records every archived call occurrence.
pub fn comparison_body(body: &ScalarBody) -> Result<Value> {
    frame_validator::checked_calls(body)?;
    let mut archived = serde_json::to_value(body)?;
    replace_pins(
        &mut archived,
        PROVIDERS.map(|(stored, normalized)| (normalized, stored)),
    )?;
    Ok(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": {
            "kind": KIND,
            "validator": archived,
        }
    }))
}

/// Validate the archival reference substitutions and the complete typed validator together.
pub(crate) fn canonical_body(ast: &Value) -> Result<Value> {
    let mut normalized = ast["body"]["validator"].clone();
    replace_pins(&mut normalized, PROVIDERS)?;
    let envelope: AstEnvelope = serde_json::from_value(json!({
        "encoding_version": AST_ENCODING_VERSION,
        "body": normalized,
    }))?;
    let reconstructed = comparison_body(&envelope.body)?;
    if reconstructed != *ast {
        return Err(invalid("noncanonical archived frame validator comparison"));
    }
    Ok(reconstructed)
}

/// Substitute only exact direct-call references, preserving signatures and operands.
fn replace_pins(value: &mut Value, pins: [(&str, &str); 4]) -> Result<()> {
    if value["kind"] == "direct_call" {
        let reference = &mut value["reference"];
        let replacement = pins
            .iter()
            .find_map(|(from, to)| {
                (reference["impl_hash"] == *from
                    && reference["required_contract_hash"] == BOOTSTRAP_LENGTH_CONTRACT)
                    .then_some(*to)
            })
            .ok_or_else(|| {
                invalid("archived frame validator requires exact checked provider pins")
            })?;
        reference["impl_hash"] = json!(replacement);
    }
    match value {
        Value::Array(items) => {
            for item in items {
                replace_pins(item, pins)?;
            }
        }
        Value::Object(fields) => {
            for child in fields.values_mut() {
                replace_pins(child, pins)?;
            }
        }
        _ => {}
    }
    Ok(())
}
