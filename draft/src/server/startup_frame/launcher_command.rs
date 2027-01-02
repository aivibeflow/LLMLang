//! Check the stock command continuation on the ordinary authoring path.

use super::{
    hash, launch_arguments, native, publication, validation, Package, Program,
    RequiredPins, Result, Server,
};
use crate::{
    dependency_upgrade,
    linear_certificate::{implies, Inequality},
    obligations::ResolvedCall,
    unified_source,
};
use llmlang_spg::{
    canonical_ast::{
        bootstrap_launcher::{self, LINK_BYTES, LINK_WIDTH},
        ordinary_launcher as launch, DirectCall, PackageCall,
    },
    unified_imports::{self, ImportType},
};
use quote::ToTokens;
use serde_json::{json, Value};

use llmlang_spg::canonical_ast::ByteVectorOperation as Op;


pub(super) fn check(package: &Package, source: &syn::Block) -> Result<Value> {
    let owner = llmlang_spg::canonical_ast::ordinary_run_frame::source_owner(source).map_err(validation)?;
    let frame_name = bootstrap_launcher::frame_operand(
        source.stmts.get(1).ok_or_else(|| validation("missing frame branch"))?, &owner,
    ).map_err(validation)?;
    let member = frame_name.rsplit_once('.').ok_or_else(|| validation("missing local frame"))?.1;
    let (frame, interface) = launch_arguments::qualified_frame(package, &frame_name)?;
    if frame != crate::startup_frame::local_reference(package, &owner, member, launch::PROTOTYPES[0])?
        || !crate::startup_frame::ordinary_output::covers(&package.tables["functions"][&frame.impl_hash])
    {
        return Err(validation(
            "stock launcher requires the checked ordinary Linux run_frame binding",
        ));
    }
    let bounded = bootstrap_launcher::check_ordinary_bounded_source(source).is_ok();
    let (vectors, historical) = if bounded {
        (Vec::new(), None)
    } else {
        let requirements = crate::vector_requirements::Requirements::new(
            package, &owner,
            &source.to_token_stream().to_string(),
        )?;
        let calls = [requirements.get(Op::Clone)?, requirements.get(Op::Extend)?];
        let projectors = bootstrap_launcher::command_projectors(
            source, calls.each_ref().map(|call| call.qualified_interface.as_str()),
        ).map_err(|_| validation("stock launcher changed ordered command dispatch, ownership or exits"))?;
        let vectors = calls.into_iter().map(|call| json!({
            "name": call.qualified_interface, "requirement": call,
        })).collect();
        (vectors, Some(projectors))
    };
    let projectors = if let Some(references) = historical {
        references
            .into_iter()
            .zip([
                "10, 11 or portable 9",
                "other 9",
                "2, 3, 4 through 8",
                "5 after row projection",
                "3 after row projection",
                "1",
            ])
            .map(|(reference, branch)| {
                let status = match package.tables["functions"].get(&reference.impl_hash) {
                    Some(row) if unified_source::is_unified_row(package, row) => {
                        if row["provided_contract_hash"] == reference.required_contract_hash
                            && llmlang_spg::target_scope(row).ok() == Some(("", ""))
                        {
                            "EXACT_ROW_PRESENT"
                        } else {
                            "WRONG_PROVIDER_SCOPE_OR_CONTRACT"
                        }
                    }
                    _ => "MISSING_UNIFIED_PROVIDER",
                };
                json!({"reference": reference, "branch": branch, "status": status})
            })
            .collect::<Vec<_>>()
    } else {
        bootstrap_launcher::bounded_commands(source, &owner).map_err(validation)?
            .into_iter().zip(launch::PROTOTYPES.into_iter().skip(2))
            .map(|(name, prototype)| {
                let role = name.rsplit('.').next().unwrap_or_default();
                match crate::startup_frame::local_reference(package, &owner, role, prototype) {
                    Ok(call) => named_projector(package, &name, &call),
                    Err(error) => json!({"name":name, "status":"UNRESOLVED","message":error.message}),
                }
            })
            .collect::<Vec<_>>()
    };
    let paths = bootstrap_launcher::source_io(source).map_err(validation)?;
    let io = crate::startup_frame::frame_requirements(package, paths)?;
    let mut report = json!({
        "status": "CHECKED_SOURCE_AND_LINK_BOUNDS",
        "source_hash": hash(&source.to_token_stream().to_string())?,
        "frame": {"reference": frame, "interface_hash": interface},
        "modes": check_modes()?,
        "vectors": vectors,
        "io_requirements": io,
        "projectors": projectors,
        "file_scope": {
            "unknown_command_mode_zero_or_stdin_failure": [],
            "full_buffer_or_read_error": ["input"],
            "link_pin_refusal_or_empty_projection": ["input"],
            "stdout_acquisition_failure": ["input"],
            "write_exit": ["stdout", "input"],
        },
        "result": {"malformed_or_empty": 1, "io_error": 2, "write_success": 0},
    });
    if bounded {
        report["link_storage"] = check_link_storage(&report["modes"])?;
        report["file_scope"]["helper_error"] = json!(["input"]);
    }
    report["query_hash"] = json!(hash(&(
        "llmlang-stock-launcher-command-source/v1",
        &report
    ))?);
    Ok(report)
}

