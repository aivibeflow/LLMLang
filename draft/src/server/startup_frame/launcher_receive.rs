//! Check the ordinary compiler launcher through its shared EOF prefix.

use super::{
    changes, hash, is_stdin_acquisition, launch_arguments, local_name, native, publication,
    read_prefix, receive_loop_with_limit, receive_proof, same_statement, stdio_shape, validation,
    Package, Program, RequiredPins, Result, Server, ServerError,
};
use crate::obligations::ResolvedCall;
use llmlang_spg::{
    canonical_ast::{
        bootstrap_launcher::COMMAND_WINDOW,
        file_acquisition::FileAcquisition,
        file_transfer::{FileTransfer, Mode},
        PackageCall,
    },
    named_function_text::{launch_args_parameter, ordinary_validator::OWNER},
    unified_imports::{self, ImportType},
};
use quote::ToTokens;
use serde_json::{json, Value};
use syn::{parse_quote, Block, Ident};

#[path = "launcher_command.rs"]
pub(super) mod command;

#[cfg(test)]
const LIMITS: [u64; 5] = [COMMAND_WINDOW, 16_385, 12_289, 8_193, 1_285];

const FRAME: &str = "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45";
const STDIN: &str = "stdlib.io.stdin";
const READ: &str = "stdlib.io.read";

pub(super) fn check(source: &Block, args: &Ident, provided: &str) -> Result<Value> {
    check_with_window(source, args, provided, COMMAND_WINDOW)
}

