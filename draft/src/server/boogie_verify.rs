//! Check prepared scalar obligations and keep receipts for discharged procedures.

pub(super) mod probe;

use super::{
    boogie_lower, boogie_process, boogie_report,
    proof_receipts::ProofReceipts,
    run_timing,
    z3_solver::{configured_path, tracked_file_digest, tracked_file_digests},
};
use regex::Regex;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, OnceLock};

const TIMEOUT_SECONDS: u64 = 30;
static SUMMARY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"finished with ([0-9]+) verified, ([0-9]+) errors?").unwrap());
static INDETERMINATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)timed out|out of (?:resources?|memory)|inconclusive").unwrap()
});
static TOOL_FAILURE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)prover (?:error|warning)|fatal error|internal error").unwrap()
});

/// Interpret a single contract VC. A diagnostic can quote the assertion
/// even when the prover stopped before it could decide that assertion.
fn refinement_result(result: &Value) -> Result<(), &'static str> {
    if result["status"] == "timeout" {
        return Err("dependency refinement UNKNOWN (verification deadline exceeded)");
    }
    let output = format!("{}\n{}", result["stdout"].as_str().unwrap_or_default(),
        result["stderr"].as_str().unwrap_or_default());
    if result["status"] != "complete" || TOOL_FAILURE.is_match(&output) {
        return Err("dependency refinement ERROR (verifier failure)");
    }
    if INDETERMINATE.is_match(&output) {
        return Err("dependency refinement UNKNOWN (inconclusive result or solver limit reached)");
    }
    if result["returncode"] != 0 {
        return Err("dependency refinement ERROR (unsuccessful verifier exit)");
    }
    let mut summaries = SUMMARY.captures_iter(&output);
    let (Some(summary), None) = (summaries.next(), summaries.next()) else {
        return Err("dependency refinement ERROR (missing or repeated verifier summary)");
    };
    let pre = output.contains(boogie_lower::PROVIDER_REQUIREMENT);
    let post = output.contains(boogie_lower::PROVIDER_GUARANTEE);
    match (&summary[1], &summary[2]) {
        ("1", "0") if !pre && !post => Ok(()),
        ("0", "1") if pre && !post => Err("candidate public precondition may be stronger than required"),
        ("0", "1") if post && !pre => Err("candidate public guarantees may be weaker than required"),
        ("0", "2") if pre && post => Err(
            "candidate public precondition may be stronger and public guarantees may be weaker than required",
        ),
        ("0", "0") => Err("dependency refinement UNKNOWN (no procedure verified)"),
        _ => Err("dependency refinement ERROR (inconsistent verifier summary)"),
    }
}

/// Run the single contract-only VC without reusing body proofs.
pub(super) fn dependency_refinement(source: &str) -> super::Result<Value> {
    super::ci_trace::backend(|b| b.refinement_batches_requested += 1);
    let failure = |message: &str| super::ServerError::new("VerificationFailed", message);
    let boogie = executable("BOOGIE", "boogie")
        .map_err(|_| failure("dependency refinement ERROR (Boogie unavailable)"))?;
    let z3 = executable("Z3", "z3")
        .map_err(|_| failure("dependency refinement ERROR (Z3 unavailable)"))?;
    let tools = verifier_tools(&boogie, &z3, true).map_err(|(status, _)| {
        failure(&format!("dependency refinement {status} (verifier tool identification failed)"))
    })?;
    let result = boogie_process::run(&json!({"action":"prove", "source":source, "procedures":[]}));
    refinement_result(&result).map_err(failure)?;
    // Bind the exact query independently of the provider body proof.
    for (label, path, variable, default) in [
        ("Boogie", &boogie, "BOOGIE", "boogie"),
        ("Z3", &z3, "Z3", "z3"),
    ] {
        let changed = || failure(&format!("dependency refinement ERROR ({label} identity unavailable or changed)"));
        if executable(variable, default).map_err(|_| changed())? != *path
            || tools[label]["version"] == ""
            || tools[label]["executable_sha256"] != tracked_file_digest(path).map_err(|_| changed())?
        {
            return Err(changed());
        }
    }
    Ok(json!({
        "backend": "Boogie",
        "query_hash": format!("{:x}", Sha256::digest(source.as_bytes())),
        "tools": tools,
    }))
}

