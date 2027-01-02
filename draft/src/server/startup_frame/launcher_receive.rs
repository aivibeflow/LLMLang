//! Check the ordinary compiler launcher through its shared EOF prefix.

use super::{
    changes, hash, receive_candidate, launch_arguments, local_name, native, publication,
    read_prefix, receive_loop_with_limit, receive_proof, same_statement, stdio_shape, validation,
    Package, Program, RequiredPins, Result, Server, ServerError,
};
use crate::obligations::ResolvedCall;
use llmlang_spg::{
    canonical_ast::{
        bootstrap_launcher::{dispatch::Dispatch, receive_paths, COMMAND_WINDOW},
        file_acquisition::FileAcquisition,
        file_transfer::{FileTransfer, Mode},
        PackageCall,
    },
    named_function_text::launch_args_parameter,
    canonical_ast::ordinary_run_frame,
    unified_imports::{self, ImportType},
};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block, Ident};

#[path = "launcher_command.rs"]
pub(super) mod command;

// Match only the caller's qualified frame. A serialized direct pin
// cannot stand in for a checked local declaration or binding.
fn check_frame(frame: &syn::Stmt, mode: &Ident, owner: &str) -> Result<String> {
    let name = llmlang_spg::canonical_ast::bootstrap_launcher::frame_operand(frame, owner).map_err(validation)?;
    let path = ordinary_run_frame::slot_path(&name).map_err(validation)?;
    if !same_statement(frame, parse_quote! {
        if #mode == 0 { return #path() as I32; }
    }) {
        return Err(validation("command receive must follow the exact local mode-zero return"));
    }
    Ok(name)
}

pub(super) fn check_with_window(
    source: &Block, args: &Ident, owner: &str, window: u64,
) -> Result<Value> {
    let [dispatch, frame, prefix @ ..] = source.stmts.as_slice() else {
        return Err(validation(
            "command launcher requires its argument dispatch and receive prefix",
        ));
    };
    let mode = local_name(dispatch)?;
    Dispatch::read(dispatch, args, mode).map_err(validation)?;
    let frame_name = check_frame(frame, mode, owner)?;
    let limits = [window, 16_385, 12_289, 8_193, 1_285];
    let [large, wide, middle, small, default] = limits.map(proc_macro2::Literal::u64_unsuffixed);
    let paths = receive_paths(prefix).map_err(validation)?;
    let pins = receive_loop_with_limit(prefix, paths.each_ref().map(String::as_str), window, |limit, _| {
        parse_quote! {
            let #limit: USize = match #mode {
                11 => #large, 9 | 10 => #wide, 7 => #middle, 6 | 8 => #small, _ => #default
            };
        }
    })?;
    let mut locals = vec![args, mode];
    for offset in [0, 1, 2, 3, 5] {
        locals.push(local_name(&prefix[offset])?);
    }
    let distinct = locals
        .iter()
        .map(|id| id.to_string().trim_start_matches("r#").to_owned())
        .collect::<std::collections::BTreeSet<_>>();
    if distinct.len() != locals.len() {
        return Err(validation(
            "compiler launcher receive cannot shadow the argument or mode binding",
        ));
    }
    let mut certificates = Vec::new();
    for limit in limits {
        if limit > window {
            return Err(validation("command receive limit exceeds its allocation"));
        }
        certificates
            .push(json!({"limit": limit, "induction": receive_proof::check_induction(limit)?}));
    }
    let checked_prefix: Vec<_> = source.stmts[..8]
        .iter()
        .map(|stmt| stmt.to_token_stream().to_string())
        .collect();
    let mut result = json!({
        "status": "CHECKED_CONDITIONAL",
        "buffer_capacity": window,
        "frame_reference": {"qualified_interface": frame_name},
        "read_outcome_pin": pins[0],
        "read_error_pin": pins[1],
        "limit_certificates": certificates,
    });
    result["query_hash"] = json!(hash(&(
        "llmlang-launcher-receive-bounds/v1",
        checked_prefix,
        &result
    ))?);
    Ok(result)
}

/// Check the exact launcher prefix before the dispatch-only codec or frame resolver.
pub(crate) fn preflight(
    owner: &str,
    package: &Package,
    signature: &Value,
    source: &str,
    provided: &str,
) -> Result<()> {
    let block = syn::parse_str::<Block>(source).map_err(validation)?;
    if !block.stmts.get(2..).is_some_and(receive_candidate) {
        return Ok(());
    }
    let args = launch_args_parameter(signature)
        .and_then(llmlang_spg::canonical_ast::binding_ident)
        .ok_or_else(|| validation("compiler launcher requires a named LaunchArgs parameter"))?;
    launch_arguments::check_contract(package, provided)?;
    let mut report = check_with_window(&block, &args, owner, COMMAND_WINDOW)?;
    let [stdin, reader] = receive_paths(&block.stmts[2..]).map_err(validation)?;
    let acquire = changes::io_requirement(package, &stdin)?;
    let read = changes::io_requirement(package, &reader)?;
    let provider = acquire.package_slot.clone();
    if read.package_slot != provider {
        return Err(validation("launcher receive paths select different providers"));
    }
    report["requirements"] = json!([acquire, read]);
    let imports =
        unified_imports::from_rows(&package.tables["imports"], false).map_err(validation)?;
    let slot = unified_imports::resolve_import(&imports,&provider, ImportType::NativePackage)
        .map_err(validation)?;
    report["stdlib_version"] = json!(slot.version);
    let error = match command::check(package, &block) {
        Ok(continuation) => {
            report["command_continuation"] = continuation;
            validation("compiler launcher requires verified command continuation and run_frame")
        }
        Err(error) => error,
    };
    Err(error.with_verification(json!({"compiler_launcher_receive": report})))
}

