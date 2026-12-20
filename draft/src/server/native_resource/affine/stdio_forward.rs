//! Check ordinary standard-stream tails using the selected acquisition ownership evidence.
use super::{AcquisitionOutcome, AdmittedAcquisition, Checker};
use crate::{hash, native, native_resource::stdio_shape::NativeAcquisition, validation, Result};
use llmlang_spg::canonical_ast::bootstrap_stdio_forward::Operation;
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block, ItemFn};

pub(crate) struct StdioReturn {
    pub(crate) record: String,
    pub(crate) cleanup: String,
    pub(crate) evidence: Value,
}

/// Prove the identity of the provider's nested result and replay the one owned success.
pub(crate) fn check(
    item: &ItemFn,
    operation: Operation,
    provider: &str,
    record: &str,
    acquisition: &NativeAcquisition,
) -> Result<StdioReturn> {
    let descriptor = operation
        .acquisition_descriptor()
        .ok_or_else(|| validation("stdio forwarding ownership requires a checked acquisition"))?;
    let callee = native::source_symbol(provider);
    let expected: Block = parse_quote!({ #callee() });
    if !item.sig.inputs.is_empty()
        || item.block.to_token_stream().to_string() != expected.to_token_stream().to_string()
        || acquisition.source["record_impl_hash"] != record
        || acquisition.source["duplicate_operands"] != json!([descriptor, 1030, 3])
        || acquisition.source["requested_access"] != descriptor
        || acquisition.cleanup_evidence["selection"]["impl_hash"] != acquisition.cleanup
    {
        return Err(validation(
            "stdio acquisition tail must directly return the exact selected owned acquisition",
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
    let domain = if operation == Operation::Stdin {
        "llmlang-bootstrap-stdin-ownership/v1"
    } else {
        evidence["standard_descriptor"] = json!(descriptor);
        evidence["requested_access"] = json!(descriptor);
        "llmlang-bootstrap-stdout-ownership/v1"
    };
    evidence["query_hash"] = json!(hash(&(domain, &evidence))?);
    Ok(StdioReturn {
        record: record.into(),
        cleanup: acquisition.cleanup.clone(),
        evidence,
    })
}

fn replay(returned_file: bool) -> Result<Value> {
    let kind = AdmittedAcquisition {
        kind: "LinuxFileDescriptor",
    };
    let invalid = |error| {
        validation(format!(
            "stdio acquisition forwarding affine exit: {error:?}"
        ))
    };
    let mut state = Checker::default();
    state.enter_scope();
    if returned_file {
        state
            .acquire(&kind, AcquisitionOutcome::Acquired("provider_result"))
            .map_err(invalid)?;
        let provider_owner = state.use_binding("provider_result").map_err(invalid)?;
        let returned_owner = state.move_out("provider_result").map_err(invalid)?;
        if provider_owner != returned_owner {
            return Err(validation(
                "stdio acquisition forward changes the returned File owner",
            ));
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
