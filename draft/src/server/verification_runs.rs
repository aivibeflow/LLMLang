//! Persist revision-scoped verification attempts and their portable reports.

use super::{hash, validation, Program, Result, Server, ServerError};
use llmlang_spg::Rows;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::path::Path;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy)]
struct Check<'a> {
    status: &'a str,
    evidence: &'a Value,
}

fn rows<'a>(report: &'a Value, field: &str) -> impl Iterator<Item = &'a Value> {
    report[field].as_array().into_iter().flatten()
}

fn scalar_status<'a>(report: &'a Value, check: &Value, part: &str) -> &'a str {
    let status = report["scalar_status"].as_str().unwrap_or("UNKNOWN");
    let domains = if part == "body" {
        &["provided"][..]
    } else {
        &["provided", "public"][..]
    };
    if domains
        .iter()
        .any(|role| check["domains"][role]["status"] == "empty")
        || rows(check, &format!("{part}_counterexamples")).any(|witness| {
            matches!(
                witness["status"].as_str(),
                Some("confirmed-source" | "confirmed-contract")
            )
        })
    {
        "REJECTED"
    } else if (matches!(status, "VERIFIED" | "REJECTED" | "UNKNOWN")
        || rows(check, "reused_procedures")
            .any(|procedure| procedure == &check[format!("{part}_procedure")]))
        && check[part] == "verified"
        && domains
            .iter()
            .all(|role| check["domains"][role]["status"] == "inhabited")
    {
        "VERIFIED"
    } else if matches!(status, "ERROR" | "UNSUPPORTED") {
        status
    } else {
        "UNKNOWN"
    }
}

fn obligation(row: &mut Value, context: &Value, input: &str) -> Result<String> {
    row["verification_context_hash"] =
        json!(hash(&("llmlang-verification-context/v2", input, context,))?);
    let id = hash(&("llmlang-verification-obligation/v1", &row))?;
    row["obligation_hash"] = json!(id);
    Ok(id)
}

struct Projection {
    input: String,
    obligations: Rows,
    outcomes: Rows,
}