fn proof_cache(request: &Value, toolchain: &Value) -> Option<ProofReceipts> {
    let settings = &request["proof_cache"];
    let directory = PathBuf::from(settings["directory"].as_str()?);
    let mut environment: Vec<_> = std::env::vars_os()
        .map(|(key, value)| (key.as_bytes().to_vec(), value.as_bytes().to_vec()))
        .collect();
    environment.sort_unstable();
    let scope = probe::proof_scope(probe::ProofInputs {
        server: settings["server_digest"].clone(),
        tools: toolchain.clone(),
        environment,
    })?;
    Some(ProofReceipts::new(directory, scope))
}

fn executable(variable: &str, default: &str) -> io::Result<PathBuf> {
    configured_path(&std::env::var_os(variable).unwrap_or_else(|| default.into()))
}

fn verifier_tools(
    boogie: &Path, z3: &Path, _reuse_probe: bool,
) -> Result<Value, (&'static str, String)> {
    let mut tools = Map::new();
    for (label, path) in [("Boogie", boogie), ("Z3", z3)] {
        let run = || boogie_process::run(&json!({"action":"version", "tool":label}));
        let result = run();
        if result["status"] != "complete" || result["returncode"] != 0 {
            if result["status"] == "timeout" {
                return Err((
                    "UNKNOWN",
                    format!(
                        "{label} did not answer its version probe within the verification deadline"
                    ),
                ));
            }
            let detail = match result["status"].as_str() {
                Some("error") => result["message"].as_str().unwrap_or_default().to_owned(),
                _ => format!(
                    "stdout: {:?}, stderr: {:?}",
                    result["stdout"].as_str().unwrap_or_default().trim(),
                    result["stderr"].as_str().unwrap_or_default().trim(),
                ),
            };
            return Err((
                "ERROR",
                format!(
                    "the {label} version probe failed for {}: {detail}; scalar verification \
                     requires Boogie and Z3. Select supported executables using BOOGIE and Z3 or PATH",
                    path.display(),
                ),
            ));
        }
        let version = result["stdout"].as_str().unwrap_or_default().trim();
        let digest = match tracked_file_digest(path) {
            Ok(digest) => digest,
            Err(error) => return Err(("ERROR", error.message)),
        };
        tools.insert(
            label.into(),
            json!({"version":version, "executable_sha256":digest}),
        );
    }
    Ok(json!(tools))
}

fn managed_files(directory: &Path, deep: bool, files: &mut BTreeSet<PathBuf>) -> io::Result<()> {
    for entry in directory.read_dir()? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if deep && kind.is_dir() {
            managed_files(&path, true, files)?;
        } else if matches!(path.extension().and_then(|ext| ext.to_str()), Some("dll" | "json" | "so"))
            && (kind.is_file() || path.is_file())
        {
            // Regular entries still have their identities checked when hashed.
            // Follow file symlinks as before, without recursing through directory links.
            files.insert(path);
        }
    }
    Ok(())
}

