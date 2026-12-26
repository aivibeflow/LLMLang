//! Persist verification outcomes for revision-scoped obligations.

use super::{hash, proof_receipts::ProofReceipts, Program, Result, Server, ServerError};
use llmlang_spg::{Rows, VerificationCertificate};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::path::Path;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

const RUN_COLUMNS: [&str; 5] = [
    "run_id",
    "obligation_hash",
    "status",
    "toolchain_digest",
    "checked_at",
];

pub(super) fn check_layout(program: &Program) -> Result<()> {
    for row in program.tables["verification_runs"].values() {
        let current = row.as_object().is_some_and(|fields| {
            fields.len() == RUN_COLUMNS.len() + usize::from(fields.contains_key("certificate"))
                && RUN_COLUMNS
                    .iter()
                    .all(|field| fields.get(*field).is_some_and(Value::is_string))
                && fields.get("certificate").is_none_or(|certificate| {
                    serde_json::from_value::<VerificationCertificate>(certificate.clone()).is_ok()
                })
        });
        if !current {
            return Err(ServerError::new(
                "UnsupportedProfile",
                "verification runs use another record layout; migrate an offline state copy with --migrate-v11-copy",
            ));
        }
    }
    Ok(())
}

// Current MCP publications use the server's versioned evidence identities.
// Generic SPG fixtures may have opaque run ids. This checks identity only,
// never whether an imported attempt proves the current verification query.
pub(super) fn check_identities(program: &Program) -> Result<()> {
    if !program.unified {
        return Ok(());
    }
    let obligations = &program.tables["verification_obligations"];
    for (key, row) in obligations {
        let mut inputs = row.clone();
        if inputs.as_object_mut().and_then(|fields| fields.remove("obligation_hash"))
            != Some(json!(key))
            || hash(&("llmlang-verification-obligation/v1", inputs))? != *key
        {
            return Err(super::validation("verification obligation identity mismatch"));
        }
    }
    for (key, row) in &program.tables["verification_runs"] {
        let field = |name: &str| row[name].as_str()
            .ok_or_else(|| super::validation(format!("invalid verification run {name}")));
        let obligation = field("obligation_hash")?;
        if !obligations.contains_key(obligation) {
            return Err(super::validation("verification run references a missing obligation"));
        }
        if field("run_id")? != key || run_identity(
            obligation, field("status")?, field("toolchain_digest")?, field("checked_at")?,
        )? != *key {
            return Err(super::validation("verification run identity mismatch"));
        }
    }
    Ok(())
}

pub(super) fn migrate_rows(program: &mut Program) -> Result<()> {
    for row in program.tables.get_mut("verification_runs").unwrap().values_mut() {
        if let Some(fields) = row.as_object_mut() {
            fields.retain(|field, _| field == "certificate" || RUN_COLUMNS.contains(&field.as_str()));
        }
    }
    check_layout(program)
}

#[derive(Clone, Copy)]
struct Check<'a> {
    status: &'a str,
    evidence: &'a Value,
}

fn rows<'a>(report: &'a Value, field: &str) -> impl Iterator<Item = &'a Value> {
    report[field].as_array().into_iter().flatten()
}

pub(super) fn scalar_status<'a>(report: &'a Value, check: &Value, part: &str) -> &'a str {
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

fn projection_input(program: &Program, dependencies: &BTreeMap<String, &Program>) -> Result<String> {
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
    if program.unified {
        let selected = dependencies.values().map(|provider| {
            Ok((&provider.name, provider.publication_inputs()?))
        }).collect::<Result<BTreeMap<_, _>>>()?;
        return hash(&(
            "llmlang-unified-verification-input/v1",
            &program.name, &program.manifest, &program.selection,
            tables, calls, selected, "linux-x86_64",
        ));
    }
    hash(&(
        "llmlang-verification-input/v1",
        &program.name,
        &program.manifest,
        &program.selection,
        tables,
        calls,
        dependencies.keys().collect::<Vec<_>>(),
        "linux-x86_64",
    ))
}

fn sequence_context(check: &Value, query_digest: &str) -> Value {
    if check["kind"] == super::frame_layout::PROOF_KIND {
        return json!({"check_kind": check["kind"], "contract_hash": check["contract_hash"],
            "body_hash": check["body_hash"], "providers": check["providers"],
            "certificate_query_digest": query_digest});
    }
    let mut context = json!({"check_kind": "sequence_rule", "contract_hash": check["contract_hash"],
        "rule_hash": check["rule_hash"], "certificate_query_digest": query_digest});
    // The same equation can be derived under different trap assumptions
    // or selected calls. Bind the premises supplied by the typed job,
    // independently of predicate spelling and of the solver wire.
    for key in [
        "primitive_assumptions", "c_string_providers", "join_providers", "framing_providers",
        "vector_providers", "iterator_providers", "read_providers", "byte_update_provider",
        "owned_byte_provider",
    ] {
        if let Some(value) = check.get(key) {
            context[key] = value.clone();
        }
    }
    context
}

pub(super) fn state_context(check: &Value) -> Value {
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
        for key in ["input_range", "input_ranges", "property", "protocol_context", "protocol_query"] {
            if let Some(value) = check.get(key) {
                context[key] = value.clone();
            }
        }
    }
    // Retain the exact release selection for bounded and mixed ownership paths.
    if check.get("selected_cleanups").is_some() {
        for key in ["selected_cleanups", "owner_exit", "exit", "error_code"] {
            if let Some(value) = check.get(key) {
                context[key] = value.clone();
            }
        }
    }
    for key in ["owned_moves", "loan_update", "immutable_exits", "transfer_release", "projected_input_digest", "initializer_call", "partial_initialization", "cleanup_sequence", "guard_value", "shared_arguments", "argument_paths", "argument_slots", "parameter_index", "type_hash", "layout_hash", "root_type_hash", "root_layout_hash", "required_contract_hash",
                "parent_projection", "component_projection", "callee_step", "certificate_query_digest",
                "observation_call_chain", "declared_boundary", "rule_kind", "record_words", "record_enums"] {
        if let Some(value) = check.get(key) {
            context[key] = value.clone();
        }
    }
    context
}

fn sequence_row(check: &Value) -> Value {
    json!({"kind": "body_conformance", "caller_impl_hash": check["implementation_hash"]})
}

// Supplemental body equation scoped to the role using it. In particular
// this is never a verdict on the entire call-compatibility obligation.
fn equation_context(check: &Value) -> Value {
    if check.get("typed_paths").is_some() {
        return json!({"check_kind":"closed-record-valuation/v1","role":check["kind"],
            "rule_hash":check["rule_hash"],"contract_hash":check["contract_hash"],
            "struct_impl_hash":check["struct_impl_hash"],"typed_paths":check["typed_paths"],
            "context_hash":check["context_hash"],"certificate_query_digest":check["record_equation_key"]});
    }
    json!({"check_kind":"unsigned_decimal_equation/v1", "role":check["kind"],
        "rule_hash":check["rule_hash"], "contract_hash":check["contract_hash"],
        "struct_impl_hash":check["struct_impl_hash"], "signature":check["signature"],
        "interface_hash":check["interface_hash"], "caller_impl_hash":check["caller_impl_hash"],
        "certificate_query_digest":check["record_equation_key"]})
}

