//! Check the ordinary stdin tail's ownership transfer under the selected acquisition evidence.
use super::{AcquisitionOutcome, AdmittedAcquisition, Checker};
use crate::{hash, native, native_resource::stdio_shape::NativeAcquisition, validation, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block, ItemFn};

pub(crate) struct StdinReturn {
    pub(crate) record: String,
    pub(crate) cleanup: String,
    pub(crate) evidence: Value,
}

/// Prove the identity of the provider's nested result and replay the one owned success.
pub(crate) fn check(
    item: &ItemFn,
    provider: &str,
    record: &str,
    acquisition: &NativeAcquisition,
) -> Result<StdinReturn> {
    let callee = native::source_symbol(provider);
    let expected: Block = parse_quote!({ #callee() });
    if !item.sig.inputs.is_empty()
        || item.block.to_token_stream().to_string() != expected.to_token_stream().to_string()
        || acquisition.source["record_impl_hash"] != record
        || acquisition.source["duplicate_operands"] != json!([0, 1030, 3])
        || acquisition.source["requested_access"] != 0
        || acquisition.cleanup_evidence["selection"]["impl_hash"] != acquisition.cleanup
    {
        return Err(validation(
            "stdin tail must directly return the exact selected owned acquisition",
        ));
    }
    for pin in [
        &acquisition.ownership_query_hash,
        &acquisition.checked_return_hash,
        &acquisition.cleanup,
        &acquisition.descriptor_catalog,
    ] {
        llmlang_spg::check_hash(pin).map_err(validation)?;
    }
    let outcomes = [
        json!({"channel":"outer_error", "ownership":replay(false)?}),
        json!({"channel":"typed_io_error", "ownership":replay(false)?}),
        json!({"channel":"owned_file", "ownership":replay(true)?}),
    ];
    let mut evidence = json!({"status":"CHECKED_CONDITIONAL", "scope":"normal_returns",
        "provider":provider, "record_impl_hash":record, "selected_cleanup":acquisition.cleanup,
        "cleanup":acquisition.cleanup_evidence, "acquisition_ownership_query_hash":acquisition.ownership_query_hash,
        "checked_provider_return_hash":acquisition.checked_return_hash, "catalog_digest":acquisition.descriptor_catalog,
        "tail_rust":expected.to_token_stream().to_string(), "returns":outcomes});
    evidence["query_hash"] = json!(hash(&("llmlang-bootstrap-stdin-ownership/v1", &evidence))?);
    Ok(StdinReturn {
        record: record.into(),
        cleanup: acquisition.cleanup.clone(),
        evidence,
    })
}

fn replay(returned_file: bool) -> Result<Value> {
    let kind = AdmittedAcquisition {
        kind: "LinuxFileDescriptor",
    };
    let invalid = |error| validation(format!("stdin forwarding affine exit: {error:?}"));
    let mut state = Checker::default();
    state.enter_scope();
    if returned_file {
        state
            .acquire(&kind, AcquisitionOutcome::Acquired("provider_result"))
            .map_err(invalid)?;
        let provider_owner = state.use_binding("provider_result").map_err(invalid)?;
        let returned_owner = state.move_out("provider_result").map_err(invalid)?;
        if provider_owner != returned_owner {
            return Err(validation("stdin forward changes the returned File owner"));
        }
    } else {
        state
            .acquire(&kind, AcquisitionOutcome::Empty)
            .map_err(invalid)?;
    }
    state.exit_scope().map_err(invalid)?;
    Ok(
        json!({"provider_calls":1, "result":"forwarded_unchanged", "returned_owner":returned_file,
        "wrapper_loan_count":0, "wrapper_cleanup_attempts":0}),
    )
}
