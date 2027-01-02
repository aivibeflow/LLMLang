//! Check the exact borrowed write_all tail against its selected returning behavior.

use super::{
    hash, native, native_record, native_resource::stdio_shape, obligations::ResolvedCall,
    read_prefix, validation, write_all, Program, Result, Server,
};
use llmlang_spg::canonical_ast::bootstrap_stdio_forward::{Forward, Operation, stdio_contract};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, ItemFn};

pub(super) struct Proof {
    pub evidence: Value,
    pub writer: ResolvedCall,
    pub primitive: ResolvedCall,
    pub cleanup: String,
    pub close: ResolvedCall,
    pub cleanup_return_hash: String,
}

/// Compose the direct Rust tail with the exact loop, writer and owner-selected release.
pub(super) fn check(
    server: &Server,
    owner: &Program,
    forward: &Forward,
    provider: &str,
    item: &ItemFn,
    selected: &write_all::Plan,
) -> Result<Proof> {
    let fail = || {
        validation("bootstrap write_all requires its exact borrowed tail and selected write loop")
    };
    let file = native_record::symbol(&forward.file);
    let error = native_record::symbol(forward.transfer_error.as_deref().ok_or_else(fail)?);
    let callee = native::source_symbol(provider);
    let symbol = &item.sig.ident;
    let expected: ItemFn = parse_quote! {
        fn #symbol(file: &mut #file, src: &[u8])
          -> core::result::Result<core::result::Result<(), #error>, LlmlangError>
        { #callee(file, src) }
    };
    let source = &selected.evidence;
    let translation = &selected.native;
    if forward.operation != Operation::WriteAll
        || forward.call.required_contract_hash != stdio_contract()
        || source["status"] != "CHECKED_CONDITIONAL"
        || source["caller_impl_hash"] != provider
        || source["entry"] != "transferred = 0"
        || source["interrupted"] != "retain_transferred"
        || source["error"] != "return_cause_and_transferred"
        || source["normal_exit"] != "transferred = length"
        || source["termination"] != "unproved"
        || translation["status"] != "CHECKED_RUST_COMPARISON"
        || translation["source_query_hash"] != source["query_hash"]
        || item.to_token_stream().to_string() != expected.to_token_stream().to_string()
    {
        return Err(fail());
    }
    let writer = &selected.call.callee_impl_hash;
    let writer_row = owner.tables["functions"].get(writer).ok_or_else(fail)?;
    let writer_plan = read_prefix::replay_staged(server, owner, writer, writer_row)?;
    let premise = &writer_plan.evidence["provider_correspondence"];
    if source["writer_query_hash"] != writer_plan.evidence["query_hash"]
        || source["writer_native_hash"] != writer_plan.native["query_hash"]
        || source["writer_premise"] != *premise
        || premise["conditional_transfer"]["requires_writable_buffer"] != false
        || &selected.operation.file != &forward.file
        || Some(&selected.operation.error) != forward.transfer_error.as_ref()
    {
        return Err(fail());
    }
    let catalog = Server::native_catalog(owner)?;
    let package = owner.package();
    let (_, cleanup) = catalog
        .get(&crate::native_resource::cleanup_name(
            &package,
            &forward.file,
        )?)
        .ok_or_else(fail)?
        .select(native::LINUX_X86_64, &owner.tables["functions"])?;
    let cleanup_row = owner.tables["functions"].get(cleanup).ok_or_else(fail)?;
    let Some((release, Some(native_release))) =
        stdio_shape::replay_staged(server, owner, &package, cleanup, cleanup_row)?
    else {
        return Err(fail());
    };
    stdio_shape::check_staged_obligation(&package, cleanup, &release)?;
    if native_release.layout.declaration_hash() != forward.file
        || native_release.raw != writer_plan.primitive
    {
        return Err(fail());
    }
    let pin = |value: &Value| -> Result<String> {
        let pin = value.as_str().ok_or_else(fail)?;
        llmlang_spg::check_hash(pin).map_err(validation)?;
        Ok(pin.to_owned())
    };
    let mut evidence = json!({
        "status":"CHECKED_CONDITIONAL", "scope":"returning_selected_write_loop",
        "provider":provider, "file_record":forward.file, "required_contract_hash":stdio_contract(),
        "transfer_error_record":forward.transfer_error, "error_layout_hash": source["error_layout_hash"],
        "provider_source_query_hash":pin(&source["query_hash"])?,
        "provider_native_query_hash":pin(&translation["query_hash"])?,
        "catalog_digest":pin(&premise["catalog_digest"])?,
        "loop_edge":selected.call, "writer_edge":writer_plan.call, "primitive_edge":writer_plan.primitive,
        "cleanup":cleanup, "cleanup_edge":native_release.close, "cleanup_query_hash":pin(&release["provider"]["query_hash"])?,
        "cleanup_return_hash":native_release.close_return_hash,
        "operands":[{"parameter":0,"loan":"exclusive_file"},{"parameter":1,"loan":"entire_shared_slice"}],
        "returns":["outer_error","typed_transfer_error","unit_success"],
        "result":"unchanged_nested_result",
        "transferred_on_error":"return_cause_and_transferred",
        "borrowed_owner":"retained_by_caller",
        "wrapper_cleanup_attempts":0,
        "termination":"unproved",
        "tail_rust":expected.block.to_token_stream().to_string(),
    });
    evidence["query_hash"] = json!(hash(&(
        "llmlang-bootstrap-write-all-tail-proof/v1",
        &evidence
    ))?);
    Ok(Proof {
        evidence,
        writer: writer_plan.call,
        primitive: writer_plan.primitive,
        cleanup: cleanup.to_owned(),
        close: native_release.close,
        cleanup_return_hash: native_release.close_return_hash,
    })
}