fn toolchain_files(boogie: &Path, z3: &Path) -> super::Result<BTreeSet<PathBuf>> {
    let mut files = BTreeSet::from([boogie.to_owned(), z3.to_owned()]);
    if let Some(directory) = boogie.parent() {
        let store = directory.join(".store").join("boogie");
        if store.is_dir() {
            managed_files(&store, true, &mut files)?;
        }
        if boogie.with_extension("dll").is_file() || directory.join("BoogieDriver.dll").is_file() {
            managed_files(directory, false, &mut files)?;
        }
    }
    // A launcher alone does not identify the managed verifier it runs.
    // Other layouts are still checked normally, without verdict reuse.
    if !files.iter().any(|path| path.file_name().is_some_and(|name| name == "BoogieDriver.dll")) {
        return Err(super::ServerError::new("ToolError", "cannot fingerprint Boogie's managed verifier"));
    }
    let runtime = std::env::var_os("DOTNET_ROOT_X64")
        .or_else(|| std::env::var_os("DOTNET_ROOT"))
        .map(PathBuf::from)
        .or_else(|| {
            configured_path(std::ffi::OsStr::new("dotnet"))
                .ok()?
                .parent()
                .map(Path::to_owned)
        });
    if let Some(runtime) = runtime {
        let host = runtime.join("dotnet");
        if host.is_file() {
            files.insert(host);
        }
        for root in ["host/fxr", "shared/Microsoft.NETCore.App"] {
            let directory = runtime.join(root);
            if directory.is_dir() {
                managed_files(&directory, true, &mut files)?;
            }
        }
    }
    for runtime_file in ["libhostfxr.so", "libcoreclr.so", "System.Private.CoreLib.dll"] {
        if !files.iter().any(|path| path.file_name().is_some_and(|name| name == runtime_file)) {
            return Err(super::ServerError::new(
                "ToolError", format!("cannot identify Boogie's .NET runtime input {runtime_file}"),
            ));
        }
    }
    Ok(files)
}

fn toolchain(boogie: &Path, z3: &Path, tools: &Value) -> super::Result<Value> {
    let files = run_timing::measure("backend-detail", "discover Boogie and .NET files", || {
        toolchain_files(boogie, z3)
    })?;
    let solver = run_timing::measure("backend-detail", "fingerprint Boogie's loaded Z3", || {
        super::z3_solver::Solver::spawn()
    })?;
    let solver = solver.fingerprint.as_ref().ok_or_else(|| {
        super::ServerError::new("ToolError", "cannot fingerprint Boogie's Z3 toolchain")
    })?;
    let files = run_timing::measure("backend-detail", "digest Boogie and .NET files", || {
        Ok::<_, super::ServerError>(tracked_file_digests(files)?
            .into_iter()
            .map(|(path, digest, _)| (path.to_string_lossy().into_owned(), digest))
            .collect::<BTreeMap<_, _>>())
    })?;
    Ok(json!([tools, files, solver]))
}

fn verified(check: &Value, key: &str) -> bool {
    check[key] == "verified"
}

fn domain_inhabited(check: &Value, role: &str) -> bool {
    check["domains"][role]["status"] == "inhabited"
}

fn successful_parts(check: &Value) -> Value {
    let mut proof = Map::new();
    let mut domains = Map::new();
    for role in ["provided", "public"] {
        if domain_inhabited(check, role) {
            domains.insert(role.into(), check["domains"][role].clone());
        }
    }
    if domains.contains_key("provided") && verified(check, "body") {
        proof.insert("body".into(), json!("verified"));
    }
    if domains.len() == 2 && verified(check, "refinement") {
        proof.insert("refinement".into(), json!("verified"));
    }
    if !domains.is_empty() {
        proof.insert("domains".into(), json!(domains));
    }
    Value::Object(proof)
}

fn procedures_for(check: &Value) -> impl Iterator<Item = &str> {
    [
        check["body_procedure"].as_str(),
        check["refinement_procedure"].as_str(),
        check["domains"]["provided"]["procedure"].as_str(),
        check["domains"]["public"]["procedure"].as_str(),
    ].into_iter().flatten()
}

fn restore(check: &mut Value, proof: &Value, reused: &mut BTreeSet<String>) -> (usize, usize) {
    if !proof["domains"].is_object() {
        return (0, 0);
    }
    let mut restored = Vec::new();
    let mut probes = 0;
    for role in ["provided", "public"] {
        let Some(procedure) = check["domains"][role]["procedure"].as_str() else {
            continue;
        };
        let receipt = &proof["domains"][role];
        if receipt["status"] == "inhabited" && receipt["arguments"].is_object() {
            restored.push(procedure.to_owned());
            probes += 1;
            let mut domain = receipt.clone();
            domain["procedure"] = json!(procedure);
            check["domains"][role] = domain;
        }
    }
    let mut verified = 0;
    for (part, roles) in [
        ("body", &["provided"][..]),
        ("refinement", &["provided", "public"][..]),
    ] {
        if proof[part] == "verified" && roles.iter().all(|role| domain_inhabited(check, role)) {
            if let Some(procedure) = check[format!("{part}_procedure")].as_str() {
                restored.push(procedure.to_owned());
                check[part] = json!("verified");
                verified += 1;
            }
        }
    }
    if !restored.is_empty() {
        reused.extend(restored.iter().cloned());
        check["reused_procedures"] = json!(restored);
    }
    (verified, probes)
}