fn state_row(check: &Value) -> Value {
    json!({"kind": "structure_contract_check", "caller_impl_hash": check["implementation_hash"],
           "struct_impl_hash": check["struct_impl_hash"]})
}

/// Candidate rows are indexed separately from the solver receipts. The
/// historical projection scopes the premise environment conservatively.
pub(super) struct History<'a> {
    program: &'a Program,
    input: String,
    runs: BTreeMap<&'a str, Vec<&'a Value>>,
    provenance: ProofReceipts,
    linked: Vec<(BTreeSet<String>, Self)>,
    pub(super) embedded: bool,
}

impl<'a> History<'a> {
    pub fn selected(server: &Server, program: &'a Program, dependencies: &BTreeMap<String, &Program>) -> Result<Self> {
        Self::from_inputs(server, program, dependencies, false)
    }

    pub fn open(
        server: &'a Server, program: &'a Program, package: &llmlang_spg::Package, checks: &[Value],
    ) -> Result<Self> {
        let dependencies = server.dependency_packages(program)?;
        let mut history = Self::from_inputs(server, program, &dependencies, false)?;
        if program.unified && !checks.is_empty() {
            history.link(server, &dependencies, package, checks)?;
        }
        Ok(history)
    }

    /// Only the current owner's independently checkable sequence certificates
    /// can enter a scoped Linux check. Use exactly its selected providers. A
    /// different projection cannot match the stored obligation. Never reopen
    /// other slots or offer plain verdict rows to a scoped check.
    pub fn selected_certificates(
        server: &Server, program: &'a Program, dependencies: &BTreeMap<String, &Program>,
    ) -> Result<Self> {
        Self::from_inputs(server, program, dependencies, true)
    }

    /// A linked Linux plan can contain a dependency's implementations.
    /// Bind only a unique selected owner with the same function row. Use the
    /// other selected inputs as-is: a missing or extra provider changes the
    /// projection and is a miss. Do not resolve any unselected import here.
    pub fn selected_output(
        server: &Server, program: &'a Program, dependencies: &BTreeMap<String, &'a Program>,
        package: &llmlang_spg::Package, checks: &[Value],
    ) -> Result<Self> {
        let mut history = Self::selected_certificates(server, program, dependencies)?;
        history.link(server, dependencies, package, checks)?;
        Ok(history)
    }

    fn link(
        &mut self, server: &Server, dependencies: &BTreeMap<String, &'a Program>,
        package: &llmlang_spg::Package, checks: &[Value],
    ) -> Result<()> {
        for (id, provider) in dependencies {
            if !provider.unified || !provider.tables["verification_runs"].values()
                .any(|r| r.get("certificate").is_some()) {
                continue;
            }
            let mut implementations = BTreeSet::new();
            for check in checks {
                let Some(key) = check["implementation_hash"].as_str() else { continue };
                if check["kind"] != "body_conformance" || self.program.tables["functions"].contains_key(key)
                    || dependencies.values().filter(|p| p.tables["functions"].contains_key(key)).count() != 1 {
                    continue;
                }
                if provider.tables["functions"].get(key).is_some_and(|r| package.tables["functions"].get(key) == Some(r)) {
                    implementations.insert(key.to_owned());
                }
            }
            if !implementations.is_empty() {
                let mut selected = dependencies.clone();
                selected.remove(id);
                let owner = Self::selected_certificates(server, provider, &selected)?;
                self.linked.push((implementations, owner));
            }
        }
        Ok(())
    }

    fn from_inputs(
        server: &Server, program: &'a Program, dependencies: &BTreeMap<String, &Program>,
        certificates_only: bool,
    ) -> Result<Self> {
        let input = projection_input(program, dependencies)?;
        let mut runs = BTreeMap::<_, Vec<_>>::new();
        for row in program.tables["verification_runs"].values() {
            if certificates_only && row.get("certificate").is_none() {
                continue;
            }
            if row["status"] == "VERIFIED" {
                if let Some(id) = row["obligation_hash"].as_str() {
                    runs.entry(id).or_default().push(row);
                }
            }
        }
        Ok(Self { program, input, runs, provenance: provenance(server), linked: Vec::new(), embedded: false })
    }

    pub fn trace_identity(&self, check: &Value, sequence: Option<&str>) -> Option<(String, String)> {
        // Trace the same selected owner's premises as the history lookup.
        let (mut row, context, owner) = match sequence {
            Some(key) => (sequence_row(check), sequence_context(check, key), self.sequence_owner(check)),
            None => (state_row(check), state_context(check), None),
        };
        let id = obligation(&mut row, &context, &owner.unwrap_or(self).input).ok()?;
        Some((id, row["verification_context_hash"].as_str()?.to_owned()))
    }

    pub fn sequence(&self, check: &Value, digest: &str) -> impl Iterator<Item = &'a Value> + '_ {
        let owner = self.sequence_owner(check).unwrap_or(self);
        owner.candidates(sequence_row(check), sequence_context(check, digest))
    }

    fn sequence_owner(&self, check: &Value) -> Option<&Self> {
        check["implementation_hash"].as_str().and_then(|id| {
            self.linked.iter().find(|(ids, _)| ids.contains(id)).map(|(_, owner)| owner)
        })
    }

    // Restrict this first route to the exact approved signature and flat
    // copyable declaration/layout. Projection also binds all resolved rows.
    pub fn decimal_owner(&self, job: &Value) -> bool {
        const RECORD: &str = "48942927b2643dfce0709bc0d866ff0303151f733d19bc656d0c5ad2337f2706";
        const LAYOUT: &str = "ef62982a40f4dbe836c8a1787bf01d1d2351f24795cdbad26c581663b5c04258";
        const SIGNATURE: &str = "524be8fbc94b4c387fb52dc660ac5d5f6af1670c9e0cf32c22656b45230e11a8";
        let tables = &self.program.tables;
        if self.embedded || !matches!(job["kind"].as_str(),
            Some("body_conformance" | "public_refinement" | "call_refinement")) {
            return false;
        }
        let Some(function) = job["implementation_hash"].as_str().and_then(|id| tables["functions"].get(id))
            else { return false };
        if self.program.unified {
            return job["struct_impl_hash"] == RECORD && tables["structures"].contains_key(RECORD)
                && tables["structure_layouts"].get(LAYOUT).is_some_and(|layout| layout["struct_impl_hash"] == RECORD)
                && function["function_signature_hash"] == SIGNATURE;
        }
        // The labeled scalar record stores every member in its own declaration.
        // This proves only the logical digit equations. Do not infer an ABI
        // layout or substitute this representation for a missing unified row.
        const LABEL: &str = "19118acf82c50d9d93ef61edfa7ff6214802e41a48c66f5e6b06f085856afc2a";
        const LABEL_SIGNATURE: &str = "be473640c9d14074e3d1054ecb5e1325acdfbd348b9ba24bf283e1ec2b51b03f";
        job["struct_impl_hash"] == LABEL && self.program.name == "stdlib"
            && function["function_signature_hash"] == LABEL_SIGNATURE
            && tables["function_signatures"].contains_key(LABEL_SIGNATURE)
            && tables["structures"].get(LABEL).is_some_and(|row| {
                let fields: Vec<_> = (0..20).rev().map(|i| json!({
                    "name":format!("digit_{i:02}"), "type":"U8"
                })).collect();
                row["canonical_declaration"] == json!({
                    "name":"stdlib.DecimalDigits", "parents":[], "copy_policy":"copyable", "fields":fields
                })
            })
    }