/// Bind the prefix proof to the actual selected reader, acquisition and cleanup.
pub(super) fn with_provider_selection(server: &Server, owner: &Program, error: &mut ServerError) {
    let Some(report) = error
        .verification
        .as_deref_mut()
        .and_then(|value| value.get_mut("compiler_launcher_receive"))
    else {
        return;
    };
    report["provider_evidence"] = match replay(server, owner, report) {
        Ok(evidence) => evidence,
        Err(error) => json!({"status": "REJECTED", "message": error.message}),
    };
    if let Some(command) = report.get_mut("command_continuation") {
        command::with_publication(server, owner, command);
    }
}

fn replay(server: &Server, owner: &Program, report: &Value) -> Result<Value> {
    let requirements: [PackageCall; 2] = serde_json::from_value(report["requirements"].clone())?;
    let provider=&requirements[0].package_slot;
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let slot = unified_imports::resolve_import(&imports,&provider, ImportType::NativePackage)
        .map_err(validation)?;
    if slot
        .version
        .as_deref()
        .is_none_or(|version| report["stdlib_version"] != version)
    {
        return Err(validation(
            "compiler launcher requires its own exact staged I/O provider version",
        ));
    }
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, stdlib) = pins
        .select(server, owner, slot)?
        .ok_or_else(|| pins.missing.expect("unresolved launcher I/O provider pin"))?;
    let package = stdlib.package();
    let target = native::LINUX_X86_64;
    let inputs = stdlib.publication_inputs()?;
    ordinary_run_frame::Frame::check_receive(&requirements, &owner.tables["function_signatures"])
        .map_err(validation)?;
    let select = |reference: &PackageCall| {
        let name = &reference.qualified_interface;
        let selected = publication::select_package_binding(stdlib, reference, name, target)?;
        let row = &stdlib.tables["functions"][selected.implementation_hash];
        if selected.interface_hash != reference.required_interface_hash
            || row["provided_contract_hash"] != reference.required_contract_hash
        {
            return Err(validation(
                "compiler launcher requires exact I/O interface and contract",
            ));
        }
        let call = ResolvedCall {
            callee_impl_hash: selected.implementation_hash.into(),
            required_contract_hash: reference.required_contract_hash.clone(),
            binding: Some(selected.resolved_dependent_binding(target, &inputs)?),
        };
        Ok((row, call))
    };
    let (stdin_row, stdin_call) = select(&requirements[0])?;
    let (read_row, read_call) = select(&requirements[1])?;
    let stdin = FileAcquisition::from_body(&stdin_row["canonical_body"]).map_err(validation)?;
    let reader = FileTransfer::from_body(&read_row["canonical_body"]).map_err(validation)?;
    if stdin.standard_descriptor != 0
        || reader.mode() != Mode::Read
        || stdin.record_impl_hash != reader.record_impl_hash
        || reader
            .outcome_constant_hash
            .as_deref()
            .is_none_or(|pin| report["read_outcome_pin"] != pin)
        || report["read_error_pin"] != reader.error_constant_hash
    {
        return Err(validation(
            "compiler launcher requires matching stdin, exclusive reader and exact outcomes",
        ));
    }
    let acquisition = stdio_shape::replay_acquisition(
        server,
        stdlib,
        &package,
        &stdin_call.callee_impl_hash,
        stdin_row,
    )?;
    let read = read_prefix::replay_staged(server, stdlib, &read_call.callee_impl_hash, read_row)?;
    let mut evidence = json!({
        "status": "CHECKED_CONDITIONAL",
        "prefix_query_hash": report["query_hash"],
        (crate::receipt_fields::PROVIDER): inputs,
        "target": target,
        "calls": [stdin_call, read_call],
        "file": stdin.record_impl_hash,
        "cleanup": acquisition.cleanup,
        "stdin_ownership_query_hash": acquisition.ownership_query_hash,
        "read_query_hash": read.evidence["query_hash"],
        "read_native_query_hash": read.native["query_hash"],
        "read_result_domain": read.result_domain,
    });
    evidence["query_hash"] = json!(hash(&("llmlang-launcher-receive-providers/v1", &evidence))?);
    Ok(evidence)
}

#[test]
fn launcher_prefix_requires_a_qualified_local_frame() -> Result<()> {
    let mode = parse_quote!(choice);
    let stmt = parse_quote!(if choice == 0 { return tools::reader::consume() as I32; });
    assert_eq!(check_frame(&stmt, &mode, "tools.reader")?, "tools.reader.consume");
    assert!(check_frame(&stmt, &mode, "tools").is_err());
    let pin = "ab".repeat(32);
    let contract = llmlang_spg::canonical_ast::empty_length_contract();
    let direct = parse_quote!(if choice == 0 { return call(#pin, #contract) as I32; });
    assert!(check_frame(&direct, &mode, "tools.reader").is_err());
    Ok(())
}