fn project(
    program: &Program,
    dependencies: BTreeMap<String, &Program>,
    report: &Value,
) -> Result<Projection> {
    let mut bodies = BTreeMap::new();
    let mut refinements = BTreeMap::new();
    let mut public = BTreeMap::new();
    let mut call_checks = BTreeMap::new();
    let mut boundaries = BTreeMap::new();
    for check in rows(report, "checks") {
        let identity = &report["identities"][check["function"].as_str().unwrap_or_default()];
        let (Some(implementation), Some(required)) = (
            identity["implementation_hash"].as_str(),
            identity["required_or_public_contract_hash"].as_str(),
        ) else {
            continue;
        };
        if identity["provided_contract_hash"] == required {
            bodies.insert(
                implementation,
                Check {
                    status: scalar_status(report, check, "body"),
                    evidence: check,
                },
            );
            for witness in rows(check, "body_counterexamples") {
                if witness["kind"] == "callee-precondition"
                    && witness["status"] == "confirmed-source"
                {
                    let callee = &report["identities"][witness["invalid_call"]["callee"]
                        .as_str()
                        .unwrap_or_default()];
                    if let (Some(callee_id), Some(contract)) = (
                        callee["implementation_hash"].as_str(),
                        callee["required_or_public_contract_hash"].as_str(),
                    ) {
                        call_checks.insert(
                            (implementation, callee_id, contract, "precondition"),
                            Check {
                                status: "REJECTED",
                                evidence: witness,
                            },
                        );
                    }
                }
            }
        }
        refinements.insert(
            (implementation, required),
            Check {
                status: scalar_status(report, check, "refinement"),
                evidence: check,
            },
        );
    }
    for section in [
        "primitive_boundaries",
        "syscall_boundaries",
        "unsupported",
        "floating_checks",
        "syscall_checks",
        "concurrency_checks",
    ] {
        for entry in rows(report, section) {
            let (Some(implementation), Some(contract)) = (
                entry["implementation_hash"].as_str(),
                entry["contract_hash"].as_str(),
            ) else {
                continue;
            };
            let status = match entry["status"].as_str() {
                Some("VERIFIED") if entry.get("primitive_assumptions").is_some() => {
                    "PROVED_UNDER_ASSUMPTION"
                }
                Some(status) => status,
                None => "UNSUPPORTED",
            };
            let check = Check {
                status,
                evidence: entry,
            };
            match entry["kind"].as_str() {
                Some("body_conformance") => {
                    bodies.insert(implementation, check);
                }
                Some(
                    kind @ ("primitive_conformance" | "syscall_conformance" | "narrowing_range"),
                ) => {
                    let primitive = entry["primitive"].as_str().unwrap_or_default();
                    boundaries.insert((implementation, contract, kind, primitive), check);
                }
                Some("public_refinement") => {
                    if let Some(interface) = entry["interface_hash"].as_str() {
                        public.insert((implementation, interface), check);
                    }
                }
                Some("callee_precondition") => {
                    if let Some(callee) = entry["callee_impl_hash"].as_str() {
                        call_checks
                            .insert((implementation, callee, contract, "precondition"), check);
                    }
                }
                Some("call_refinement") => {
                    if let Some(caller) = entry["caller_impl_hash"].as_str() {
                        call_checks.insert((caller, implementation, contract, "refinement"), check);
                    }
                }
                _ => {}
            }
        }
    }

    let tables: BTreeMap<_, _> = program
        .tables
        .iter()
        .filter(|(table, rows)| {
            !matches!(
                table.as_str(),
                "verification_runs" | "verification_obligations"
            ) && (table.as_str() != "exports" || !rows.is_empty())
        })
        .collect();
    let calls: BTreeMap<_, _> = program.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| row["kind"] == "call_compatibility")
        .collect();
    let input = hash(&(
        "llmlang-verification-input/v1",
        &program.name,
        &program.manifest,
        &program.selection,
        tables,
        calls,
        dependencies.keys().collect::<Vec<_>>(),
        "linux-x86_64",
    ))?;
    let mut obligations = BTreeMap::new();
    let mut outcomes = BTreeMap::new();
    let mut add = |mut row: Value, mut context: Value, check: Check<'_>| -> Result<()> {
        if check.evidence.get("execution").is_some() && check.evidence.get("model").is_some() {
            for key in ["model", "language_version", "target", "primitive_assumptions"] {
                context[key] = check.evidence[key].clone();
            }
        }
        let id = obligation(&mut row, &context, &input)?;
        obligations.insert(id.clone(), row);
        outcomes.insert(
            id,
            json!({"status": check.status, "context": context, "check": check.evidence}),
        );
        Ok(())
    };
    for (implementation, check) in &bodies {
        if let Some(function) = program.tables["functions"].get(*implementation) {
            add(
                json!({"kind": "body_conformance", "caller_impl_hash": implementation}),
                json!({"contract_hash": function["provided_contract_hash"]}),
                *check,
            )?;
        }
    }
    for ((implementation, contract, kind, primitive), check) in boundaries {
        if program.tables["functions"].contains_key(implementation) {
            add(
                json!({"kind": "body_conformance", "caller_impl_hash": implementation}),
                json!({"contract_hash": contract, "check_kind": kind, "primitive": primitive}),
                check,
            )?;
        }
    }
    let unsupported_state = rows(report, "unsupported").filter(|check| {
        matches!(check["kind"].as_str(), Some("state_contract" | "managed_region_update"))
    });
    let state_checks = unsupported_state
        .chain(rows(report, "state_construction_checks"))
        .chain(rows(report, "state_mutation_checks"))
        .chain(rows(report, "managed_region_checks"));
    for check in state_checks {
        let Some(implementation) = check["implementation_hash"].as_str() else {
            continue;
        };
        if program.tables["functions"].contains_key(implementation) {
            let mut context = json!({
                "contract_hash": check["contract_hash"], "rule_hash": check["rule_hash"],
                "check_boundary": check["check_boundary"], "check_kind": check["kind"],
                "callee_impl_hash": check["callee_impl_hash"],
                "step": check["step"], "writes": check["writes"], "reads": check["reads"],
            });
            if let Some(path) = check.get("component_path") {
                context["component_path"] = path.clone();
                context["root_struct_impl_hash"] = check["root_struct_impl_hash"].clone();
            }
            if check["kind"] == "managed_region_update" {
                context["phase"] = check["phase"].clone();
                context["role_mapping"] = check["role_mapping"].clone();
                if let Some(range) = check.get("input_range") {
                    context["input_range"] = range.clone();
                }
            }
            if let Some(required) = check.get("required_contract_hash") {
                context["required_contract_hash"] = required.clone();
            }
            if let Some(projection) = check.get("parent_projection") {
                context["parent_projection"] = projection.clone();
            }
            if let Some(step) = check.get("callee_step") {
                context["callee_step"] = step.clone();
            }
            add(
                json!({"kind": "structure_contract_check", "caller_impl_hash": implementation,
                       "struct_impl_hash": check["struct_impl_hash"]}),
                context,
                Check { status: check["status"].as_str().unwrap_or("UNSUPPORTED"), evidence: check },
            )?;
        }
    }
    for binding in program.tables["bindings"].values() {
        let implementation = binding["impl_hash"].as_str().expect("validated binding");
        let interface = binding["interface_hash"]
            .as_str()
            .expect("validated binding");
        let contract = std::iter::once(program)
            .chain(dependencies.values().copied())
            .find_map(|owner| owner.tables["interfaces"].get(interface))
            .and_then(|row| row["public_contract_hash"].as_str())
            .expect("validated interface");
        if let Some(check) = public
            .get(&(implementation, interface))
            .or_else(|| refinements.get(&(implementation, contract)))
        {
            add(
                json!({"kind": "public_refinement", "caller_impl_hash": implementation, "public_contract_hash": contract}),
                json!({"binding": binding}),
                *check,
            )?;
        }
    }
    for case in rows(report, "process_cases") {
        let implementation = &case["implementation_hash"];
        let contract = &case["contract_hash"];
        let mut row = json!({"kind": "body_conformance", "caller_impl_hash": implementation});
        if case["contract_role"] != "provided" {
            row["kind"] = json!("public_refinement");
            row["public_contract_hash"] = contract.clone();
        }
        add(
            row,
            json!({"process_rule_hash": case["rule_hash"], "contract_hash": contract}),
            Check {
                status: case["status"].as_str().unwrap_or("NOT_RUN"),
                evidence: case,
            },
        )?;
    }
    let packages = std::iter::once(program).chain(dependencies.values().copied());
    let preconditions: BTreeSet<_> = packages
        .flat_map(|owner| owner.tables["contract_rules"].values())
        .filter(|rule| rule["kind"] == "requires")
        .filter_map(|rule| rule["contract_hash"].as_str())
        .collect();
    for (id, call) in &program.tables["verification_obligations"] {
        if call["kind"] != "call_compatibility" {
            continue;
        }
        let caller = call["caller_impl_hash"].as_str().expect("validated caller");
        let callee = call["callee_impl_hash"].as_str().expect("validated callee");
        let contract = call["caller_required_contract_hash"]
            .as_str()
            .expect("validated contract");
        let precondition = call_checks
            .get(&(caller, callee, contract, "precondition"))
            .or_else(|| {
                bodies.get(caller).filter(|check| {
                    check.evidence.get("function").is_some() && check.status == "VERIFIED"
                })
            });
        let refinement = call_checks
            .get(&(caller, callee, contract, "refinement"))
            .or_else(|| refinements.get(&(callee, contract)));
        if precondition.is_none() && refinement.is_none() {
            continue;
        }
        let precondition_status = precondition.map_or_else(
            || {
                if preconditions.contains(contract) {
                    "UNKNOWN"
                } else {
                    "VERIFIED"
                }
            },
            |check| check.status,
        );
        let refinement_status = refinement.map_or("UNKNOWN", |check| check.status);
        let statuses = [precondition_status, refinement_status];
        let status = [
            "REJECTED",
            "ERROR",
            "UNSUPPORTED",
            "UNKNOWN",
            "PROVED_UNDER_ASSUMPTION",
        ]
        .into_iter()
        .find(|status| statuses.contains(status))
        .unwrap_or(if statuses == ["VERIFIED", "VERIFIED"] {
            "VERIFIED"
        } else {
            "UNKNOWN"
        });
        outcomes.insert(id.clone(), json!({
            "status": status, "precondition": precondition.map(|check| check.evidence),
            "precondition_status": precondition_status,
            "refinement": refinement.map(|check| check.evidence), "refinement_status": refinement_status,
        }));
    }
    Ok(Projection {
        input,
        obligations,
        outcomes,
    })
}

