//! Protocol conformance verification (plan-classes.md C09).
//!
//! The structural conformance surface (total provider map in slot order,
//! restricted `Self` placement, callable compatibility, platform
//! independence) is validated at authoring and at graph load by the library
//! ([`llmlang_spg`]). This module carries the one duty that needs a proof:
//! the provided/public contract refinement of every provider (ADR-054:
//! "prove the provided operation contract refines the slot contract").
//!
//! The refinement proof runs over the scalar projection of the provider
//! signature through the independent floating-job machinery: slot public
//! contracts may refer to concrete other arguments and results, never to the
//! receiver's implementation-specific representation, so the receiver
//! (and any record argument) drops out of the job signature and any rule
//! that names it reports unsupported — fail-closed, per the verifier
//! policy. A provider whose provided contract equals the slot contract is
//! discharged by the provider's own body conformance; a provider with state
//! duties is verified with its known receiver revision by the C05 state
//! route (its obligations ride the concrete revision), so this module adds
//! only the refinement duty over the substituted receiver revision.

use super::{Package, ServerError};
use serde_json::{json, Value};

/// Whether the implementation provides a slot of any staged protocol
/// implementation. Missing protocol tables (an earlier-profile package)
/// carry no providers.
pub(super) fn is_provider(package: &Package, impl_hash: &str) -> bool {
    package
        .tables
        .get("protocol_implementations")
        .is_some_and(|rows| {
            rows.values().any(|row| {
                row["providers"]
                    .as_array()
                    .is_some_and(|providers| {
                        providers
                            .iter()
                            .any(|provider| provider["impl_hash"].as_str() == Some(impl_hash))
                    })
            })
        })
}

/// Normalize one scalar type name to the refinement profile's verifier kind,
/// or `None` for a type outside the profile (record references, borrow
/// descriptors, and unknown names drop out and fail closed if a rule names
/// them).
fn scalar_kind(kind: &Value) -> Option<Value> {
    let name = kind.as_str()?;
    match name {
        "ExitStatus" => Some(json!("I32")),
        "Bool" | "I8" | "I16" | "I32" | "I64" | "U8" | "U16" | "U32" | "U64" | "F16" | "F32"
        | "F64" | "F80" | "F8E4M3FN" | "F8E5M2" => Some(json!(name)),
        _ => None,
    }
}

/// Build the refinement job for one provider against its slot's public
/// contract. The job runs through the floating machinery over the scalar
/// projection of the provider signature: the receiver and record arguments
/// drop out, and a rule naming a dropped argument is unsupported by the
/// backend's parser (fail-closed). A provider whose result is not scalar has
/// no supported refinement profile in this slice.
pub(super) fn refinement_job(
    package: &Package,
    provider: &str,
    public: &str,
) -> std::result::Result<Value, ServerError> {
    let row = &package.tables["functions"][provider];
    let signature = package
        .function_signature(row)
        .map_err(|error| ServerError::new("UnsupportedProfile", error.to_string()))?;
    let mut parameters = Vec::new();
    for parameter in signature.typed["parameters"].as_array().unwrap_or(&Vec::new()) {
        let kind = scalar_kind(&parameter["type"]);
        // The `self` receiver and record arguments drop out of the job
        // signature; rules naming them report unsupported.
        if let Some(kind) = kind {
            parameters.push(json!({"name": parameter["name"], "type": kind}));
        }
    }
    let result = scalar_kind(&signature.typed["result"]).ok_or_else(|| {
        ServerError::new(
            "UnsupportedProfile",
            "the refinement profile proves scalar provider results; a protocol slot \
             with a record result needs its own refinement design",
        )
    })?;
    let provided = row["provided_contract_hash"].as_str().unwrap_or_default();
    let rules = |contract: &str| {
        package.tables["contract_rules"]
            .values()
            .filter(|rule| {
                rule["contract_hash"].as_str() == Some(contract)
                    && rule["kind"] != super::process_contract::KIND
            })
            .cloned()
            .collect::<Vec<_>>()
    };
    Ok(json!({
        "kind": "public_refinement",
        "implementation_hash": provider,
        "contract_hash": public,
        "provided_contract_hash": provided,
        "signature": {"parameters": parameters, "result": result},
        "provided_rules": rules(provided),
        "required_rules": rules(public),
    }))
}