    pub fn decimal_trace_identity(&self, check: &Value) -> Option<(String, String)> {
        let mut row = sequence_row(check);
        let id = obligation(&mut row, &equation_context(check), &self.input).ok()?;
        Some((id, row["verification_context_hash"].as_str()?.to_owned()))
    }

    pub fn closed_result_owner(&self, job: &Value) -> bool {
        if !self.program.unified || self.embedded {
            return false;
        }
        let Some(id) = job["implementation_hash"].as_str() else {
            return false;
        };
        let Some(f) = self.program.tables["functions"].get(id) else {
            return false;
        };
        f["provided_contract_hash"] == job["contract_hash"]
            && f["function_signature_hash"] == job["typed_paths"]["signature_hash"]
            && self.program.tables["static_variables"].values().any(|s| {
                s["struct_impl_hash"] == job["struct_impl_hash"]
                    && s["canonical_initializer"]
                        .as_str()
                        .and_then(|c| llmlang_spg::structure_layout::static_call(c).ok())
                        .is_some_and(|(i, p)| i == id && job["contract_hash"] == p)
            })
    }

    pub fn equation(&self, check: &Value) -> impl Iterator<Item = &'a Value> + '_ {
        self.candidates(sequence_row(check), equation_context(check))
    }

    pub fn protocol(&self, check: &Value) -> impl Iterator<Item = &'a Value> + '_ {
        self.candidates(state_row(check), state_context(check))
    }

    pub fn state(&self, check: &Value) -> impl Iterator<Item = &'a Value> + '_ {
        let row = state_row(check);
        let exact = state_context(check);
        // Older Alethe rows have only the scoped state context. They are
        // candidates for replay; only Carcara can admit them against today's wire.
        let mut legacy = exact.clone();
        legacy.as_object_mut().expect("state context").remove("certificate_query_digest");
        self.candidates(row.clone(), exact).chain(self.candidates(row, legacy))
    }

    fn candidates(&self, mut row: Value, context: Value) -> impl Iterator<Item = &'a Value> + '_ {
        let candidates = obligation(&mut row, &context, &self.input).ok().and_then(|key| {
            (self.program.tables["verification_obligations"].get(&key) == Some(&row))
                .then(|| self.runs.get(key.as_str())).flatten()
        });
        candidates.into_iter().flatten().rev().copied()
    }

    pub fn certificate_hit(&self, result: &mut Value, run: &Value) {
        let local = self.marker(run).is_some();
        super::ci_trace::backend(|b| {
            if local { b.local_certificates += 1; } else { b.package_certificates += 1; }
        });
        self.describe_certificate(result, run);
    }

    pub(super) fn describe_certificate(&self, result: &mut Value, run: &Value) {
        let local = self.marker(run).is_some();
        report_hit(result, run, if local { "local" } else { "package" }, true);
        if let Some(owner) = self.sequence_owner(result) {
            result["verification_run_reuse"]["provider"] = json!(owner.program.name);
        }
    }

    pub fn verdict_hit(&self, result: &mut Value, run: &Value, key: &str) -> bool {
        if run.get("certificate").is_some() || self.marker(run).as_ref().and_then(|row| row["proof_key"].as_str()) != Some(key) {
            return false;
        }
        let _ = super::cache_stats::verdict(Some(()));
        super::ci_trace::backend(|b| b.local_verdicts += 1);
        report_hit(result, run, "local", false);
        true
    }

    fn marker(&self, run: &Value) -> Option<Value> {
        // Hash the *entire* row, including toolchain, status and any certificate.
        // A run ID alone does not cover certificate bytes.
        let id = self.provenance.key(run)?;
        self.provenance.read(&id)
    }
}

fn provenance(server: &Server) -> ProofReceipts {
    ProofReceipts::new(server.root.join("run-provenance"), "llmlang-local-run/v1".into())
}

fn report_hit(result: &mut Value, run: &Value, source: &str, certificate: bool) {
    result["verification_run_reuse"] = json!({
        "run_id": run["run_id"], "obligation_hash": run["obligation_hash"], "source": source,
        "certificate_rechecked": certificate, "solver_check_avoided": true,
    });
}

struct Attempt<'a> {
    registered_primitive: bool,
    status: &'a str,
    certificate: Option<&'a Value>,
    local_proof_key: Option<&'a str>,
    local_certificate: bool,
    reused_run_id: Option<&'a str>,
}

struct Projection<'a> {
    obligations: Rows,
    outcomes: BTreeMap<String, Attempt<'a>>,
}