pub(super) fn record(
    server: &Server,
    program: &mut Program,
    verification: &mut Value,
) -> Result<()> {
    let report = &verification["report"]["report"];
    let Projection {
        input,
        obligations,
        outcomes,
    } = project(program, server.dependency_packages(program)?, report)?;
    if outcomes.is_empty() {
        return Ok(());
    }

    let checked_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| ServerError::new("ToolError", error.to_string()))?
        .as_nanos()
        .to_string();
    let toolchain = toolchain(server, report)?;
    let toolchain_digest = hash(&("llmlang-verification-toolchain/v1", &toolchain))?;
    let evidence = json!({
        "schema": "llmlang-verification-evidence/v1", "input_digest": input, "toolchain": toolchain,
        "checked_at": checked_at, "outcomes": outcomes, "verification": verification,
    });
    let bytes = serde_json::to_vec(&evidence)?;
    let evidence_ref = format!("verification/{:x}.json", Sha256::digest(&bytes));
    copy_blob(&server.root, &evidence_ref, &bytes)?;

    program
        .tables
        .get_mut("verification_obligations")
        .unwrap()
        .extend(obligations);
    let runs = program.tables.get_mut("verification_runs").unwrap();
    let mut ids = Vec::new();
    for (obligation_hash, outcome) in outcomes {
        let run_id = hash(&(
            "llmlang-verification-run/v1",
            &obligation_hash,
            &evidence_ref,
        ))?;
        runs.insert(run_id.clone(), json!({
            "run_id": run_id, "obligation_hash": obligation_hash, "status": outcome["status"],
            "toolchain_digest": toolchain_digest, "evidence_ref": evidence_ref, "checked_at": checked_at,
        }));
        ids.push(run_id);
    }
    verification["run_ids"] = json!(ids);
    Ok(())
}