fn verdict(mut report: Value, status: &str, diagnostic: &str) -> Value {
    report["status"] = json!(status);
    report["diagnostic"] = json!(diagnostic);
    report
}

fn tool_error(report: Value, result: &Value) -> Value {
    if result["status"] == "timeout" {
        verdict(report, "UNKNOWN", "verification deadline exceeded")
    } else {
        verdict(
            report,
            "ERROR",
            result["message"]
                .as_str()
                .unwrap_or("cannot run verification tool"),
        )
    }
}

// Derived only from an immutable scalar projection or a fresh portable
// lowering. Never deserialize a receipt key or a verdict from the plan.
pub(super) struct Query {
    pub(super) canonical: String,
    modular: String,
}

pub(super) struct Prepared {
    source: String,
    source_hash: String,
    checks: Vec<Value>,
    contract_only: Value,
    queries: BTreeMap<String, Query>,
}

impl Prepared {
    pub(super) fn new(mut lowered: Value, manifest: &Value) -> super::Result<Self> {
        run_timing::measure("generator", "prepare Boogie query identities", || {
            let mut queries = BTreeMap::new();
            for (name, input) in lowered["proof_inputs"].as_object().expect("lowered inputs") {
                let query = (
                    "llmlang-boogie-query/v2", &manifest["language_version"],
                    &manifest["language_component_registry_digest"], input,
                );
                queries.insert(name.clone(), Query {
                    canonical: super::hash(&("llmlang-canonical-proof-query/v1", &query))?,
                    modular: super::hash(&query)?,
                });
            }
            let source = serde_json::from_value::<String>(lowered["source"].take())?;
            Ok(Self {
                source_hash: format!("{:x}", Sha256::digest(source.as_bytes())),
                source,
                checks: std::mem::take(lowered["checks"].as_array_mut().expect("typed checks")),
                contract_only: lowered["contract_only"].take(),
                queries,
            })
        })
    }
}