pub(in crate::startup_frame) fn check_link_storage(modes: &Value) -> Result<Value> {
    let rows = modes
        .as_array()
        .ok_or_else(|| validation("missing command modes"))?;
    let capacity = i128::from(LINK_BYTES);
    let width = i128::from(LINK_WIDTH);
    let bound = |coefficients, upper| Inequality {
        coefficients,
        upper,
    };
    for row in rows {
        let bytes = row["link_bytes_on_success"]
            .as_u64()
            .ok_or_else(|| validation("missing command link bound"))?;
        if bytes == 0 {
            continue;
        }
        // Variables are written, offset and next_written. A live outer
        // iteration has one whole pin left. The inner loop reads offsets
        // 0..64 and writes exactly written..written+64 before publishing
        // that prefix by advancing written.
        let premises = [
            bound([1, 0, 0], i128::from(bytes) - width),
            bound([0, 1, 0], width - 1),
            bound([-1, 0, 0], 0),
            bound([0, -1, 0], 0),
            bound([-1, 0, 1], width),
        ];
        if !implies(&premises, &[0, 1], bound([1, 1, 0], capacity - 1))
            || !implies(&premises, &[2, 3], bound([-1, -1, 0], 0))
            || !implies(&premises, &[0, 4], bound([0, 0, 1], capacity))
        {
            return Err(validation(
                "stock launcher link write escapes its owned storage",
            ));
        }
    }
    Ok(json!({
        "status": "CHECKED_BOUNDED_SOURCE", "capacity": LINK_BYTES, "pin_bytes": LINK_WIDTH,
        "initialization": "owned zero-initialized byte array", "allocation": "none in link construction",
        "published_view": "only the prefix after complete pins", "bad_pin_status": 1,
    }))
}

fn named_projector(package: &Package, name: &str, source: &DirectCall) -> Value {
    let pin = source.impl_hash.as_str();
    let check = || -> Result<Value> {
        let matches = package.tables["bindings"]
            .values()
            .filter_map(|row| {
                let interface =
                    package.tables["interfaces"].get(row["interface_hash"].as_str()?)?;
                (interface["name"] == name
                    && llmlang_spg::target_scope(row).ok()? == native::LINUX_X86_64)
                    .then_some((row, interface))
            })
            .collect::<Vec<_>>();
        let [(binding, interface)] = matches.as_slice() else {
            return Err(validation(
                "missing or ambiguous exact Linux projector binding",
            ));
        };
        let row = package.tables["functions"]
            .get(pin)
            .ok_or_else(|| validation("missing exact current projector row"))?;
        if binding["impl_hash"] != pin
            || interface["public_contract_hash"] != source.required_contract_hash
            || row["provided_contract_hash"] != source.required_contract_hash
            || row["function_signature_hash"] != interface["function_signature_hash"]
            || row["named_text"].is_null()
            || !unified_source::is_unified_row(package, row)
            || llmlang_spg::target_scope(row).ok() != Some(native::LINUX_X86_64)
        {
            return Err(validation(
                "stock launcher changed the exact named projector subject",
            ));
        }
        Ok(
            json!({"name": name, "implementation_hash": pin, "interface_hash": binding["interface_hash"],
            "required_contract_hash": source.required_contract_hash, "status": "EXACT_NAMED_ROW"}),
        )
    };
    match check() {
        Ok(row) => row,
        Err(error) => json!({"name": name,
            "expected_implementation": pin, "status": "UNRESOLVED", "message": error.message}),
    }
}

