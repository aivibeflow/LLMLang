//! Check the narrow File.dispose call obligation under the approved close premise.

use super::{AcquisitionOutcome, AdmittedAcquisition, Checker};
use crate::{changes, hash, native, obligations::{self, ResolvedCall}, syscall_contracts, validation, Result};
use llmlang_spg::{semantic_identity::SemanticFunction, Manifest};
use serde_json::{json, Value};

/// Derive the call obligation and check only the reviewed, rule-free contract fragment.
pub(crate) fn compatibility(
    manifest: &Manifest, candidate: &SemanticFunction, release: &ResolvedCall,
    rust: &Value, close: &Value, native_return_hash: &str,
) -> Result<Value> {
    let (id, row) = obligations::compatibility_row(manifest, &candidate.impl_hash,
        &candidate.provided_contract_hash, &release.required_contract_hash, release)?;
    let empty = changes::contract_identity(manifest, "function", &Value::Null, std::iter::empty())?;
    if candidate.provided_contract_hash != empty || release.required_contract_hash != empty {
        return Ok(json!({"status": "UNCHECKED", "obligation_hash": id, "row": row,
            "reason": "File cleanup comparison covers only exact rule-free function contracts"}));
    }
    if rust["status"] != "CHECKED_RUST_COMPARISON" || rust["caller_impl_hash"] != candidate.impl_hash
        || rust["release"] != serde_json::to_value(release)?
        || close["status"] != "CONDITIONAL" || close["implementation_hash"] != release.callee_impl_hash
        || !syscall_contracts::is_recorded_close_effect(&close["correspondence"]["conditional_descriptor"])?
    {
        return Err(validation("File cleanup compatibility requires the checked caller and the exact conditional close"));
    }
    llmlang_spg::check_hash(native_return_hash).map_err(validation)?;
    let premise_hash = |value: &Value| {
        let id = value.as_str().ok_or_else(|| validation("missing exact File cleanup evidence identity"))?;
        llmlang_spg::check_hash(id).map_err(validation)?;
        Ok::<_, crate::ServerError>(id.to_owned())
    };
    let primitive = close["primitive_contract_hash"].as_str()
        .ok_or_else(|| validation("missing File close primitive contract identity"))?;
    let primitive_digest = primitive.strip_prefix("sha256:")
        .ok_or_else(|| validation("File close primitive contract requires its registered digest form"))?;
    llmlang_spg::check_hash(primitive_digest).map_err(validation)?;
    let query = json!({
        "obligation": row,
        "target": native::LINUX_X86_64,
        "caller_rust_query": premise_hash(&rust["query_hash"])?,
        "close_rust_return_check": native_return_hash,
        "close_query": premise_hash(&close["query_hash"])?,
        "close_catalog": premise_hash(&close["correspondence"]["catalog_digest"])?,
        "primitive_contract": primitive,
        "slot_precondition": {"vacant": -1, "owned_descriptor": [0, i32::MAX]},
        "paths": returning_paths()?,
        "trusted_operations": ["exclusive borrow", "core::mem::replace", "I32 to U32 conversion"],
    });
    Ok(json!({
        "status": "CHECKED_CONDITIONAL",
        "method": "checked_release_case_split",
        "obligation_hash": id,
        "row": row,
        "query_hash": hash(&("llmlang-file-close-compatibility/v1", &query))?,
        "query": query,
    }))
}

/// Check the vacant case and both returning outcomes of the exact close relation.
fn returning_paths() -> Result<Vec<Value>> {
    let acquisition = AdmittedAcquisition { kind: "LinuxFileDescriptor" };
    let rejected = |error| validation(format!("File close compatibility transition: {error:?}"));
    [
        ("vacant", None),
        ("owned", Some("success")),
        ("owned", Some("errno")),
    ].into_iter().map(|(entry, status)| {
        let mut checker = Checker::default();
        checker.enter_scope();
        let arguments = if status.is_some() {
            checker.acquire(&acquisition, AcquisitionOutcome::Acquired("descriptor")).map_err(rejected)?;
            let id = checker.use_binding("descriptor").map_err(rejected)?;
            checker
                .finish("descriptor", id, super::Disposition::Consumed)
                .map_err(rejected)?;
            let range = [0, i32::MAX].map(u32::try_from);
            let [Ok(min), Ok(max)] = range else {
                return Err(validation("owned File descriptor range cannot be passed to close"));
            };
            json!([min, max])
        } else {
            Value::Null
        };
        checker.exit_scope().map_err(rejected)?;
        Ok(json!({
            "entry": entry, "exit": "vacant", "descriptor_argument": arguments,
            "close_attempts": usize::from(status.is_some()), "raw_status": status,
            "checked_result": "Ok(Unit)",
        }))
    }).collect()
}
