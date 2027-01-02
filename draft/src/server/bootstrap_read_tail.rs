//! Checked composition of the exact selected File read and its direct borrowed tail.

use super::{hash, native, native_record, read_prefix, validation, Result};
use llmlang_spg::canonical_ast::bootstrap_stdio_forward::Forward;
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block, ItemFn};

/// Forward the two loans and both result layers under the selected reader evidence.
pub(super) fn check(
    forward: &Forward,
    read: &llmlang_spg::canonical_ast::file_transfer::FileTransfer,
    provider: &str,
    item: &ItemFn,
    selected: &read_prefix::NativeFileTransfer,
) -> Result<Value> {
    let fail = || {
        validation("bootstrap read requires its exact borrowed tail and selected prefix evidence")
    };
    let callee = native::source_symbol(provider);
    let file = native_record::symbol(&forward.file);
    let outcome =
        crate::native_constant::symbol(read.outcome_constant_hash.as_deref().ok_or_else(fail)?);
    let error = crate::native_constant::symbol(&read.error_constant_hash);
    let symbol = &item.sig.ident;
    let expected: ItemFn = parse_quote! {
        fn #symbol(file: &mut #file, dst: &mut [u8])
            -> core::result::Result<core::result::Result<#outcome, #error>, LlmlangError>
        { #callee(file, dst) }
    };
    forward.check_read_rule(selected.predicate.as_str().ok_or_else(fail)?)
        .map_err(validation)?;
    if item.to_token_stream().to_string() != expected.to_token_stream().to_string()
    {
        return Err(fail());
    }

    let source = &selected.evidence;
    let correspondence = &source["provider_correspondence"];
    let transfer = &correspondence["conditional_transfer"];
    let counts = serde_json::to_value(selected.result_domain)?;
    if source["status"] != "CHECKED_CONDITIONAL"
        || source["caller_impl_hash"] != provider
        || source["call"] != serde_json::to_value(&selected.call)?
        || source["primitive"] != serde_json::to_value(&selected.primitive)?
        || source["substitution"]
            != json!({"destination_parameter":1, "count":"slice_length_of_destination"})
        || source["outcomes"]
            != json!({"empty_request":"unchanged", "invalid_access":"unchanged",
            "errno":"no_success_frame", "eof":"unchanged", "positive_count":"preserve_suffix_from_returned_count"})
        || transfer["requires_writable_buffer"] != true
        || transfer["result"] != counts
        || transfer["successful_read_frame"]
            != json!({
                "kind":"preserve_read_suffix", "buffer_parameter":1, "count_parameter":2
            })
    {
        return Err(fail());
    }
    let pin = |value: &Value| -> Result<String> {
        let pin = value.as_str().ok_or_else(fail)?;
        llmlang_spg::check_hash(pin).map_err(validation)?;
        Ok(pin.to_owned())
    };
    let body: Block = *expected.block;
    let mut evidence = json!({"status":"CHECKED_CONDITIONAL",
        "scope":"returning_selected_reader", "provider":provider, "file_record":forward.file,
        "required_contract_hash":forward.call.required_contract_hash, "provider_rule_hash":pin(&source["rule_hash"])?,
        "provider_source_query_hash":pin(&source["query_hash"])?,
        "provider_native_query_hash":pin(&selected.native["query_hash"])?,
        "catalog_digest":pin(&correspondence["catalog_digest"])?,
        "reader_edge":selected.call, "primitive_edge":selected.primitive,
        "operands":[{"parameter":0, "loan":"exclusive_file"}, {"parameter":1, "loan":"entire_exclusive_slice"}],
        "count_argument":"length_of_same_slice", "result":"unchanged_nested_result",
        "byte_count_domain":counts, "outcomes":source["outcomes"],
        "success_frame":"preserve_same_slice_suffix_from_returned_count", "errno_frame":"unproved",
        "tail_rust":body.to_token_stream().to_string()});
    evidence["query_hash"] = json!(hash(&("llmlang-bootstrap-read-tail-proof/v1", &evidence))?);
    Ok(evidence)
}