pub(super) fn check_with_window(
    source: &Block, args: &Ident, provided: &str, window: u64,
) -> Result<Value> {
    let [dispatch, frame, prefix @ ..] = source.stmts.as_slice() else {
        return Err(validation(
            "command launcher requires its argument dispatch and receive prefix",
        ));
    };
    let mode = local_name(dispatch)?;
    if !same_statement(
        dispatch,
        parse_quote! {
            let #mode: U8 = match slice::len(#args) {
                0 => 0,
                1 if &#args[0][..] == b"project-call" => 1,
                4 if &#args[0][..] == b"project-guard" => 2,
                4 if &#args[0][..] == b"project-helper" => 3,
                8 if &#args[0][..] == b"project-frame" => 4,
                8 if &#args[0][..] == b"project-span-helper" => 5,
                12 if &#args[0][..] == b"project-validator" => 6,
                6 if &#args[0][..] == b"project-emitter" => 7,
                5 if &#args[0][..] == b"project-launch" => 8,
                6 if &#args[0][..] == b"project-projector" => 9,
                6 if &#args[0][..] == b"project-validator-projector" => 10,
                6 if &#args[0][..] == b"project-launcher-projector" => 11,
                _ => return 1,
            };
        },
    ) {
        return Err(validation(
            "compiler launcher requires its ordered LaunchArgs dispatch",
        ));
    }
    let qualified = same_statement(
        frame,
        parse_quote! {
            if #mode == 0 { return bootstrap_rust_compiller::run_frame() as I32; }
        },
    );
    let archived = same_statement(
        frame,
        parse_quote! {
            if #mode == 0 { return call(#FRAME, #provided) as I32; }
        },
    );
    if !qualified && !archived {
        return Err(validation(
            "command receive must follow the exact mode-zero return",
        ));
    }
    let limits = [window, 16_385, 12_289, 8_193, 1_285];
    let [large, wide, middle, small, default] = limits.map(proc_macro2::Literal::u64_unsuffixed);
    let pins = receive_loop_with_limit(prefix, window, |limit, _| {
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
        "frame_reference": if qualified { json!({"qualified_interface": format!("{OWNER}.run_frame")}) }
            else { json!({"archived_implementation": FRAME, "required_contract_hash": provided}) },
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
    if owner != OWNER {
        return Ok(());
    }
    let block = syn::parse_str::<Block>(source).map_err(validation)?;
    if !block.stmts.get(2).is_some_and(is_stdin_acquisition) {
        return Ok(());
    }
    let args = launch_args_parameter(signature)
        .ok_or_else(|| validation("compiler launcher requires LaunchArgs"))?;
    let mut report = check(&block, &syn::parse_str(args).map_err(validation)?, provided)?;
    let acquire = changes::pinned_package_requirement(package, "stdlib", STDIN)?;
    let read = changes::pinned_package_requirement(package, "stdlib", READ)?;
    report["requirements"] = json!([acquire, read]);
    let imports =
        unified_imports::from_rows(&package.tables["imports"], false).map_err(validation)?;
    let slot = unified_imports::resolve_import(&imports, "stdlib", ImportType::NativePackage)
        .map_err(validation)?;
    report["stdlib_version"] = json!(slot.version);
    let error = if report["frame_reference"]["archived_implementation"].is_string() {
        validation("archived run_frame is not the selected ordinary Linux binding")
    } else {
        match command::check(package, &block) {
            Ok(continuation) => {
                report["command_continuation"] = continuation;
                validation("compiler launcher requires verified command continuation and run_frame")
            }
            Err(error) => error,
        }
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
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let slot = unified_imports::resolve_import(&imports, "stdlib", ImportType::NativePackage)
        .map_err(validation)?;
    if slot
        .version
        .as_deref()
        .is_none_or(|version| report["stdlib_version"] != version)
    {
        return Err(validation(
            "compiler launcher requires its own exact staged stdlib version",
        ));
    }
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, stdlib) = pins
        .select(server, owner, slot)?
        .ok_or_else(|| pins.missing.expect("unresolved launcher stdlib pin"))?;
    let package = stdlib.package();
    let target = native::LINUX_X86_64;
    let inputs = stdlib.publication_inputs()?;
    let requirements: [PackageCall; 2] = serde_json::from_value(report["requirements"].clone())?;
    let select = |reference: &PackageCall, name| {
        if reference.package_slot != "stdlib" || reference.qualified_interface != name {
            return Err(validation("compiler launcher I/O requirement changed"));
        }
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
    let (stdin_row, stdin_call) = select(&requirements[0], STDIN)?;
    let (read_row, read_call) = select(&requirements[1], READ)?;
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
        "stdlib": inputs,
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
fn archive_command_receive_bounds_follow_all_mode_limits() -> Result<()> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../build/server/tests/fixtures/bootstrap_rust_compiller/functions.json");
    let rows: Vec<Value> = serde_json::from_slice(&std::fs::read(path).map_err(validation)?)?;
    let row = rows.iter().find(|row| {
        row["implHash"] == "217293a4911d3d5bcfe8c4a41fb16c094b2bee96d389962f8b321f7a29d733ac"
    });
    let row = row.ok_or_else(|| validation("missing exact archived launcher row"))?;
    let active = row["canonicalBody"]
        .as_str()
        .unwrap()
        .replace("Usize", "USize");
    let args = parse_quote!(args);
    let contract = row["providedContractHash"].as_str().unwrap();
    let body = syn::parse_str(&active).map_err(validation)?;
    let result = check(&body, &args, contract)?;
    llmlang_spg::canonical_ast::bootstrap_launcher::check_ordinary_source(&body).map_err(validation)?;
    assert_eq!(result["buffer_capacity"], COMMAND_WINDOW);
    let limits: Vec<u64> = result["limit_certificates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["limit"].as_u64().unwrap())
        .collect();
    assert_eq!(limits, LIMITS);

    let allocation = vec![0_u8; COMMAND_WINDOW as usize];
    for limit in LIMITS.map(|limit| limit as usize) {
        for used in 0..limit {
            let suffix = allocation
                .get(used..limit)
                .expect("exclusive suffix fits the allocation");
            assert!(!suffix.is_empty());
            for count in [1, suffix.len()] {
                let next = used + count;
                assert!(next > used && next <= limit);
                assert_eq!(next < limit, count < suffix.len());
                assert!(allocation.get(..next).is_some());
            }
        }
    }
    for (before, after) in [
        ("mode == 0", "mode == 1"),
        ("11 => 98305", "11 => 98306"),
        ("_ => 1285", "_ => 0"),
        ("used..limit", "used.."),
        ("used == limit", "used > limit"),
    ] {
        let changed = active.replacen(before, after, 1);
        assert_ne!(changed, active);
        assert!(
            check(
                &syn::parse_str(&changed).map_err(validation)?,
                &args,
                contract
            )
            .is_err(),
            "{after}"
        );
    }
    println!(
        "launcher command receive arithmetic {}",
        result["query_hash"]
    );
    Ok(())
}