pub(super) enum Journal<'a, 'p> {
    Projected {
        history: &'a crate::verification_runs::History<'p>,
        identities: &'a Map<String, Value>,
        generic: &'a crate::generic_arithmetic::Projection,
    },
    Portable(Vec<&'p Value>),
}

pub(super) fn verify(
    request: &Value, program: &Value, contracts: &Value,
    prepared: &OnceLock<Prepared>,
    queries: &super::proof_derivations::Derivations<boogie_lower::Chunk>,
    policy: Option<Journal<'_, '_>>,
) -> super::Result<Value> {
    let prepared = if let Some(prepared) = prepared.get() {
        super::ci_trace::backend(|b| b.prepared_hits += 1);
        prepared
    } else {
        super::ci_trace::backend(|b| b.prepared_misses += 1);
        let lowered = run_timing::measure("backend-detail", "assemble Boogie obligations", || {
            let manifest = &request["package"]["manifest"];
            Prepared::new(boogie_lower::lower(program, contracts, manifest, queries)?, manifest)
        });
        match lowered {
            Ok(lowered) => prepared.get_or_init(|| lowered),
            Err(error) => return Ok(json!({"status":"UNSUPPORTED", "diagnostic":error.message, "checks":[]})),
        }
    };
    let source = prepared.source.as_str();
    let mut checks = prepared.checks.clone();
    let mut report = json!({
        "checks": checks, "boogie_source_sha256":prepared.source_hash,
        "timeout_seconds":TIMEOUT_SECONDS,
    });
    let mut reused = BTreeSet::new();
    let mut reused_verified = 0;
    let mut reused_probes = 0;
    let public_calls = request["package"]["tables"]["package_declarations"].is_object();
    // Rebuild the lowered query and its premises before accepting a run.
    // No local proof receipt or counterexample witness is synthesized.
    let mut body_queries = BTreeMap::new();
    for check in &mut checks {
        let name = check["function"].as_str().expect("typed function check");
        if public_calls && prepared.contract_only[name] == true {
            let query = &prepared.queries[name].modular;
            if let Some(Journal::Projected { identities, .. }) = &policy {
                let identity = &identities[name];
                if identity["provided_contract_hash"] == identity["required_or_public_contract_hash"] {
                    if let Some(implementation) = identity["implementation_hash"].as_str() {
                        body_queries.insert(implementation, query.as_str());
                    }
                }
            }
            check["modular_query_hash"] = json!(query);
        }
    }
    for check in &mut checks {
        let runs = match &policy {
            Some(Journal::Projected { history, identities, generic }) => {
                history.scalar(check, identities, &body_queries).or_else(|| {
                    generic.trusted(history, identities.get(check["function"].as_str()?)?)
                })
            }
            Some(Journal::Portable(runs)) => Some(runs.clone()),
            None => None,
        };
        let Some(runs) = runs else { continue };
        let procedures = procedures_for(check).map(str::to_owned).collect::<Vec<_>>();
        reused.extend(procedures.iter().cloned());
        reused_verified += 2;
        reused_probes += procedures.len().saturating_sub(2);
        check["trusted_runs"] = json!(runs.into_iter().map(|run| json!({
            "obligation_hash":run["obligation_hash"], "run_id":run["run_id"],
            "trusted":true, "certificate_rechecked":false, "solver_check_avoided":true,
        })).collect::<Vec<_>>());
        check["reused_procedures"] = json!(procedures);
        check["body"] = json!("verified");
        check["refinement"] = json!("verified");
        for domain in ["provided", "public"] {
            check["domains"][domain]["status"] = json!("inhabited");
        }
    }
    if !reused.is_empty() && checks.iter().all(|c| c.get("trusted_runs").is_some()) {
        report["reused_obligations"] = json!(reused.len());
        report["reused_checks"] = json!(checks.len());
        report["checks"] = json!(checks);
        return Ok(verdict(report, "VERIFIED", ""));
    }
    let (boogie, z3) = match (executable("BOOGIE", "boogie"), executable("Z3", "z3")) {
        (Ok(boogie), Ok(z3)) => (boogie, z3),
        (boogie, z3) => {
            super::ci_trace::backend(|b| b.missing_backend += 1);
            let missing = [
                ("Boogie", "BOOGIE", "boogie", boogie.is_err()),
                ("Z3", "Z3", "z3", z3.is_err()),
            ]
            .into_iter()
            .filter(|(_, _, _, absent)| *absent)
            .map(|(label, variable, name, _)| {
                format!("{label} was not found through the {variable} environment variable or as {name} on PATH")
            })
            .collect::<Vec<_>>()
            .join("; ");
            return Ok(verdict(
                report,
                "ERROR",
                &format!(
                    "{missing}; scalar verification requires Boogie and Z3. Select supported executables using BOOGIE and Z3 or PATH"
                ),
            ));
        }
    };
    report["tools"] = match verifier_tools(&boogie, &z3, request["proof_cache"].is_object()) {
        Ok(tools) => tools,
        Err((status, message)) => return Ok(verdict(report, status, &message)),
    };

    let fingerprint = if request["proof_cache"].is_object() {
        run_timing::measure("backend-detail", "fingerprint Boogie toolchain", || {
            toolchain(&boogie, &z3, &report["tools"])
        })
        .ok()
    } else {
        None
    };
    let cache = fingerprint
        .as_ref()
        .and_then(|toolchain| proof_cache(request, toolchain));
    let mut keys = BTreeMap::new();
    run_timing::measure("backend-detail", "derive Boogie keys and restore receipts", || {
        if let Some(cache) = &cache {
            for check in &mut checks {
                let name = check["function"]
                    .as_str()
                    .expect("typed function check")
                    .to_owned();
                let query = &prepared.queries[&name];
                if let Some(key) = cache.boogie_key(query) {
                    if let Some((verified, probes)) = cache.reuse(&key, |proof| {
                        let restored = restore(check, &proof, &mut reused);
                        (restored != (0, 0)).then_some(restored)
                    }) {
                        reused_verified += verified;
                        reused_probes += probes;
                    }
                    super::ci_trace::record(|| {
                        use super::ci_trace::Event;
                        let expected = procedures_for(check).count();
                        let decision = match check["reused_procedures"].as_array().map(Vec::len) {
                            Some(n) if n == expected => "receipt",
                            Some(_) => "partial",
                            None => "miss",
                        };
                        Some(Event::new("boogie_receipt", (query.modular.clone(), key.clone()),
                            cache.fingerprint().into(), decision, "lookup"))
                    });
                    keys.insert(name, key);
                }
            }
        }
        Ok::<_, super::ServerError>(())
    })?;
    let fresh = checks
        .iter()
        .flat_map(procedures_for)
        .filter(|name| !reused.contains(*name))
        .collect::<Vec<_>>();
    super::ci_trace::backend(|b| {
        for check in &checks {
            let name = check["function"].as_str().unwrap_or_default();
            if !keys.contains_key(name) {
                b.receipt_unavailable += 1;
            } else {
                match check["reused_procedures"].as_array().map(Vec::len) {
                    Some(n) if n == procedures_for(check).count() => b.receipt_full += 1,
                    Some(_) => b.receipt_partial += 1,
                    None => b.receipt_miss += 1,
                }
            }
        }
        b.procedures_restored += reused.len() as u64;
        b.procedures_fresh += fresh.len() as u64;
        b.scalar_batches_requested += u64::from(!fresh.is_empty());
    });
    if !reused.is_empty() {
        report["reused_obligations"] = json!(reused.len());
        report["reused_checks"] = json!(checks
            .iter()
            .filter(|check| verified(check, "body") && verified(check, "refinement"))
            .count());
    }
    if fresh.is_empty() {
        report["checks"] = json!(checks);
        report["boogie_summary"] = json!({
            "verified":reused_verified, "errors":reused_probes,
            "expected_input_domain_probe_errors":reused_probes,
        });
        return Ok(verdict(report, "VERIFIED", ""));
    }
    let procedures = if reused.is_empty() {
        Vec::new()
    } else if fresh.len() < reused.len() {
        fresh.iter().map(|name| format!("/proc:{name}")).collect()
    } else {
        reused
            .iter()
            .map(|name| format!("/noProc:{name}"))
            .collect()
    };
    let result =
        boogie_process::run(&json!({"action":"prove", "source":source, "procedures":procedures}));
    super::ci_trace::record(|| {
        use super::ci_trace::{digest, Event};
        Some(Event::new("boogie_batch", (digest(&source)?, digest(&procedures)?),
            cache.as_ref()?.fingerprint().into(), "submitted",
            if result["status"] == "complete" { "complete" } else { "other" }))
    });
    if result["status"] != "complete" {
        report["checks"] = json!(checks);
        return Ok(tool_error(report, &result));
    }
    // Attach the execution fact only after the complete direct batch.
    // Diagnostic counters and a restored summary cannot establish freshness.
    if request["force_scalar_batch"] == true && cache.is_none() && reused.is_empty() {
        report["fresh_scalar_batch"] = json!(true);
    }
    let output = format!(
        "{}{}",
        result["stdout"].as_str().unwrap_or_default(),
        result["stderr"].as_str().unwrap_or_default()
    )
    .replace("\r\n", "\n");
    let probes = run_timing::measure("backend-detail", "replay Boogie counterexamples", || {
        boogie_report::record(&request["package"], &output, &mut checks, program, contracts, &reused)
    })?;
    let summary = SUMMARY.captures(&output).and_then(|matched| {
        Some((
            matched[1].parse::<usize>().ok()?,
            matched[2].parse::<usize>().ok()?,
        ))
    });
    let indeterminate = INDETERMINATE.is_match(&output);
    let status = if let Some((verified_count, errors)) = summary {
        report["boogie_summary"] = json!({
            "verified":verified_count.saturating_add(reused_verified), "errors":errors.saturating_add(reused_probes),
            "expected_input_domain_probe_errors":probes.saturating_add(reused_probes),
        });
        let domains = checks
            .iter()
            .flat_map(|check| [&check["domains"]["provided"], &check["domains"]["public"]]);
        if indeterminate {
            "UNKNOWN"
        } else if TOOL_FAILURE.is_match(&output) {
            "ERROR"
        } else if domains.clone().any(|domain| domain["status"] == "empty") {
            "REJECTED"
        } else if errors > probes {
            let confirmed = checks
                .iter()
                .flat_map(|check| {
                    ["body_counterexamples", "refinement_counterexamples"]
                        .into_iter()
                        .flat_map(move |key| check[key].as_array().into_iter().flatten())
                })
                .any(|witness| {
                    matches!(
                        witness["status"].as_str(),
                        Some("confirmed-source" | "confirmed-contract")
                    )
                });
            if confirmed {
                "REJECTED"
            } else {
                "UNKNOWN"
            }
        } else if domains
            .clone()
            .any(|domain| domain["status"] != "inhabited")
        {
            "UNKNOWN"
        } else if result["returncode"] == 0
            && verified_count.checked_add(reused_verified) == Some(2 * checks.len())
            && errors == probes
            && checks
                .iter()
                .all(|check| verified(check, "body") && verified(check, "refinement"))
        {
            "VERIFIED"
        } else {
            "ERROR"
        }
    } else if indeterminate {
        "UNKNOWN"
    } else {
        "ERROR"
    };
    if let Some(cache) = &cache {
        if status != "ERROR"
            && !indeterminate
            && summary.is_some()
            && fingerprint.is_some_and(|prior| {
                toolchain(&boogie, &z3, &report["tools"]).is_ok_and(|after| prior == after)
            })
        {
            for check in &checks {
                let proof = successful_parts(check);
                if let Some(key) = check["function"].as_str().and_then(|name| keys.get(name)) {
                    if proof.as_object().is_some_and(|proof| !proof.is_empty()) {
                        cache.save(key, &proof);
                    }
                }
            }
        }
    }
    report["checks"] = json!(checks);
    Ok(verdict(report, status, &boogie_report::diagnostic(&output)))
}

#[cfg(test)]
mod toolchain_inventory_tests {
    use super::*;

