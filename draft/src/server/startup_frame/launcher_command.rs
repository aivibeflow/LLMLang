//! Check the stock command continuation on the ordinary authoring path.

use super::{
    changes, hash, launch_arguments, native, publication, validation, Package, Program,
    RequiredPins, Result, Server,
};
use crate::{
    dependency_upgrade,
    linear_certificate::{implies, Inequality},
    obligations::ResolvedCall,
    unified_source,
};
use llmlang_spg::{
    canonical_ast::{bootstrap_launcher, DirectCall, PackageCall},
    unified_imports::{self, ImportType},
};
use quote::ToTokens;
use serde_json::{json, Value};

const FRAME_NAME: &str = "bootstrap_rust_compiller.run_frame";
const FRAME: &str = "4ab921faa91f8dabbe591f36588318301fdde165505218b2084b84de51354bec";
const LINK_WIDTH: u64 = 64;
const VECTORS: [&str; 2] = ["stdlib.to_vec", "stdlib.extend_from_slice"];
const STDIO: [&str; 4] = [
    "stdlib.io.stdin",
    "stdlib.io.read",
    "stdlib.io.stdout",
    "stdlib.io.write_all",
];

pub(super) fn check(package: &Package, source: &syn::Block) -> Result<Value> {
    let (frame, interface) = launch_arguments::qualified_frame(package, FRAME_NAME)?;
    if frame.impl_hash != FRAME
        || !crate::startup_frame::ordinary_output::covers(&package.tables["functions"][FRAME])
    {
        return Err(validation(
            "stock launcher requires the checked ordinary Linux run_frame binding",
        ));
    }
    bootstrap_launcher::check_ordinary_source(source).map_err(|_| {
        validation("stock launcher changed ordered command dispatch, ownership or exits")
    })?;

    let projectors = bootstrap_launcher::command_projectors()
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
        .collect::<Vec<_>>();
    let vectors = VECTORS.map(|name| {
        match changes::pinned_package_requirement(package, "stdlib", name) {
            Ok(requirement) => json!({"name": name, "requirement": requirement}),
            Err(error) => {
                json!({"name": name, "status": "UNRESOLVED_REQUIREMENT", "message": error.message})
            }
        }
    });
    let io = STDIO
        .into_iter()
        .map(|name| changes::pinned_package_requirement(package, "stdlib", name))
        .collect::<Result<Vec<_>>>()?;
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
    report["query_hash"] = json!(hash(&(
        "llmlang-stock-launcher-command-source/v1",
        &report
    ))?);
    Ok(report)
}

/// The closed source matcher fixes these exact argc/mode pairs, the initial
/// index 4, the only update, and the 64-byte guard before every append.
/// Check the argument windows and the arithmetic independently of the
/// projector catalogue and success of the vector allocation.
fn check_modes() -> Result<Vec<Value>> {
    let mut rows = Vec::new();
    for (mode, argc) in [0_u64, 1, 4, 4, 8, 8, 12, 6, 5, 6, 6, 6]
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
    report["first_unresolved_command_path"] = if report["frame_publication"]["status"]
        != "CHECKED_LINKED_RUST"
    {
        json!({"path": "/body/statements/1", "obligation": "exact published run_frame"})
    } else if report["vector_providers"][0]["status"] != "CHECKED_CONDITIONAL" {
        json!({"path": "/body/statements/9/initializer/then/0/initializer", "obligation": "exact stdlib.to_vec provider"})
    } else if report["vector_providers"][1]["status"] != "CHECKED_CONDITIONAL" {
        json!({"path": "/body/statements/9/initializer/then/3/body/2", "obligation": "exact stdlib.extend_from_slice provider"})
    } else {
        json!({
            "path": "/body/statements/9/initializer/then/3/body/2",
            "obligation": "checked reservation or sufficient writable capacity for each link append and observable allocation error",
        })
    };
    report["first_unresolved_projector"] = report["projectors"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|site| site["status"] != "EXACT_ROW_PRESENT")
        .cloned()
        .unwrap_or(Value::Null);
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
    let binding = catalog
        .get(FRAME_NAME)
        .ok_or_else(|| validation("published compiler lacks stock run_frame"))?;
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
    let (_, _, mut checked) = server.check_linked_publication_outputs(active)?;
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
    if requirement.qualified_interface != name || requirement.package_slot != "stdlib" {
        return Err(validation(
            "stock launcher requires its exact vector requirement",
        ));
    }
    let imports =
        unified_imports::from_rows(&owner.tables["imports"], false).map_err(validation)?;
    let slot = unified_imports::resolve_import(&imports, "stdlib", ImportType::NativePackage)
        .map_err(validation)?;
    let mut pins = RequiredPins::default();
    pins.path.push(owner.name.clone());
    let (_, stdlib) = pins
        .select(server, owner, slot)?
        .ok_or_else(|| pins.missing.expect("unresolved launcher stdlib pin"))?;
    let target = native::LINUX_X86_64;
    let selected = publication::select_package_binding(stdlib, &requirement, name, target)?;
    let inputs = stdlib.publication_inputs()?;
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
        stdlib,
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
        Ok(())
    }
}