/// The dispatch decoder checks each guard against the operand window. The initial
/// index, update and 64-byte append guards are checked in the continuation.
/// Check the argument windows and the arithmetic independently of the
/// projector catalogue and success of the vector allocation.
pub(in crate::startup_frame) fn check_modes() -> Result<Vec<Value>> {
    let mut rows = Vec::new();
    for (mode, argc) in bootstrap_launcher::dispatch::ARITIES
        .into_iter()
        .enumerate()
    {
        let index = match mode {
            0 => None,
            1 => Some(0),
            _ => Some(3),
        };
        if index.is_some_and(|index| index >= argc) {
            return Err(validation("stock launcher command operand exceeds argc"));
        }
        let link_bytes = if mode >= 4 {
            // For j in [4, argc), j is readable and j + 1 is at most argc.
            // Invariant 4 <= j <= argc gives len(links) = (j - 4) * 64
            // after successful appends. argc - j is the loop ranking.
            check_link_loop(argc)?;
            (argc - 4) * LINK_WIDTH
        } else {
            0
        };
        if link_bytes > i64::MAX as u64 {
            return Err(validation(
                "stock launcher link length exceeds Linux allocation bound",
            ));
        }
        rows.push(json!({
            "mode": mode, "argc": argc, "last_fixed_argument_read": index,
            "link_iterations": if mode >= 4 { argc - 4 } else { 0 },
            "link_bytes_on_success": link_bytes,
        }));
    }
    Ok(rows)
}

fn check_link_loop(argc: u64) -> Result<()> {
    let bound = |coefficients, upper| Inequality {
        coefficients,
        upper,
    };
    // Variables are j, next and argc. The two update inequalities
    // encode next = j + 1. They also certify the decrease in argc - j.
    let premises = [
        bound([-1, 0, 0], -4),
        bound([1, 0, -1], -1),
        bound([1, -1, 0], -1),
        bound([-1, 1, 0], 1),
        bound([0, 0, 1], i128::from(argc)),
    ];
    if argc < 4
        || !implies(&premises, &[0, 2], bound([0, -1, 0], -4))
        || !implies(&premises, &[1, 3], bound([0, 1, -1], 0))
        || !implies(&premises, &[2], bound([1, -1, 0], -1))
        || !implies(
            &premises,
            &[1, 3, 4],
            bound([0, 1, 0], i128::from(u64::MAX)),
        )
    {
        return Err(validation(
            "stock launcher link index escaped its ranked bounds",
        ));
    }
    Ok(())
}