    #[test]
    fn refinement_requires_one_conclusive_procedure() {
        let check = |stdout: &str, stderr: &str| {
            refinement_result(&json!({
                "status": "complete", "returncode": 0, "stdout": stdout, "stderr": stderr,
            }))
        };
        let success = "Boogie program verifier finished with 1 verified, 0 errors";
        assert!(check(success, success).unwrap_err().contains("ERROR"));
        assert!(check(success, "Prover error").unwrap_err().contains("ERROR"));
        let diagnostic = format!("{}\nBoogie program verifier finished with 0 verified, 1 error",
                                 boogie_lower::PROVIDER_GUARANTEE);
        assert!(check(&diagnostic, "out of resource").unwrap_err().contains("UNKNOWN"));
        assert!(check(&diagnostic, "Fatal error").unwrap_err().contains("ERROR"));
        assert!(check("Boogie program verifier finished with 0 verified, 0 errors, 1 out of resource", "")
            .unwrap_err().contains("UNKNOWN"));
    }

    #[test]
    fn proof_scope_preserves_v2_bytes_and_rechecks_every_input() {
        let _scope = probe::Scope::start();
        let make = || probe::ProofInputs {
            server: json!("renderer"),
            tools: json!([{"Boogie":"driver"}, {"lib.so":"runtime"}, {"Z3":"image"}]),
            environment: vec![(b"A".to_vec(), vec![0xff]), (b"B".to_vec(), b"flag".to_vec())],
        };
        let check = |input: probe::ProofInputs| {
            let prior = super::super::proof_receipts::digest(json!([
                "llmlang-rust-boogie-proof/v2", input.server, std::env::consts::ARCH,
                std::env::consts::OS, input.tools, TIMEOUT_SECONDS, input.environment,
            ])).unwrap();
            assert_eq!(probe::proof_scope(input).unwrap(), prior);
            prior
        };
        let initial = check(make());
        assert_eq!(check(make()), initial);
        let mut changed = make();
        changed.environment[0].1[0] = 0xfe;
        assert_ne!(check(changed), initial);
        let mut changed = make();
        changed.tools[1]["lib.so"] = json!("other");
        assert_ne!(check(changed), initial);
        let mut changed = make();
        changed.server = json!("different renderer");
        assert_ne!(check(changed), initial);
    }