pub(super) fn file_digest(path: &Path) -> Result<String> {
    let mut digest = Sha256::new();
    std::io::copy(&mut File::open(path)?, &mut digest)?;
    Ok(format!("{:x}", digest.finalize()))
}

pub(super) fn server_digest() -> Result<&'static str> {
    static SERVER_DIGEST: OnceLock<String> = OnceLock::new();
    Ok(match SERVER_DIGEST.get() {
        Some(digest) => digest,
        None => {
            let digest = file_digest(Path::new("/proc/self/exe"))?;
            SERVER_DIGEST.get_or_init(|| digest)
        }
    })
}

fn toolchain(server: &Server, report: &Value) -> Result<Value> {
    use super::Backend;
    let external = match &server.backend {
        Backend::Native { worker } => worker.as_deref(),
        Backend::External(path) => Some(path.as_path()),
    };
    let mut sources = BTreeMap::new();
    if let Some(backend) = external {
        sources.insert("backend".to_owned(), file_digest(backend)?);
        let support = backend.with_file_name("scalar_verification");
        for name in [
            "contract.py", "frontend.py", "runtime.py", "verify.py", "floating.py", "proof_cache.py",
        ] {
            let path = support.join(name);
            if path.is_file() {
                sources.insert(name.to_owned(), file_digest(&path)?);
            }
        }
        if report["process_status"].as_str().is_some_and(|status| status != "NOT_RUN") {
            sources.insert("process_contract.py".to_owned(), file_digest(&backend.with_file_name("process_contract.py"))?);
        }
        if matches!(&server.backend, Backend::External(_)) && report.get("concurrency_checks").is_some() {
            for name in ["concurrency_verification.py", "memory_model.py"] {
                sources.insert(name.to_owned(), file_digest(&backend.with_file_name(name))?);
            }
        }
        if matches!(&server.backend, Backend::External(_)) && report.get("state_solver").is_some() {
            sources.insert("state.py".to_owned(), file_digest(&support.join("state.py"))?);
        }
    }
    let mut result = json!({"server": server_digest()?, "sources": sources,
        "scalar_tools": report["tools"], "floating_solver": report["floating_solver"]});
    if let Some(solver) = report.get("state_solver") {
        result["state_solver"] = solver.clone();
    }
    if matches!(&server.backend, Backend::Native { .. }) && report.get("concurrency_checks").is_some() {
        result["concurrency_model"] = json!(super::concurrency_execution::MODEL_PROFILE);
    }
    if matches!(&server.backend, Backend::Native { .. })
        && (report.get("state_solver").is_some() || report.get("floating_solver").is_some())
    {
        let state = server.state_solver.lock()
            .map_err(|_| super::ServerError::new("ToolError", "state solver lock failed"))?;
        result["z3_toolchain"] = json!(state.as_ref().and_then(|solver| solver.fingerprint.as_ref()));
    }
    Ok(result)
}

fn copy_blob(root: &Path, reference: &str, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let directory = root.join("verification");
    fs::create_dir_all(&directory)?;
    let mut temp = tempfile::NamedTempFile::new_in(&directory)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(root.join(reference))
        .map_err(|error| error.error)?;
    Ok(())
}

pub(super) fn copy_evidence(program: &Program, from: &Path, to: &Path) -> Result<()> {
    let references: BTreeSet<_> = program.tables["verification_runs"]
        .values()
        .filter_map(|row| row["evidence_ref"].as_str())
        .collect();
    for reference in references {
        let Some(digest) = reference
            .strip_prefix("verification/")
            .and_then(|path| path.strip_suffix(".json"))
        else {
            continue;
        };
        if digest.len() != 64
            || !digest
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        {
            return Err(validation("invalid verification evidence reference"));
        }
        let bytes = fs::read(from.join(reference))?;
        if format!("{:x}", Sha256::digest(&bytes)) != digest {
            return Err(validation("verification evidence digest mismatch"));
        }
        copy_blob(to, reference, &bytes)?;
    }
    Ok(())
}