pub(super) fn with_publication(server: &Server, owner: &Program, report: &mut Value) {
    match check_frame_publication(server, owner, report) {
        Ok((frame, io)) => {
            report["frame_publication"] = frame;
            report["io_providers"] = io;
        }
        Err(error) => report["frame_publication"] = evidence(Err(error)),
    }
    let vectors = report["vectors"].clone();
    let selected = vectors
        .as_array()
        .into_iter()
        .flatten()
        .map(|site| evidence(replay_vector(server, owner, site)))
        .collect::<Vec<_>>();
    report["vector_providers"] = json!(selected);
    let bounded = !report["link_storage"].is_null();
    if bounded {
        check_projector_publications(server, owner, report);
    }
    let expected = if bounded {
        "CHECKED_NAMED_PUBLICATION"
    } else {
        "EXACT_ROW_PRESENT"
    };
    report["first_unresolved_projector"] = report["projectors"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|site| site["status"] != expected)
        .cloned()
        .unwrap_or(Value::Null);
    report["first_unresolved_command_path"] = if report["frame_publication"]["status"]
        != "CHECKED_LINKED_RUST"
    {
        json!({"path": "/body/statements/1", "obligation": "exact published run_frame"})
    } else if bounded {
        if report["first_unresolved_projector"].is_null() {
            json!({"obligation": "whole-launcher verification, named storage and emitted Rust"})
        } else {
            json!({"obligation": "exact ordinary projector publication", "provider": report["first_unresolved_projector"]["name"]})
        }
    } else if report["vector_providers"][0]["status"] != "CHECKED_CONDITIONAL" {
        json!({"path": "/body/statements/9/initializer/then/0/initializer", "obligation": "exact vector clone provider"})
    } else if report["vector_providers"][1]["status"] != "CHECKED_CONDITIONAL" {
        json!({"path": "/body/statements/9/initializer/then/3/body/2", "obligation": "exact vector extension provider"})
    } else {
        json!({
            "path": "/body/statements/9/initializer/then/3/body/2",
            "obligation": "checked reservation or sufficient writable capacity for each link append and observable allocation error",
        })
    };
}

fn check_projector_publications(server: &Server, owner: &Program, report: &mut Value) {
    let Ok(Some((_, active))) = server.active_unified(&owner.name) else {
        return;
    };
    let Ok(catalog) = Server::native_catalog(active) else {
        return;
    };
    let Some(projectors) = report["projectors"].as_array_mut() else {
        return;
    };
    for projector in projectors {
        if projector["status"] != "EXACT_NAMED_ROW" {
            continue;
        }
        let Some(name) = projector["name"].as_str() else {
            continue;
        };
        let Some(binding) = catalog.get(name) else {
            continue;
        };
        let Ok((scope, pin)) = binding.select(native::LINUX_X86_64, &active.tables["functions"])
        else {
            continue;
        };
        if scope == native::LINUX_X86_64
            && projector["implementation_hash"] == pin
            && projector["interface_hash"] == binding.pin.interface_hash
            && projector["required_contract_hash"] == binding.pin.required_contract_hash
            && owner.tables["functions"].get(pin) == active.tables["functions"].get(pin)
            && owner.tables["imports"] == active.tables["imports"]
        {
            projector["status"] = json!("CHECKED_NAMED_PUBLICATION");
            projector["binding"] = json!(binding.pin);
        }
    }
}

fn evidence(result: Result<Value>) -> Value {
    match result {
        Ok(evidence) => evidence,
        Err(error) => json!({"status": "REJECTED", "message": error.message}),
    }
}

fn check_frame_publication(
    server: &Server,
    owner: &Program,
    report: &Value,
) -> Result<(Value, Value)> {
    let proposal = &report["frame"];
    let frame: DirectCall = serde_json::from_value(proposal["reference"].clone())?;
    let (_, active) = server
        .active_unified(&owner.name)?
        .ok_or_else(|| validation("stock launcher requires the published compiler owner"))?;
    let catalog = Server::native_catalog(active)?;
    let mut matching = catalog.values().filter(|binding|
        proposal["interface_hash"] == binding.pin.interface_hash);
    let binding = matching.next().filter(|_| matching.next().is_none())
        .ok_or_else(|| validation("missing or ambiguous published frame interface"))?;
    let (scope, implementation) =
        binding.select(native::LINUX_X86_64, &active.tables["functions"])?;
    if scope != native::LINUX_X86_64
        || implementation != frame.impl_hash
        || binding.pin.required_contract_hash != frame.required_contract_hash
        || proposal["interface_hash"] != binding.pin.interface_hash
        || owner.tables["functions"].get(implementation)
            != active.tables["functions"].get(implementation)
        || active.tables["imports"] != owner.tables["imports"]
    {
        return Err(validation(
            "stock launcher proposal differs from the published run_frame or imports",
        ));
    }
    let (_, _, mut checked, _, _) = server.check_linked_publication_outputs(active)?;
    let output = checked
        .remove(implementation)
        .ok_or_else(|| validation("stock run_frame lacks checked linked Rust"))?;
    let requirements: [PackageCall; 4] = serde_json::from_value(report["io_requirements"].clone())?;
    let providers = &output["subject"]["providers"];
    let calls = providers["calls"]
        .as_array()
        .ok_or_else(|| validation("missing checked stdio call selection"))?;
    if calls.len() != requirements.len()
        || calls.iter().zip(requirements).any(|(call, requirement)| {
            let interface = &call["binding"]["interface"];
            interface["interface_hash"] != requirement.required_interface_hash
                || interface["name"] != requirement.qualified_interface
                || interface["required_contract_hash"] != requirement.required_contract_hash
                || call["required_contract_hash"] != requirement.required_contract_hash
        })
    {
        return Err(validation(
            "stock launcher changed the checked File provider requirements",
        ));
    }
    Ok((
        json!({
            "status": output["status"],
            "publication_inputs": active.publication_inputs()?,
            "binding": binding.pin,
            "implementation_hash": implementation,
            "output_digest": output["digest"],
            "body_hash": output["subject"]["body_hash"],
            "named_record_digest": output["subject"]["named_record_digest"],
            "rust_sha256": output["subject"]["rust_sha256"],
        }),
        providers.clone(),
    ))
}