fn project<'a>(
    program: &Program,
    dependencies: BTreeMap<String, &Program>,
    report: &'a Value,
) -> Result<Projection<'a>> {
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
        "record_result_checks",
        "generic_arithmetic_checks",
        "syscall_checks",
        "concurrency_checks",
        "sequence_checks",
        "pointer_origin_checks",
        "native_cleanup_checks",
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
                    kind @ ("primitive_conformance" | "syscall_conformance" | "narrowing_range" | "array_bounds"),
                ) => {
                    let primitive = entry["primitive"].as_str().unwrap_or_default();
                    boundaries.insert((implementation, contract, kind, primitive), check);
                }
                Some("public_refinement") => {
                    if let Some(interface) = entry["interface_hash"].as_str() {
                        public.insert((implementation, interface), check);
                        if entry.get("specializations").is_some() {
                            refinements.insert((implementation, contract), check);
                        }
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

    // The root query proves the conjunction of the destination invariant
    // and all guarded call preconditions. A failed conjunction alone does
    // not establish which precondition failed. Keep refinement independent.
    for row in rows(report, "state_construction_checks") {
        if row["component_path"] != json!([]) || row["status"] != "VERIFIED" { continue; }
        let Some(caller) = row["implementation_hash"].as_str() else { continue };
        for site in row["projected_calls"].as_array().into_iter().flatten() {
            if let (Some(callee),Some(contract)) = (site["callee_impl_hash"].as_str(),site["required_contract_hash"].as_str()) {
                call_checks.insert((caller,callee,contract,"precondition"), Check{status:"VERIFIED",evidence:row});
            }
        }
    }
    let input = projection_input(program, &dependencies)?;
    let mut obligations = BTreeMap::new();
    let mut outcomes = BTreeMap::new();
    let mut add = |mut row: Value, mut context: Value, check: Check<'a>| -> Result<()> {
        if let Some(specializations) = check.evidence["specializations"].as_array() {
            context["integer_types"] = json!(specializations.iter()
                .map(|case| &case["integer_type"]).collect::<Vec<_>>());
        }
        if check.evidence.get("execution").is_some() && check.evidence.get("model").is_some() {
            for key in ["model", "language_version", "target", "primitive_assumptions"] {
                context[key] = check.evidence[key].clone();
            }
        }
        if program.unified && context["check_kind"] == "primitive_conformance" {
            context["primitive_contract_hash"] = check.evidence["primitive_contract_hash"].clone();
            context["target"] = check.evidence["target"].clone();
        }
        if let Some(proof) = check.evidence.get("provider_cleanup_proof_hash") {
            context["provider_cleanup_proof_hash"] = proof.clone();
        }
        // A scalar theorem about the retained public declaration has
        // exactly the premises used to build its Boogie query. Its
        // applicability to the selected providers is a separate check in
        // dependency_upgrade. Other checks keep the full resolution input.
        let premise = if let Some(forward) = check.evidence.get("public_forward") {
            // Only the checked identity tail is modular. Never reuse a provider
            // verdict, promote an assumed run or drop the binding context.
            let caller = row["caller_impl_hash"].as_str().unwrap_or_default();
            let function = program.tables["functions"].get(caller)
                .ok_or_else(|| super::validation("missing public forwarding caller"))?;
            if !program.unified || check.status != "PROVED_UNDER_ASSUMPTION"
                || !matches!(row["kind"].as_str(), Some("body_conformance" | "public_refinement"))
                || check.evidence["contract_hash"] != function["provided_contract_hash"]
                || super::errno_adapter::forward::proof(&program.package(), function)?.as_ref() != Some(forward)
            {
                return Err(super::validation("changed public forwarding evidence"));
            }
            forward["query_hash"].as_str().ok_or_else(|| super::validation("missing public forwarding query"))?
        } else {
            check.evidence["modular_query_hash"].as_str()
                .filter(|_| program.unified && check.evidence["function"].is_string())
                .unwrap_or(&input)
        };
        let id = obligation(&mut row, &context, premise)?;
        let certificate = if check.status == "VERIFIED"
            && (row["kind"] == "structure_contract_check" || context.get("certificate_query_digest").is_some()) {
            check.evidence.get("checked_certificate")
        } else {
            None
        };
        obligations.insert(id.clone(), row);
        outcomes.insert(id, Attempt {
            registered_primitive: context["check_kind"] == "primitive_conformance"
                && check.status == "ASSUMED"
                && check.evidence["primitive_contract_hash"].is_string()
                && check.evidence["primitive_contract"].is_object(),
            status: check.status,
            certificate,
            local_proof_key: (check.status == "VERIFIED" && (context.get("certificate_query_digest").is_some()
                || context["phase"] == "runtime_protocol" && context["protocol_query"].is_string()))
                .then(|| check.evidence["local_run_proof_key"].as_str()).flatten(),
            local_certificate: certificate.is_some()
                && check.evidence["verification_run_reuse"]["source"] != "package",
            reused_run_id: check.evidence["verification_run_reuse"]["run_id"].as_str(),
        });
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
    for check in rows(report, "record_result_checks") {
        if check["status"] == "VERIFIED" && check["record_equation_key"].is_string()
            && check.get("checked_certificate").is_some()
            && check["implementation_hash"].as_str().is_some_and(|id| program.tables["functions"].contains_key(id)) {
            add(sequence_row(check), equation_context(check), Check { status: "VERIFIED", evidence: check })?;
        }
    }
    for check in rows(report, "sequence_checks") {
        let (Some(implementation), Some(digest)) = (
            check["implementation_hash"].as_str(),
            check["history_query_digest"].as_str(),
        ) else { continue };
        if check["status"] == "VERIFIED" && program.tables["functions"].contains_key(implementation) {
            add(sequence_row(check), sequence_context(check, digest),
                Check { status: "VERIFIED", evidence: check })?;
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
            add(
                state_row(check), state_context(check),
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
        outcomes.insert(id.clone(), Attempt {
            registered_primitive: false,
            status, certificate: None, local_proof_key: None, local_certificate: false, reused_run_id: None,
        });
    }
    Ok(Projection {
        obligations,
        outcomes,
    })
}

/// Use the same projection and recorder as commit. Preserve the exact IDs
/// of registered primitive obligations for the migration-only VF-4 gate.
pub(super) fn record_migration(
    server: &Server, program: &mut Program, report: &Value,
) -> Result<BTreeSet<String>> {
    let projection = project(program, server.dependency_packages(program)?, report)?;
    let assumptions = projection.outcomes.iter()
        .filter(|(_, attempt)| attempt.registered_primitive)
        .map(|(id, _)| id.clone())
        .collect();
    record_projection(server, program, report, projection)?;
    Ok(assumptions)
}

pub(super) fn record(
    server: &Server,
    program: &mut Program,
    verification: &mut Value,
) -> Result<()> {
    let report = &verification["report"]["report"];
    let projection = project(program, server.dependency_packages(program)?, report)?;
    let ids = record_projection(server, program, report, projection)?;
    if !ids.is_empty() {
        verification["run_ids"] = json!(ids);
    }
    clear_proof_keys(verification);
    Ok(())
}

pub(super) fn record_portable(
    server: &Server, program: &mut Program, attempt: super::provider_admission::PortableAttempt,
) -> Result<Value> {
    let (caller, input, admission, mut report) = attempt.close(program)?;
    let provided = &program.tables["functions"][&caller]["provided_contract_hash"];
    let binding = program.tables["bindings"].values().next()
        .expect("validated single portable caller binding");
    let mut body = json!({"kind": "body_conformance", "caller_impl_hash": caller});
    let mut refinement = json!({"kind": "public_refinement", "caller_impl_hash": caller,
        "public_contract_hash": provided});
    let body_id = obligation(&mut body, &json!({"contract_hash": provided,
        "portable_provider_admission": admission}), &input)?;
    let refinement_id = obligation(&mut refinement, &json!({"binding": binding,
        "portable_provider_admission": admission}), &input)?;
    // Existing authoring call rows pin a concrete callee. This proof supplies
    // an interface premise, so it does not certify those rows.
    let outcomes = [&body_id, &refinement_id].into_iter().map(|id| {
        (id.clone(), Attempt {
            registered_primitive: false,
            status: "VERIFIED", certificate: None, local_proof_key: None,
            local_certificate: false, reused_run_id: None,
        })
    }).collect();
    let projection = Projection {
        obligations: BTreeMap::from([(body_id, body), (refinement_id, refinement)]),
        outcomes,
    };
    let alias = report["checks"][0]["function"].as_str()
        .ok_or_else(|| super::validation("missing portable caller proof identity"))?;
    report["identities"] = json!({(alias): {
        "implementation_hash": caller, "provided_contract_hash": provided,
        "required_or_public_contract_hash": provided,
    }});
    let ids = record_projection(server, program, &report, projection)?;
    Ok(json!({"report": {"ok": true, "report": report}, "run_ids": ids}))
}

fn record_projection(
    server: &Server, program: &mut Program, report: &Value, projection: Projection<'_>,
) -> Result<Vec<String>> {
    let Projection { obligations, outcomes } = projection;
    if outcomes.is_empty() {
        return Ok(Vec::new());
    }

    let checked_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| ServerError::new("ToolError", error.to_string()))?
        .as_nanos()
        .to_string();
    let toolchain = toolchain(server, report)?;
    let toolchain_digest = hash(&("llmlang-verification-toolchain/v1", &toolchain))?;

    program
        .tables
        .get_mut("verification_obligations")
        .unwrap()
        .extend(obligations);
    let runs = program.tables.get_mut("verification_runs").unwrap();
    let mut ids = Vec::new();
    let provenance = provenance(server);
    for (obligation_hash, attempt) in outcomes {
        if let Some(id) = attempt.reused_run_id.filter(|id| {
            runs.get(*id).is_some_and(|row| row["status"] == attempt.status
                && row["obligation_hash"] == obligation_hash
                // A v2 run ID excludes the certificate. Only cite the row
                // whose complete evidence was replayed for this attempt.
                && row.get("certificate") == attempt.certificate)
        }) {
            ids.push(id.to_owned());
            continue;
        }
        let certificate = attempt.certificate
            .map(|certificate| serde_json::from_value::<VerificationCertificate>(certificate.clone()))
            .transpose()?;
        let (run_id, row) = run_row(
            &obligation_hash, attempt.status, &toolchain_digest, &checked_at, certificate,
        )?;
        if attempt.local_proof_key.is_some() || attempt.local_certificate {
            if let Some(id) = provenance.key(&row) {
                provenance.save(&id, &json!({"proof_key": attempt.local_proof_key}));
            }
        }
        runs.insert(run_id.clone(), row);
        ids.push(run_id);
    }
    Ok(ids)
}

fn clear_proof_keys(verification: &mut Value) {
    for section in ["sequence_checks", "managed_region_checks"] {
        for check in verification["report"]["report"].get_mut(section).and_then(Value::as_array_mut).into_iter().flatten() {
            check.as_object_mut().expect("proof check object").remove("local_run_proof_key");
        }
    }
}

fn run_identity(
    obligation: &str, status: &str, toolchain: &str, checked_at: &str,
) -> Result<String> {
    hash(&("llmlang-verification-run/v2", obligation, status, toolchain, checked_at))
}

fn run_row(
    obligation_hash: &str,
    status: &str,
    toolchain_digest: &str,
    checked_at: &str,
    certificate: Option<VerificationCertificate>,
) -> Result<(String, Value)> {
    let run_id = run_identity(obligation_hash, status, toolchain_digest, checked_at)?;
    let mut row = json!({
        "run_id": run_id, "obligation_hash": obligation_hash, "status": status,
        "toolchain_digest": toolchain_digest, "checked_at": checked_at,
    });
    if let Some(certificate) = certificate.filter(VerificationCertificate::fits_local_run) {
        row["certificate"] = serde_json::to_value(certificate)?;
    }
    Ok((run_id, row))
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
            #[cfg(target_os = "linux")]
            let executable = Path::new("/proc/self/exe");
            #[cfg(target_os = "macos")]
            let executable = &std::env::current_exe()?;
            let digest = file_digest(executable)?;
            SERVER_DIGEST.get_or_init(|| digest)
        }
    })
}