    #[test]
    fn prepared_query_preserves_receipt_and_modular_identity() {
        let manifest = json!({"language_version":"edition","language_component_registry_digest":"registry"});
        let make = |manifest: &Value, input: Value| {
            let lowered = json!({"proof_inputs":{"f":input}, "source":"procedure f();", "checks":[]});
            let prepared = Prepared::new(lowered, manifest).unwrap();
            let prior = json!(["llmlang-boogie-query/v2", manifest["language_version"],
                               manifest["language_component_registry_digest"], input]);
            let query = &prepared.queries["f"];
            assert_eq!(query.modular, crate::hash(&prior).unwrap());
            let key = |solver: &str| {
                let cache = ProofReceipts::new(PathBuf::new(), solver.into());
                assert_eq!(cache.boogie_key(query), cache.key(&prior));
                cache.boogie_key(query).unwrap()
            };
            assert_ne!(key("current"), key("other"));
            key("current")
        };
        let input = json!([["body"],["linux-x86_64"],["public"]]);
        let initial = make(&manifest, input.clone());
        for i in 0..3 {
            let mut changed = input.clone();
            changed[i][0] = json!("different");
            assert_ne!(make(&manifest, changed), initial);
        }
        for key in ["language_version", "language_component_registry_digest"] {
            let mut changed = manifest.clone();
            changed[key] = json!("different");
            assert_ne!(make(&changed, input.clone()), initial);
        }
    }