fn replay_vector(server: &Server, owner: &Program, site: &Value) -> Result<Value> {
    let name = site["name"]
        .as_str()
        .ok_or_else(|| validation("missing launcher vector operation"))?;
    if site["requirement"].is_null() {
        return Err(validation(format!(
            "stock launcher requires retained {name} prototype"
        )));
    }
    let requirement: PackageCall = serde_json::from_value(site["requirement"].clone())?;
    if requirement.qualified_interface != name {
        return Err(validation(
            "stock launcher requires its exact vector requirement",
        ));
    }
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let slot = unified_imports::resolve_import(&imports, &requirement.package_slot, ImportType::NativePackage)
        .map_err(validation)?;
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, provider) = pins
        .select(server, owner, slot)?
        .ok_or_else(|| pins.missing.expect("unresolved launcher provider pin"))?;
    let target = native::LINUX_X86_64;
    let selected = publication::select_package_binding(provider, &requirement, name, target)?;
    let inputs = provider.publication_inputs()?;
    let binding = selected.resolved_dependent_binding(target, &inputs)?;
    if selected.interface_hash != requirement.required_interface_hash
        || binding.interface.required_contract_hash != requirement.required_contract_hash
    {
        return Err(validation(
            "stock launcher selected a different vector provider contract",
        ));
    }
    let mut proof = json!({});
    dependency_upgrade::prove_bootstrap_vector_provider(
        server,
        owner,
        &requirement,
        provider,
        selected.implementation_hash,
        &requirement.required_contract_hash,
        &mut proof,
    )?;
    let call = ResolvedCall {
        callee_impl_hash: selected.implementation_hash.into(),
        required_contract_hash: requirement.required_contract_hash,
        binding: Some(binding),
    };
    Ok(json!({"status": "CHECKED_CONDITIONAL", "call": call, "sequence_proof": proof}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_link_arithmetic_matches_guarded_argc_and_ranking() -> Result<()> {
        let modes = check_modes()?;
        let expected = [0, 0, 0, 0, 256, 256, 512, 128, 64, 128, 128, 128];
        for (row, expected) in modes.iter().zip(expected) {
            let argc = row["argc"].as_u64().unwrap() as usize;
            let mode = row["mode"].as_u64().unwrap();
            assert_eq!(row["link_bytes_on_success"], expected);
            let args = vec![[0_u8; 64]; argc];
            let suffix = if mode >= 4 { &args[4..] } else { &[] };
            assert_eq!(suffix.len() * 64, expected);
            let mut remaining = suffix.len();
            for pin in suffix {
                assert_eq!(pin.len(), 64);
                assert!(remaining > 0);
                remaining -= 1;
            }
            assert_eq!(remaining, 0);
        }
        assert!(check_link_loop(3).is_err());
        assert!(check_link_storage(&json!(modes)).is_ok());
        assert!(check_link_storage(&json!([{"link_bytes_on_success": 576}])).is_err());
        Ok(())
    }
}