fn toolchain(server: &Server, report: &Value) -> Result<Value> {
    let mut result = json!({"server": server_digest()?, "sources": {},
        "scalar_tools": report["tools"], "floating_solver": report["floating_solver"]});
    if let Some(solver) = report.get("state_solver") {
        result["state_solver"] = solver.clone();
    }
    if let Some(solver) = report.get("sequence_solver") {
        result["sequence_solver"] = solver.clone();
    }
    let certificate_tools: BTreeMap<_, _> = [
        "state_construction_checks", "state_mutation_checks", "record_result_checks",
        "managed_region_checks", "sequence_checks",
    ].iter().flat_map(|section| rows(report, section)).filter_map(|row| {
        let evidence = &row["certificate_evidence"];
        Some((evidence["query_digest"].as_str()?, &evidence["tools"]))
    }).collect();
    if !certificate_tools.is_empty() {
        result["certificate_tools"] = json!(certificate_tools);
    }
    if let Some(protocol) = report.get("completion_protocol") {
        if protocol != super::completion_protocol::evidence()? {
            return Err(super::validation("completion report does not match the current protocol"));
        }
        result["completion_protocol"] = json!({
            "profile":protocol["profile"], "model_hash":protocol["model_hash"],
            "source_hash":protocol["syntax"]["source_hash"],
            "primitive_runtime_digest":super::primitive_contracts::runtime_digest()?,
        });
    }
    if report.get("concurrency_checks").is_some() {
        let models = report["concurrency_checks"].as_array().into_iter().flatten()
            .filter_map(|r| r["model"].as_str()).collect::<std::collections::BTreeSet<_>>();
        result["concurrency_model"] = if models.len() == 1 { json!(models.first()) } else { json!(models) };
    }
    if report.get("state_solver").is_some() || report.get("floating_solver").is_some() {
        let state = server.state_solver.lock()
            .map_err(|_| super::ServerError::new("ToolError", "state solver lock failed"))?;
        result["z3_toolchain"] = json!(state.as_ref().and_then(|solver| solver.fingerprint.as_ref()));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labeled_decimal_needs_the_original_field_order_signature_and_profile() -> Result<()> {
        let state = crate::tests::private_state_directory();
        let server = Server::open(state.path())?;
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/stdlib");
        let (program, _) = Server::load_snapshot(&root)?;
        let record = "19118acf82c50d9d93ef61edfa7ff6214802e41a48c66f5e6b06f085856afc2a";
        let implementation = "9d5c2d551c6ef2bc1c1114da27fab94e53e29b302d5250751727eff21a265f1d";
        let job = json!({"kind":"body_conformance", "struct_impl_hash":record,
                         "implementation_hash":implementation});
        let accepts = |p: &Program| -> Result<bool> {
            Ok(History::selected_certificates(&server, p, &BTreeMap::new())?.decimal_owner(&job))
        };
        assert!(accepts(&program)?);
        let mut changed = program.clone();
        changed.tables.get_mut("structures").unwrap().get_mut(record).unwrap()
            ["canonical_declaration"]["fields"].as_array_mut().unwrap().swap(0,1);
        assert!(!accepts(&changed)?);
        let mut changed = program.clone();
        changed.tables.get_mut("functions").unwrap().get_mut(implementation).unwrap()
            ["function_signature_hash"] = json!("wrong");
        assert!(!accepts(&changed)?);
        let mut changed = program.clone();
        changed.name = "elsewhere".into();
        assert!(!accepts(&changed)?);
        let mut history = History::selected_certificates(&server, &program, &BTreeMap::new())?;
        history.embedded = true;
        assert!(!history.decimal_owner(&job));
        let mut join = json!({"predicate":"joins_byte_sequences(values, separator)",
                             "primitive_assumptions":["current"]});
        let context = sequence_context(&join,"wire");
        join["primitive_assumptions"] = json!(["stale"]);
        assert_ne!(context, sequence_context(&join,"wire"));
        Ok(())
    }

    #[test]
    fn decimal_equations_need_current_layout_owner_and_role() -> Result<()> {
        let state = crate::tests::private_state_directory();
        let mut server = Server::open(state.path())?;
        let roots = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/profiles/linux-framing");
        for name in ["builtin", "syscalls"] {
            server.call("import_package", json!({"path": roots.join(name)}))?;
        }
        let (program, _) = Server::load_snapshot(&roots.join("stdlib"))?;
        let dependencies = server.dependency_packages(&program)?;
        let package = server.combine_selected(&program, &dependencies)?;
        let plan = server.prepare_selected_backend("verify", &program, &package, None, &dependencies, false)?;
        let history = History::selected_certificates(&server, &program, &dependencies)?;
        let mut changed = program.clone();
        changed.tables.get_mut("structure_layouts").unwrap().clear();
        let stale = History::selected_certificates(&server, &changed, &dependencies)?;
        let incomplete = History::selected_certificates(&server, &program, &BTreeMap::new())?;
        let mut ids = BTreeSet::new();
        let jobs = plan.request["record_result_jobs"].as_array().unwrap();
        assert_eq!(jobs.len(), 3);
        for job in jobs {
            assert!(history.decimal_owner(job));
            assert!(!stale.decimal_owner(job));
            let query = super::super::proof_receipts::digest(json!([
                "llmlang-u64-decimal/v1",
                "ac60a171102d1fa8bbaa58ce1b72af0772d47b8de055fd9bb76ddd7e7cc6fd11",
                job
            ])).unwrap();
            let mut check = job.clone();
            check["record_equation_key"] = json!(query);
            let run = history.equation(&check).next().expect("fresh role");
            assert_eq!(run["certificate"]["format"], "llmlang-u64-decimal/v1");
            let (identity, context) = history.decimal_trace_identity(&check).unwrap();
            assert_eq!(run["obligation_hash"], identity);
            assert!(!context.is_empty());
            let mut row = check.clone();
            row.as_object_mut().unwrap().remove("record_result");
            row["status"] = json!("VERIFIED");
            row["solver_check"] = json!(false);
            row["checked_certificate"] = run["certificate"].clone();
            row["certificate_evidence"] = json!({
                "query_digest":query,"wire_digest":"ac60a171102d1fa8bbaa58ce1b72af0772d47b8de055fd9bb76ddd7e7cc6fd11",
                "source":"replayed","tools":{"format":"llmlang-u64-decimal/v1","checker":"native-u64-decimal/v1"}
            });
            history.describe_certificate(&mut row, run);
            let accepts = |value: &Value| crate::state_solver::verified_record_result(
                job, value, &plan.request["package"]["manifest"], Some(&history),
            );
            assert!(accepts(&row));
            if job["kind"] == "body_conformance" {
                // Keep the ID and obligation fixed while changing only the
                // stored payload between independent replay and recording.
                let report = json!({"record_result_checks":[row]});
                let mut current = program.clone();
                let record = |p: &mut Program| {
                    let projection = project(p, dependencies.clone(), &report)?;
                    record_projection(&server, p, &report, projection)
                };
                let id = run["run_id"].as_str().unwrap();
                assert!(record(&mut current)?.iter().any(|key| key == id));
                current.tables.get_mut("verification_runs").unwrap().get_mut(id).unwrap()
                    ["certificate"]["payload"] = json!("AQID");
                let recorded = record(&mut current)?;
                assert!(!recorded.iter().any(|key| key == id));
                assert!(recorded.iter().any(|key| {
                    let saved = &current.tables["verification_runs"][key];
                    saved["obligation_hash"] == run["obligation_hash"]
                        && saved["certificate"] == run["certificate"]
                }));
            }
            for field in ["kind", "checked_certificate", "record_equation_key", "unexpected"] {
                let mut wrong = row.clone();
                wrong[field] = json!("stale");
                assert!(!accepts(&wrong), "{field}");
            }
            let mut wrong = row.clone();
            wrong["verification_run_reuse"]["source"] = json!("local");
            assert!(!accepts(&wrong));
            row["solver_check"] = json!(true);
            assert!(!accepts(&row));
            ids.insert(run["obligation_hash"].as_str().unwrap());
            assert!(stale.equation(&check).next().is_none());
            assert!(incomplete.equation(&check).next().is_none());
            for field in ["kind", "contract_hash", "rule_hash", "struct_impl_hash", "caller_impl_hash",
                          "interface_hash", "implementation_hash", "record_equation_key", "signature"] {
                let mut wrong = check.clone();
                wrong[field] = json!("stale");
                assert!(history.equation(&wrong).next().is_none(), "{field}");
            }
        }
        assert_eq!(ids.len(), 3);
        Ok(())
    }

    #[test]
    fn scoped_sequence_history_requires_the_selected_projection_and_the_actual_rule() -> Result<()> {
        let state = crate::tests::private_state_directory();
        let mut server = Server::open(state.path())?;
        let roots = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/profiles/linux-framing");
        for name in ["builtin", "syscalls"] {
            server.call("import_package", json!({"path": roots.join(name)}))?;
        }
        let (program, _) = Server::load_snapshot(&roots.join("stdlib"))?;
        let dependencies = server.dependency_packages(&program)?;
        let package = server.combine_selected(&program, &dependencies)?;
        let plan = server.prepare_selected_backend("verify", &program, &package, None, &dependencies, false)?;
        let history = History::selected_certificates(&server, &program, &dependencies)?;
        let incomplete = History::selected_certificates(&server, &program, &BTreeMap::new())?;
        assert_ne!(history.input, incomplete.input);
        assert!(history.runs.values().flatten().all(|r| r.get("certificate").is_some()));
        let mut matches = BTreeSet::new();
        let mut matched_rows = 0;
        for check in &plan.sequence_checks {
            if check["kind"] != "body_conformance" { continue; }
            let Some(wire) = check["conditions"].as_str() else { continue };
            let key = crate::boolean_certificates::key(&plan.request["package"]["manifest"], wire).unwrap();
            if check.get("c_string_providers").is_some() {
                assert_eq!(key, CSTRING);
                // U133 changed the trap runtime. Both certificates retain the same
                // wire and find/append providers, but only the current one applies.
                let current = "0af75fb35de38cbb0a8b4a27e12f42a67a0bc7a4d460d5bcdd1ff664925fcc73";
                let prior = "cc1bac2ad92a53bc313b3803fecc06cadfcfff788ac6ac64c5f84003c34c0bd2";
                assert_eq!(history.trace_identity(check, Some(&key)).unwrap().0, current,
                    "selected trap assumption and both providers must match the current run");
                assert!(history.runs.contains_key(prior));
                let mut candidates = history.sequence(check, &key);
                let run = candidates.next().expect("current CString certificate");
                assert_eq!(run["obligation_hash"], current);
                assert_eq!(run["run_id"], "52a5288cc4697522a92d8abd27b9fa7dabea91f2b37599d423d3b8707c1a49dc");
                assert!(candidates.next().is_none());
            }
            if history.sequence(check, &key).next().is_none() { continue; }
            matches.insert(key.clone());
            matched_rows += 1;
            if key == CSTRING {
                for path in ["/c_string_providers/0/implementation_hash", "/c_string_providers/0/rule_hash",
                    "/c_string_providers/1/implementation_hash", "/c_string_providers/1/rule_hash",
                    "/primitive_assumptions/0"] {
                    let mut changed = check.clone();
                    *changed.pointer_mut(path).unwrap() = json!("other");
                    assert!(history.sequence(&changed, &key).next().is_none());
                }
            }
            if key == CSTRING || key == SEARCH || key == "13051dc7861f3479c10c875ddf7a0255326e43962e32c086340d4bc33ec026eb" {
                let run = history.sequence(check, &key).next().unwrap();
                let mut changed = program.clone();
                changed.tables.get_mut("verification_obligations").unwrap()
                    .get_mut(run["obligation_hash"].as_str().unwrap()).unwrap()["verification_context_hash"] = json!("stale");
                let stale = History::selected_certificates(&server, &changed, &dependencies)?;
                assert!(stale.sequence(check, &key).next().is_none());
            }
            assert!(incomplete.sequence(check, &key).next().is_none());
            assert!(history.sequence(check, "altered wire").next().is_none());
            for field in ["rule_hash", "contract_hash", "implementation_hash"] {
                let mut changed = check.clone();
                changed[field] = json!("other");
                assert!(history.sequence(&changed, &key).next().is_none());
            }
        }
        assert_eq!((matched_rows, matches.len()), (11, 10));
        assert!(matches.contains(CSTRING));
        assert!(matches.contains(SEARCH));
        Ok(())
    }

    const CSTRING: &str = "feee615c7a544f31ff3a619368b311c7d8c5f897e670dc01c8887290c8b1d71b";
    const SEARCH: &str = "abad8e8ae90819bf22af437d84d115cb6833c01f31a774b14b63079e84c0a48e";

    #[test]
    fn linked_history_uses_only_the_exact_unique_selected_owner() -> Result<()> {
        let state = crate::tests::private_state_directory();
        let mut server = Server::open(state.path())?;
        let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
        let roots = packages.join("profiles/linux-framing");
        for name in ["builtin", "syscalls"] {
            server.call("import_package", json!({"path": roots.join(name)}))?;
        }
        let (provider, _) = Server::load_snapshot(&roots.join("stdlib"))?;
        let (consumer, _) = Server::load_snapshot(&packages.join("bootstrap_spg_framing"))?;
        let mut deps = server.dependency_packages(&provider)?;
        let own = server.combine_selected(&provider, &deps)?;
        let plan = server.prepare_selected_backend("verify", &provider, &own, None, &deps, false)?;
        let owner = History::selected_certificates(&server, &provider, &deps)?;
        let check = plan.sequence_checks.iter().find(|c| {
            c["kind"] == "body_conformance" && c["predicate"] == "first_byte(bytes, needle)"
        }).unwrap();
        let id = check["implementation_hash"].as_str().unwrap();
        let selected = BTreeSet::from([id]);
        let run = owner.sequence(check, SEARCH).next().unwrap();
        deps.insert(super::super::catalog_key(&provider)?, &provider);
        let mut linked = server.combine_selected(&consumer, &deps)?;
        let downstream = server.prepare_selected_backend(
            "verify", &consumer, &linked, Some(&selected), &deps, false,
        )?;
        // Compare complete jobs (including assumptions), not just predicates.
        assert!(downstream.sequence_checks.contains(check));
        let wire = check["conditions"].as_str().unwrap();
        assert_eq!(crate::boolean_certificates::key(&downstream.request["package"]["manifest"], wire).as_deref(), Some(SEARCH));
        let root = History::selected_certificates(&server, &consumer, &deps)?;
        assert!(root.sequence(check, SEARCH).next().is_none());
        let select = |deps, package: &llmlang_spg::Package| -> Result<_> {
            let history = History::selected_output(&server, &consumer, deps, package, &downstream.sequence_checks)?;
            let candidate = history.sequence(check, SEARCH).next().cloned();
            if let Some(selected_run) = &candidate {
                let (id, context) = history.trace_identity(check, Some(SEARCH)).unwrap();
                assert_eq!(selected_run["obligation_hash"], id);
                assert_eq!(provider.tables["verification_obligations"][&id]["verification_context_hash"], context);
            }
            Ok(candidate)
        };
        assert_eq!(select(&deps, &linked)?.as_ref(), Some(run));
        // Hold the implementation, rule, wire and owner fixed. Adding a
        // runtime premise or a selected call must miss the original proof.
        for (key, premise) in [
            ("primitive_assumptions", json!(["different-trap"])),
            ("owned_byte_provider", json!({"implementation_hash":"other","contract_hash":"changed"})),
        ] {
            let mut changed = check.clone();
            changed[key] = premise;
            assert!(owner.sequence(&changed, SEARCH).next().is_none());
        }
        let mut missing = deps.clone();
        missing.retain(|_, p| p.name != "syscalls");
        assert!(select(&missing, &linked)?.is_none());
        let mut ambiguous = deps.clone();
        ambiguous.insert("duplicate".into(), &provider);
        assert!(select(&ambiguous, &linked)?.is_none());
        linked.tables.get_mut("functions").unwrap().remove(id);
        assert!(select(&deps, &linked)?.is_none());
        Ok(())
    }

    #[test]
    fn exact_observation_receipt_identity_includes_each_forwarded_edge() {
        let mut observation = json!({
            "kind": "structure_construction", "implementation_hash": "caller",
            "struct_impl_hash": "record", "check_boundary": "observation",
            "callee_impl_hash": "wrapper", "required_contract_hash": "outer-contract",
            "reads": [["account", "balance"]], "step": 4,
        });
        let receipt = |check: &Value| obligation(&mut state_row(check), &state_context(check), "same-input").unwrap();
        let direct = receipt(&observation);
        assert!(state_context(&observation).get("observation_call_chain").is_none());

        observation["observation_call_chain"] = json!(std::iter::once(json!({
            "callee_impl_hash": "wrapper", "required_contract_hash": "outer-contract", "binding": null,
        })).chain((1..8).map(|index| json!({
            "callee_impl_hash": format!("observer-{index}"),
            "required_contract_hash": format!("contract-{index}"),
            "binding": null,
        }))).collect::<Vec<_>>());
        let forwarded = receipt(&observation);
        for key in ["declared_boundary", "record_words", "record_enums"] {
            let mut changed = observation.clone();
            changed[key] = json!("selected");
            assert_ne!(receipt(&changed), forwarded);
        }
        assert_ne!(forwarded, direct);

        for (field, replacement) in [
            ("callee_impl_hash", json!("other-intermediate")),
            ("required_contract_hash", json!("other-contract")),
            ("binding", json!({
                "target_arch": "x86_64", "target_os": "linux", "binding_arch": "x86_64", "binding_os": "linux",
                "interface": {"name": "example.intermediate", "version_hash": "other-version",
                    "interface_hash": "intermediate", "required_contract_hash": "contract-3"},
            })),
        ] {
            let mut changed = observation.clone();
            changed["observation_call_chain"][3][field] = replacement;
            assert_ne!(receipt(&changed), forwarded);
        }
        observation["observation_call_chain"].as_array_mut().unwrap().reverse();
        assert_ne!(receipt(&observation), forwarded);
    }

    #[test]
    fn local_run_inlines_only_complete_certificates_below_ten_thousand_bytes() {
        let make_row = |certificate| run_row("obligation", "VERIFIED", "toolchain", "42", certificate).unwrap();
        let (plain_id, plain) = make_row(None);
        assert!(plain.get("certificate").is_none());
        let large: VerificationCertificate = serde_json::from_value(json!({
            "format": "example-proof/v1", "payload": "AAAA".repeat(3334),
        })).unwrap();
        assert!(!large.fits_local_run());
        assert!(make_row(Some(large)).1.get("certificate").is_none());

        for size in [0, 1, 9_999, 10_000, 10_001] {
            let raw = vec![0xab; size];
            let certificate = VerificationCertificate::for_local_run("example-proof/v1", &raw).unwrap();
            let (id, row) = make_row(certificate);
            assert_eq!(plain_id, id);
            if (1..10_000).contains(&size) {
                assert_eq!(row["certificate"]["format"], "example-proof/v1");
                let encoded = row["certificate"]["payload"].as_str().unwrap();
                assert_eq!(encoded.len(), size.div_ceil(3) * 4);
                assert_ne!(llmlang_spg::content_hash(&id, &row).unwrap(),
                           llmlang_spg::content_hash(&id, &plain).unwrap());
            } else {
                assert_eq!(row, plain);
            }
        }
    }

    #[test]
    fn imported_verdicts_and_unchecked_certificates_cannot_satisfy_the_commit_gate() {
        use super::super::{snapshot_id, write_atomic, PackageMetadata, SaveOptions};
        use super::super::tests::private_state_directory;

        let source = private_state_directory();
        let mut server = Server::open(source.path()).unwrap();
        let workspace = server.call("create_package", json!({
            "name": "unproved-history", "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let id = workspace["workspace_id"].as_str().unwrap();
        server.call("apply_change_set", json!({
            "workspace_id": id, "expected_revision": 0, "idempotency_key": "approve-nothing",
            "operations": [
                {"op": "set_version", "version": "1", "expected_version": null},
                {"op": "put_contract", "id": "c",
                 "rules": [{"kind": "ensures", "predicate": "exact(result, value)"}]},
                {"op": "put_function", "id": "wrong", "signature": "(value: F64) -> F64",
                 "canonical_body": "{ 0.0f64 }", "provided_contract": {"local": "c"}},
                {"op": "put_interface", "id": "api", "name": "wrong", "public_contract": {"local": "c"}},
                {"op": "bind", "interface": {"local": "api"}, "implementation": {"local": "wrong"},
                 "expected_implementation": null},
            ],
        })).unwrap();
        let preview = server.call("verify_workspace", json!({"workspace_id": id, "expected_revision": 1})).unwrap();
        assert_eq!(preview["report"]["report"]["status"], "REJECTED");

        for format in [None, Some("third-party/v1")] {
            let mut program = server.state.workspaces[id].program.clone();
            let runs = program.tables.get_mut("verification_runs").unwrap();
            let rejected = std::mem::take(runs);
            for row in rejected.values() {
                let obligation = row["obligation_hash"].as_str().unwrap();
                let toolchain = row["toolchain_digest"].as_str().unwrap();
                let (key, mut forged) = run_row(obligation, "VERIFIED", toolchain, "1", None).unwrap();
                if let Some(format) = format {
                    // A well-formed foreign payload above the writer cutoff.
                    forged["certificate"] = json!({"format": format, "payload": "AQID".repeat(3334)});
                }
                runs.insert(key, forged);
            }
            assert!(!runs.is_empty());
            let path = source.path().join(format.is_some().to_string());
            let snapshot = snapshot_id(&program).unwrap();
            llmlang_spg::save(&path, &program.package(), SaveOptions::default()).unwrap();
            write_atomic(&path.join("package.json"), &PackageMetadata {
                name: program.name.clone(), selection: program.selection.clone(), snapshot_id: snapshot.clone(),
            }).unwrap();

            let fresh_dir = private_state_directory();
            let mut fresh = Server::open(fresh_dir.path()).unwrap();
            let imported = fresh.call("import_package", json!({"path": path})).unwrap();
            assert_eq!(imported["verification_status"], "unchecked");
            assert_eq!(fresh.state.snapshots[&snapshot].tables["verification_runs"],
                       program.tables["verification_runs"]);
            let opened = fresh.call("open_workspace", json!({"snapshot_id": snapshot})).unwrap();
            let error = fresh.call("commit_workspace", json!({
                "workspace_id": opened["workspace_id"], "expected_revision": 0,
            })).unwrap_err();
            assert_eq!(error.code, "VerificationFailed");
            let report = &error.verification.unwrap()["report"]["report"];
            assert_eq!(report["status"], "REJECTED", "{report}");
            assert!(rows(report, "floating_checks").all(|row| row["reused"] != true));
            assert_eq!(std::fs::read_dir(fresh_dir.path().join("packages")).unwrap().count(), 0);
        }
    }

}