    #[test]
    fn managed_files_preserve_symlink_rules_and_rediscover_added_inputs() {
        use std::fs;
        use std::os::unix::fs::symlink;

        let root = tempfile::tempdir().unwrap();
        let directory = root.path();
        fs::create_dir(directory.join("nested.dll")).unwrap();
        fs::write(directory.join("nested.dll/runtime.so"), b"runtime").unwrap();
        fs::write(directory.join("managed.dll"), b"old").unwrap();
        fs::write(directory.join("ignored.txt"), b"ignored").unwrap();
        symlink("nested.dll", directory.join("dir_link.dll")).unwrap();
        symlink("managed.dll", directory.join("alias.dll")).unwrap();
        symlink("missing.dll", directory.join("dangling.dll")).unwrap();

        let mut shallow = BTreeSet::new();
        managed_files(directory, false, &mut shallow).unwrap();
        assert_eq!(shallow, BTreeSet::from([
            directory.join("alias.dll"), directory.join("managed.dll"),
        ]));

        let inventory = || {
            let mut files = BTreeSet::new();
            managed_files(directory, true, &mut files).unwrap();
            files.into_iter().map(|path| {
                let digest = tracked_file_digest(&path).unwrap();
                (path, digest)
            }).collect::<BTreeMap<_, _>>()
        };
        let old = inventory();
        assert_eq!(old.keys().cloned().collect::<BTreeSet<_>>(), BTreeSet::from([
            directory.join("alias.dll"),
            directory.join("managed.dll"),
            directory.join("nested.dll/runtime.so"),
        ]));
        assert_eq!(inventory(), old);

        fs::write(directory.join("nested.dll/added.json"), b"{}").unwrap();
        let added = inventory();
        assert_eq!(added.len(), old.len() + 1);
        assert!(added.contains_key(&directory.join("nested.dll/added.json")));
        fs::write(directory.join("replacement"), b"new").unwrap();
        fs::rename(directory.join("replacement"), directory.join("managed.dll")).unwrap();
        let changed = inventory();
        assert_ne!(changed[&directory.join("managed.dll")], old[&directory.join("managed.dll")]);
        assert_eq!(changed[&directory.join("alias.dll")], changed[&directory.join("managed.dll")]);
    }
}
