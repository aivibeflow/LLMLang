//! Persist verification outcomes for revision-scoped obligations.

mod policy;
use super::verification_policy::Policy;
use super::{proof_metrics::{self, Metrics}, hash, proof_receipts::ProofReceipts, Program, Result, Server, ServerError};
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
            fields.keys().all(|field| field == "certificate" || RUN_COLUMNS.contains(&field.as_str())
                || proof_metrics::FIELDS.contains(&field.as_str()))
                && proof_metrics::valid(row)
                && RUN_COLUMNS
                    .iter()
                    .all(|field| fields.get(*field).is_some_and(Value::is_string))
                && VerificationCertificate::from_run(row).is_ok()
        });
        if !current {
            return Err(ServerError::new(
                "UnsupportedProfile",
                "verification runs use an unsupported record layout",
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

fn context_hash(input: &str, context: &Value) -> Result<String> {
    hash(&("llmlang-verification-context/v2", input, context))
}

pub(crate) fn obligation(row: &mut Value, context: &Value, input: &str) -> Result<String> {
    row["verification_context_hash"] = json!(context_hash(input, context)?);
    let id = hash(&("llmlang-verification-obligation/v1", &row))?;
    row["obligation_hash"] = json!(id);
    Ok(id)
}

pub(crate) fn projection_input(program: &Program, dependencies: &BTreeMap<String, &Program>) -> Result<String> {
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
        // Keep historical native inputs byte-for-byte. For a source or
        // mixed publication, identify the actual scopes in the tables.
        if program.tables["functions"].values().any(|row| {
            row["arch"] == "" && matches!(row["os"].as_str(), Some("c-lang" | "rust-lang"))
        }) {
            let scopes = program.tables["functions"].iter()
                .map(|(id, row)| (id, &row["arch"], &row["os"])).collect::<Vec<_>>();
            return hash(&(
                "llmlang-scoped-verification-input/v1",
                &program.name, &program.manifest, &program.selection,
                tables, calls, selected, scopes,
            ));
        }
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
        "source_requirement", "primitive_assumptions", "c_string_providers", "join_providers", "framing_providers",
        "vector_providers", "iterator_providers", "read_providers", "byte_update_provider",
        "owned_byte_provider", "shared_forward",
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

/// Detached from the edited graph: old obligations can refer to removed objects.
/// Keep one source revision across successive edits until new certificates exist.
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct PreviousCertificates {
    input: String,
    providers: Option<String>,
    contracts_by_rule: BTreeMap<String, BTreeSet<String>>,
    runs_by_context: BTreeMap<String, Vec<Value>>,
}

impl PreviousCertificates {
    fn providers(dependencies: &BTreeMap<String, &Program>) -> Result<String> {
        let selected = dependencies.values().map(|provider| {
            Ok((&provider.name, provider.publication_inputs()?))
        }).collect::<Result<BTreeMap<_, _>>>()?;
        hash(&selected)
    }

    // A native output check sees only its target closure. Never open another
    // provider or borrow evidence from a different workspace with the same name.
    pub fn for_output<'a>(
        server: &'a Server, program: &Program, dependencies: &BTreeMap<String, &Program>,
    ) -> Option<&'a Self> {
        let previous = server.state.workspaces.values()
            .find(|ws| std::ptr::eq(&ws.program, program))?.previous_certificates.as_ref()?;
        (previous.providers.as_ref()? == &Self::providers(dependencies).ok()?).then_some(previous)
    }

    pub fn capture(server: &Server, program: &Program) -> Result<Option<Self>> {
        let mut runs_by_context = BTreeMap::<String, Vec<Value>>::new();
        for run in program.tables["verification_runs"].values() {
            if run["status"] != "VERIFIED" || run.get("certificate").is_none() {
                continue;
            }
            let Some(row) = run["obligation_hash"].as_str()
                .and_then(|id| program.tables["verification_obligations"].get(id))
            else { continue };
            // Only sequence and state queries can use this history. Function
            // cases replay separately, including across a provider upgrade.
            if !matches!(row["kind"].as_str(), Some("body_conformance" | "structure_contract_check")) {
                continue;
            }
            if let Some(key) = row["verification_context_hash"].as_str() {
                runs_by_context.entry(key.to_owned()).or_default().push(run.clone());
            }
        }
        if runs_by_context.is_empty() {
            return Ok(None);
        }
        // A provider may already have changed when this edit repairs its pin.
        // Old history is optional. validate_edit resolves the new graph in full.
        let dependencies = match server.dependency_packages(program) {
            Ok(selected) => selected,
            Err(error) if error.code == "MissingDependency" => return Ok(None),
            Err(error) => return Err(error),
        };
        let input = projection_input(program, &dependencies)?;
        let mut contracts_by_rule = BTreeMap::<String, BTreeSet<String>>::new();
        for rule in std::iter::once(program).chain(dependencies.values().copied())
            .flat_map(|owner| owner.tables["contract_rules"].values())
        {
            if let (Some(id), Some(contract)) = (rule["rule_hash"].as_str(), rule["contract_hash"].as_str()) {
                contracts_by_rule.entry(id.to_owned()).or_default().insert(contract.to_owned());
            }
        }
        let providers = program.unified.then(|| Self::providers(&dependencies)).transpose()?;
        Ok(Some(Self { input, providers, contracts_by_rule, runs_by_context }))
    }

    fn candidates(&self, mut context: Value) -> impl Iterator<Item = &Value> {
        // Reconstruct only the old enclosing identities. Keep today's rule,
        // boundary and exact query digest, then require full checker replay.
        let contracts = context["certificate_query_digest"].as_str()
            .and_then(|_| context["rule_hash"].as_str())
            .and_then(|id| self.contracts_by_rule.get(id));
        contracts.into_iter().flatten().filter_map(move |contract| {
            context["contract_hash"] = json!(contract);
            self.runs_by_context.get(&context_hash(&self.input, &context).ok()?)
        }).flat_map(|runs| runs.iter().rev())
    }
}

/// Candidate rows are indexed separately from the solver receipts. The
/// historical projection scopes the premise environment conservatively.
pub(super) struct History<'a> {
    pub(super) policy: Option<Policy>,
    verdicts: policy::Verdicts<'a>,
    program: &'a Program,
    input: String,
    runs: BTreeMap<&'a str, Vec<&'a Value>>,
    provenance: ProofReceipts,
    pub(super) previous: Option<&'a PreviousCertificates>,
    linked: Vec<(BTreeSet<String>, Self)>,
    pub(super) embedded: bool,
}

impl<'a> History<'a> {
    pub fn selected(server: &Server, program: &'a Program, dependencies: &BTreeMap<String, &Program>) -> Result<Self> {
        Self::from_inputs(server, program, dependencies, false)
    }

    pub fn open(
        server: &'a Server, program: &'a Program, package: &llmlang_spg::Package, checks: &[Value],
        previous: Option<&'a PreviousCertificates>,
    ) -> Result<Self> {
        let dependencies = server.dependency_packages(program)?;
        let mut history = Self::from_inputs(server, program, &dependencies, false)?;
        if history.policy != Some(Policy::Paranoid) { history.previous = previous; }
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
            if !provider.unified || server.active_policies.selected(provider).is_none() && !provider.tables["verification_runs"].values()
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
                let selected = if server.active_policies.selected(provider).is_some() {
                    server.dependency_packages(provider)?
                } else {
                    let mut selected = dependencies.clone();
                    selected.remove(id);
                    selected
                };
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
        let policy = server.active_policies.selected(program);
        let verdicts = policy::Verdicts::new(program, policy);
        let mut runs = BTreeMap::<_, Vec<_>>::new();
        for row in program.tables["verification_runs"].values() {
            if policy == Some(Policy::Paranoid) { break; }
            if certificates_only && row.get("certificate").is_none() {
                continue;
            }
            if row["status"] == "VERIFIED" {
                if let Some(id) = row["obligation_hash"].as_str() {
                    runs.entry(id).or_default().push(row);
                }
            }
        }
        Ok(Self { program, policy, verdicts, input, runs, provenance: provenance(server), previous: None, linked: Vec::new(), embedded: false })
    }

    // Match the typed job before looking up any run. A new current context
    // need not have a stored row yet. Linked owners cannot be updated here.
    pub fn forced_sequence(&self, check: &Value, digest: &str, request: &Fresh) -> Option<String> {
        if self.embedded || self.sequence_owner(check).is_some()
            || !self.program.tables["functions"].contains_key(check["implementation_hash"].as_str()?)
        {
            return None;
        }
        let (id, _) = self.trace_identity(check, Some(digest))?;
        request.hashes.contains(&id).then_some(id)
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
        let context = sequence_context(check, digest);
        owner.candidates(sequence_row(check), context.clone())
            .chain(owner.previous.map(|old| old.candidates(context)).into_iter().flatten())
    }

    fn sequence_owner(&self, check: &Value) -> Option<&Self> {
        check["implementation_hash"].as_str().and_then(|id| {
            self.linked.iter().find(|(ids, _)| ids.contains(id)).map(|(_, owner)| owner)
        })
    }

    // Bind the equation’s symbols to the selected signature and declaration
    // before replaying the independent U64 division certificate.
    pub fn decimal_owner(&self, job: &Value) -> bool {
        if self.embedded || !matches!(job["kind"].as_str(),
            Some("body_conformance" | "public_refinement" | "call_refinement")) {
            return false;
        }
        let Some(id) = job["implementation_hash"].as_str() else { return false; };
        let Some(pin) = job["struct_impl_hash"].as_str() else { return false; };
        let tables = &self.program.tables;
        let Some(function) = tables["functions"].get(id) else { return false; };
        let package = self.program.package();
        let Ok(signature) = package.function_signature(function) else { return false; };
        let typed = &signature.typed;
        let Some([input]) = typed["parameters"].as_array().map(Vec::as_slice) else { return false; };
        let Some(name) = input["name"].as_str() else { return false; };
        let equation = &job["record_result"];
        if input["type"] != "U64" || typed["result"]["struct_impl_hash"] != pin
            || typed.get("type_parameters").is_some() || typed.get("callable_kind").is_some()
            || !typed["safety"].is_null() || equation["inputs"][name] != "record_input_0"
        {
            return false;
        }
        let Ok(declaration) = crate::native_record::declaration(&package, pin) else { return false; };
        if declaration.copy_policy != llmlang_spg::structure::CopyPolicy::Copyable
            || declaration.contract_hash.is_some() || declaration.variants.is_some()
            || declaration.resource.is_some() || declaration.cleanup.is_some()
            || !declaration.parents.is_empty() || declaration.fields.len() != 20
            || !declaration.fields.iter().enumerate().all(|(i, field)| {
                matches!(&field.kind, llmlang_spg::structure::MemberType::Scalar(kind) if kind == "U8")
                    && equation["result"][&field.name] == format!("record_actual_{i}")
                    && equation["expected"][&field.name] == format!("record_expected_{i}")
            })
        {
            return false;
        }
        if self.program.unified {
            return crate::structural_result::record_layout(&package, pin, "record equation", false).is_ok();
        }
        // Historical declarations carry a logical type identity only.
        // Recompute that identity without inferring any physical layout.
        let mut staged = llmlang_spg::Package::empty(self.program.manifest.clone());
        staged.stage_structure(&declaration).is_ok_and(|actual| actual == pin)
            && staged.tables["structures"].get(pin) == tables["structures"].get(pin)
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
        self.candidates(row.clone(), exact.clone()).chain(self.candidates(row, legacy))
            .chain(self.previous.map(|old| old.candidates(exact)).into_iter().flatten())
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
        if self.policy.is_some() || run.get("certificate").is_some() || self.marker(run).as_ref().and_then(|row| row["proof_key"].as_str()) != Some(key) {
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
    ProofReceipts::new(server.cache_root.join("run-provenance"), "llmlang-local-run/v1".into())
}

fn report_hit(result: &mut Value, run: &Value, source: &str, certificate: bool) {
    result["verification_run_reuse"] = json!({
        "run_id": run["run_id"], "obligation_hash": run["obligation_hash"], "source": source,
        "certificate_rechecked": certificate, "solver_check_avoided": true,
    });
}

struct Attempt<'a> {
    metrics: Metrics,
    direct_scalar_body: bool,
    status: &'a str,
    certificate: Option<&'a Value>,
    local_proof_key: Option<&'a str>,
    local_certificate: bool,
    reused_run_id: Option<&'a str>,
    trusted: bool,
}

struct Projection<'a> {
    obligations: Rows,
    outcomes: BTreeMap<String, Attempt<'a>>,
}

// A verified modular body may still rely on a failed callee. Propagate
// missing body or refinement evidence through the exact scalar call graph
// before deciding which positive results can stand in a rejected batch.
fn restrict_fresh_callers<'a>(
    report: &'a Value,
    bodies: &mut BTreeMap<&'a str, Check<'a>>,
    refinements: &BTreeMap<(&'a str, &'a str), Check<'a>>,
) -> Result<()> {
    let mut callers = BTreeMap::<&str, Vec<&str>>::new();
    let mut pending = Vec::new();
    let calls = report["calls"].as_array()
        .ok_or_else(|| super::validation("missing fresh scalar calls"))?;
    for call in calls {
        let (Some(caller), Some(callee), Some(required)) = (
            call["caller_impl_hash"].as_str(),
            call["callee_impl_hash"].as_str(),
            call["required_contract_hash"].as_str(),
        ) else {
            return Err(super::validation("invalid fresh scalar call"));
        };
        callers.entry(callee).or_default().push(caller);
        if !bodies.get(callee).is_some_and(|c| c.status == "VERIFIED")
            || !refinements.get(&(callee, required)).is_some_and(|c| c.status == "VERIFIED")
        {
            pending.push(caller);
        }
    }
    while let Some(caller) = pending.pop() {
        if let Some(check) = bodies.get_mut(caller).filter(|c| c.status == "VERIFIED") {
            check.status = "UNKNOWN";
            pending.extend(callers.get(caller).into_iter().flatten().copied());
        }
    }
    Ok(())
}

// Publication and journal lookup must bind the same typed premises.
fn evidence_context(program: &Program, evidence: &Value, context: &mut Value) {
    if let Some(requirement) = evidence.get("source_requirement") {
        context["source_requirement"] = requirement.clone();
    }
    if let Some(specializations) = evidence["specializations"].as_array() {
        context["integer_types"] = json!(specializations.iter()
            .map(|case| &case["integer_type"]).collect::<Vec<_>>());
    }
    if evidence.get("execution").is_some() && evidence.get("model").is_some() {
        for key in ["model", "language_version", "target", "primitive_assumptions"] {
            context[key] = evidence[key].clone();
        }
    }
    if program.unified && context["check_kind"] == "primitive_conformance" {
        context["primitive_contract_hash"] = evidence["primitive_contract_hash"].clone();
        context["target"] = evidence["target"].clone();
    }
    if let Some(proof) = evidence.get("provider_cleanup_proof_hash") {
        context["provider_cleanup_proof_hash"] = proof.clone();
    }
}

fn case_identity(case: &Value) -> Result<(Value, Value)> {
    let implementation = &case["implementation_hash"];
    let mut row = json!({"kind":"function_case","caller_impl_hash":implementation});
    match case["role"].as_str() {
        Some("provided") => {}
        Some("public") => row["public_contract_hash"] = case["contract_hash"].clone(),
        Some("required") => {
            row["caller_impl_hash"] = case["context"]["caller_impl_hash"].clone();
            row["callee_impl_hash"] = implementation.clone();
            row["caller_required_contract_hash"] = case["contract_hash"].clone();
        }
        _ => return Err(super::validation("invalid function_case role")),
    }
    Ok((row, json!({"role":case["role"],"contract_hash":case["contract_hash"],
                "rule_hash":case["rule_hash"],"use":case["context"],"query_hash":case["query_hash"],
                "checker":case["checker"],"solver":case["solver"]})))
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
        if report["fresh_scalar_batch"] == true && refinements.contains_key(&(implementation, required)) {
            return Err(super::validation("ambiguous fresh scalar check"));
        }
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
    if report["fresh_scalar_batch"] == true && report["scalar_status"] == "REJECTED" {
        restrict_fresh_callers(report, &mut bodies, &refinements)?;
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
        evidence_context(program, check.evidence, &mut context);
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
            && (row["kind"] == "structure_contract_check" || row["kind"] == "function_case"
                || context.get("certificate_query_digest").is_some()) {
            check.evidence.get("checked_certificate")
        } else {
            None
        };
        let reuse = &check.evidence["verification_run_reuse"];
        let trusted = check.status == "VERIFIED" && (reuse["trusted"] == true
            || check.evidence.get("trusted_runs").is_some());
        let reused_run_id = if trusted {
            // A trusted rule does not establish additional derived claims.
            let Some(run) = std::iter::once(reuse).chain(rows(check.evidence, "trusted_runs"))
                .find(|r| r["obligation_hash"] == id) else { return Ok(()) };
            run["run_id"].as_str()
        } else { reuse["run_id"].as_str() };
        obligations.insert(id.clone(), row);
        outcomes.insert(id.clone(), Attempt {
            trusted,
            metrics: Metrics::from_check(check.evidence),
            direct_scalar_body: report["fresh_scalar_batch"] == true
                && obligations[&id]["kind"] == "body_conformance"
                && check.evidence["body_procedure"].is_string()
                && check.evidence["reused_procedures"].as_array().is_none_or(Vec::is_empty)
                && rows(report, "checks").any(|row| std::ptr::eq(row, check.evidence)),
            status: check.status,
            certificate,
            local_proof_key: (check.status == "VERIFIED" && (context.get("certificate_query_digest").is_some()
                || context["phase"] == "runtime_protocol" && context["protocol_query"].is_string()))
                .then(|| check.evidence["local_run_proof_key"].as_str()).flatten(),
            local_certificate: certificate.is_some()
                && check.evidence["verification_run_reuse"]["source"] != "package",
            reused_run_id,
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
            && (check.get("checked_certificate").is_some() || check["verification_run_reuse"]["trusted"] == true)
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
    for case in rows(report, "function_cases") {
        let (row, context) = case_identity(case)?;
        if row["caller_impl_hash"]
            .as_str()
            .is_some_and(|id| program.tables["functions"].contains_key(id))
        {
            add(
                row,
                context,
                Check {
                    status: case["status"].as_str().unwrap_or("UNKNOWN"),
                    evidence: case,
                },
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
            metrics: Metrics::default(),
            direct_scalar_body: false,
            status, certificate: None, local_proof_key: None, local_certificate: false, reused_run_id: None, trusted: false,
        });
    }
    Ok(Projection {
        obligations,
        outcomes,
    })
}

pub(super) struct Fresh {
    pub scalar_contracts: bool,
    hashes: BTreeSet<String>,
    pub skip_update: bool,
}

impl Fresh {
    pub fn take(args: &mut Value) -> Result<Option<Self>> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Selection {
            obligation_hashes: Vec<String>,
        }
        let Some(value) = args.as_object_mut().and_then(|map| map.remove("force_verify")) else {
            return Ok(None);
        };
        let skip_update = args.as_object_mut().and_then(|map| map.remove("skip_update"))
            .map(serde_json::from_value::<bool>).transpose()?.unwrap_or(false);
        if value == json!({"scalar_contracts": true}) {
            if !skip_update || args["run_process_cases"] == true {
                return Err(super::invalid("fresh scalar contracts require skip_update and no process execution"));
            }
            return Ok(Some(Self { scalar_contracts: true, hashes: BTreeSet::new(), skip_update }));
        }
        let selection: Selection = serde_json::from_value(value)?;
        let mut hashes = BTreeSet::new();
        for id in selection.obligation_hashes {
            if id.len() != 64 || !id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
                || !hashes.insert(id)
            {
                return Err(super::invalid("expected distinct lowercase obligation hashes"));
            }
        }
        if hashes.is_empty() {
            return Err(super::invalid("force_verify requires at least one obligation"));
        }
        Ok(Some(Self { scalar_contracts: false, hashes, skip_update }))
    }

    pub fn selects_scalars(&self, program: &Program) -> bool {
        self.scalar_contracts || self.hashes.iter().all(|id|
            program.tables["verification_obligations"].get(id)
                .is_some_and(|row| row["kind"] == "function_case"))
    }

    pub(super) fn pending_process(report: &Value) -> bool {
        report["status"] == "PROCESS_CASES_PENDING"
            && report["process_status"] == "NOT_RUN"
            && matches!(report["formal_status"].as_str(), Some("VERIFIED" | "PARTIALLY_VERIFIED"))
    }

    pub fn check_scope(&self, actual: impl Iterator<Item = String>) -> Result<()> {
        let mut seen = BTreeSet::new();
        for id in actual {
            if !seen.insert(id) {
                return Err(super::invalid("ambiguous fresh obligation"));
            }
        }
        if seen != self.hashes {
            return Err(ServerError::new("VerificationFailed",
                "unresolved or unsupported fresh obligation for this workspace revision"));
        }
        Ok(())
    }

    fn checked<'a>(&self, server: &Server, program: &Program, response: &'a Value) -> Result<Projection<'a>> {
        let report = &response["report"]["report"];
        // Require final composed proofs, including selected provider checks.
        // A local UNSAT before attach is insufficient.
        let mut seen = BTreeSet::new();
        let complete = rows(report, "sequence_checks").all(|check| {
            let Some(id) = check["fresh_obligation_hash"].as_str() else { return true };
            check["solver_check"] == true && check.get("verification_run_reuse").is_none()
                && check["solver"]["fingerprint"].is_object() && check["status"] == "VERIFIED"
                && seen.insert(id.to_owned())
        });
        let mut projection = project(program, server.dependency_packages(program)?, report)?;
        // Establish the reason for a rejected batch before restricting writes.
        // The confirmed failure can belong to an unselected scalar body.
        let batch_rejection = projection.outcomes.values().any(|a|
            a.direct_scalar_body && a.reused_run_id.is_none() && a.status == "REJECTED");
        projection.obligations.retain(|id, _| self.hashes.contains(id));
        projection.outcomes.retain(|id, _| self.hashes.contains(id));
        // Exact case refresh can append only evidence for the regenerated
        // case IDs. It cannot close any pending process requirement.
        let cases = self.selects_scalars(program) && report["scalar_status"] == "VERIFIED"
            && projection.obligations.values().all(|row| row["kind"] == "function_case")
            && rows(report, "function_cases").all(|row| row["status"] == "VERIFIED"
                && row["certificate_replayed"] == false && row["query_hash"].is_string());
        let scalar = report["fresh_scalar_batch"] == true && seen.is_empty()
            && report["boogie_summary"].is_object()
            && matches!(report["scalar_status"].as_str(), Some("VERIFIED" | "REJECTED"))
            && (cases || projection.outcomes.values().all(|a| a.direct_scalar_body));
        // Only the ordinary scalar classifier can establish a completed
        // negative on these routes. A sequence countermodel remains UNKNOWN.
        let rejected = scalar && response["report"]["ok"] == false
            && report["status"] == "REJECTED" && report["scalar_status"] == "REJECTED"
            && batch_rejection;
        if self.hashes.is_empty() || response["dependency_upgrade"]["ok"] == false
            || !(Server::successful_commit_report(&response["report"]) || rejected
                || (cases && scalar && Self::pending_process(report)))
            || !complete || (!scalar && seen != self.hashes)
            || projection.obligations.len() != self.hashes.len()
            || projection.outcomes.len() != self.hashes.len()
            || projection.outcomes.values().any(|a| a.reused_run_id.is_some()
                || !(a.status == "VERIFIED" || rejected && a.status == "REJECTED"))
        {
            return Err(ServerError::new("VerificationFailed",
                "fresh verification requires exact current supported obligations and completed checks"));
        }
        Ok(projection)
    }

    // Read-only audit. A pending process gate remains pending and cannot
    // authorize either a publication or an update to verification history.
    fn scalar_audit(&self, server: &Server, program: &Program, response: &Value) -> Result<BTreeSet<String>> {
        let report = &response["report"]["report"];
        let pending = Self::pending_process(report);
        if !self.skip_update || response["dependency_upgrade"]["ok"] == false
            || !(Server::successful_commit_report(&response["report"]) || pending)
            || report["fresh_scalar_batch"] != true || report["scalar_status"] != "VERIFIED"
            || !report["boogie_summary"].is_object()
            || rows(report, "function_cases").any(|row| row["status"] != "VERIFIED"
                || row["certificate_replayed"] != false
                || !row["query_hash"].is_string() || !row["checker"].is_string())
        {
            return Err(ServerError::new("VerificationFailed", "incomplete fresh scalar contract batch"));
        }
        let projection = project(program, server.dependency_packages(program)?, report)?;
        let mut ids = BTreeSet::new();
        for (id, attempt) in &projection.outcomes {
            if attempt.direct_scalar_body || projection.obligations.get(id).is_some_and(|row| row["kind"] == "function_case") {
                if attempt.status != "VERIFIED" || attempt.reused_run_id.is_some() {
                    return Err(ServerError::new("VerificationFailed", "unproved fresh scalar obligation"));
                }
                ids.insert(id.clone());
            }
        }
        if ids.is_empty() {
            return Err(super::invalid("no local scalar obligations to reprove"));
        }
        Ok(ids)
    }

    pub fn finish(&self, server: &Server, program: &mut Program, mut response: Value) -> Result<Value> {
        if self.scalar_contracts {
            clear_proof_keys(&mut response);
            response["fresh_obligations"] = json!(self.scalar_audit(server, program, &response)
                .map_err(|error| error.with_verification(response.clone()))?);
            return Ok(response);
        }
        response["fresh_obligations"] = json!(self.hashes);
        let projection = match self.checked(server, program, &response) {
            Ok(projection) => projection,
            Err(error) => {
                clear_proof_keys(&mut response);
                return Err(error.with_verification(response));
            }
        };
        let report = &response["report"]["report"];
        if !self.skip_update {
            let ids = record_projection(server, program, report, projection)?;
            response["run_ids"] = json!(ids);
        }
        clear_proof_keys(&mut response);
        Ok(response)
    }
}

/// Reconstruct exactly the permitted evidence append, including during
/// journal recovery. Never transfer workspace-only preview history.
pub(super) fn append_fresh(
    server: &Server, live: &mut Program, draft: &mut Program, recorded: &Program, result: &Value,
) -> Result<()> {
    let ids: Vec<String> = serde_json::from_value(result["run_ids"].clone())?;
    let hashes: BTreeSet<String> = serde_json::from_value(result["fresh_obligations"].clone())?;
    if ids.len() != hashes.len() || json!(hashes) != result["fresh_obligations"] {
        return Err(super::validation("invalid fresh journal scope"));
    }
    let request = Fresh { scalar_contracts: false, hashes, skip_update: false };
    let projection = request.checked(server, draft, result)?;
    for (id, (key, attempt)) in ids.iter().zip(projection.outcomes) {
        let run = recorded.tables["verification_runs"].get(id)
            .ok_or_else(|| super::validation("missing fresh run"))?;
        let certificate = attempt.certificate.cloned().map(serde_json::from_value).transpose()?;
        let (expected, row) = measured_run_row(&key, attempt.status,
            run["toolchain_digest"].as_str().unwrap_or_default(),
            run["checked_at"].as_str().unwrap_or_default(), certificate, attempt.metrics)?;
        if expected != *id || &row != run {
            return Err(super::validation("fresh run differs from checked result"));
        }
        for destination in [&mut *live, &mut *draft] {
            if destination.tables.get_mut("verification_runs").unwrap().insert(id.clone(), row.clone()).is_some() {
                return Err(super::validation("fresh run would replace existing evidence"));
            }
            let obligation = &projection.obligations[&key];
            let prior = destination.tables.get_mut("verification_obligations").unwrap()
                .entry(key.clone()).or_insert_with(|| obligation.clone());
            if prior != obligation {
                return Err(super::validation("fresh obligation changed prior evidence"));
            }
        }
    }
    Ok(())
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

fn portable_subjects(program: &Program, caller: &str, admission: &str) -> [(Value, Value); 2] {
    let provided = &program.tables["functions"][caller]["provided_contract_hash"];
    let binding = program.tables["bindings"].values().next()
        .expect("validated single portable caller binding");
    [
        (json!({"kind":"body_conformance","caller_impl_hash":caller}),
            json!({"contract_hash":provided,"portable_provider_admission":admission})),
        (json!({"kind":"public_refinement","caller_impl_hash":caller,"public_contract_hash":provided}),
            json!({"binding":binding,"portable_provider_admission":admission})),
    ]
}

pub(super) fn record_portable(
    server: &Server, program: &mut Program, attempt: super::provider_admission::PortableAttempt,
) -> Result<Value> {
    let (caller, input, admission, mut report) = attempt.close(program)?;
    let provided = &program.tables["functions"][&caller]["provided_contract_hash"];
    let [(mut body, body_context), (mut refinement, refinement_context)] =
        portable_subjects(program, &caller, &admission);
    let body_id = obligation(&mut body, &body_context, &input)?;
    let refinement_id = obligation(&mut refinement, &refinement_context, &input)?;
    let trusted = report["checks"][0]["trusted_runs"].clone();
    // Existing authoring call rows pin a concrete callee. This proof supplies
    // an interface premise, so it does not certify those rows.
    let outcomes = [&body_id, &refinement_id].into_iter().map(|id| {
        (id.clone(), Attempt {
            metrics: Metrics::default(),
            direct_scalar_body: false,
            status: "VERIFIED", certificate: None, local_proof_key: None,
            local_certificate: false, trusted: trusted.is_array(),
            reused_run_id: trusted.as_array().into_iter().flatten()
                .find(|r| r["obligation_hash"] == *id).and_then(|r| r["run_id"].as_str()),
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

#[cfg(any(test, any()))]
mod dispatch_body;

/// The summary is stable across retries. The checked rows retain their
/// individual attempt identities. Neither is a publication receipt.
#[cfg(any(test, any()))]
pub(crate) struct DispatchAttempt {
    pub(crate) view: Value,
    program: Program,
}

#[cfg(any(test, any()))]
impl DispatchAttempt {
    pub(crate) fn program(&self) -> &Program { &self.program }
}

/// Issue and re-read ordinary proof rows on the private candidate. No provenance receipt,
/// caller publication or durable verification grant is created.
#[cfg(any(test, any()))]
pub(crate) fn stage_lemmas(
    server: &Server, mut staged: Program, selected: &llmlang_spg::hosted_vector::SelectedDispatch,
    batch: crate::sequence_proof::dispatch::Batch, base: &Program, vectors: &Program, builtin: &Program, pending: &Value,
) -> Result<DispatchAttempt> {
    let invalid = || super::validation("inconsistent staged lemma history");
    let mut obligations = Rows::new();
    let mut outcomes = BTreeMap::new();
    for (row, certificate) in batch.rows() {
        let key = row["obligation_hash"].as_str().ok_or_else(invalid)?;
        if staged.tables["verification_obligations"].contains_key(key)
            || obligations.insert(key.into(), row.clone()).is_some() {
            return Err(invalid());
        }
        outcomes.insert(key.to_owned(), Attempt {
            metrics: Metrics::default(),
            direct_scalar_body: false, status: "VERIFIED",
            certificate: Some(certificate), local_proof_key: None, local_certificate: false,
            reused_run_id: None, trusted: false,
        });
    }
    // record_projection writes in key order. Restore the typed occurrence order.
    let order = outcomes.keys().cloned().collect::<Vec<_>>();
    let report = batch.report();
    let tools = toolchain_digest(server, &report)?;
    let ids = record_projection(server, &mut staged, &report, Projection { obligations, outcomes })?;
    if ids.len() != order.len() { return Err(invalid()); }
    let by_key = order.into_iter().zip(ids).collect::<BTreeMap<_,_>>();
    let citations = batch.rows().map(|(row,_)| {
        by_key.get(row["obligation_hash"].as_str().ok_or_else(invalid)?).cloned().ok_or_else(invalid)
    }).collect::<Result<Vec<_>>>()?;
    check_layout(&staged)?;
    check_identities(&staged)?;
    batch.replay(&staged, selected, &citations, &tools)?;
    #[cfg(test)]
    {
        assert!(batch.replay(&staged, selected, &citations[1..], &tools).is_err());
        let mut reordered = citations.clone();
        reordered.swap(0, 1);
        assert!(batch.replay(&staged, selected, &reordered, &tools).is_err());
        reordered[0] = reordered[1].clone();
        assert!(batch.replay(&staged, selected, &reordered, &tools).is_err());
        let mut altered = staged.clone();
        let runs = altered.tables.get_mut("verification_runs").unwrap();
        let other = runs[&citations[1]]["certificate"].clone();
        runs.get_mut(&citations[0]).unwrap()["certificate"] = other;
        // The ordinary run key deliberately omits the certificate.
        check_identities(&altered)?;
        assert!(batch.replay(&altered, selected, &citations, &tools).is_err());
    }
    llmlang_spg::Graph::from_selected_dispatch(&staged.package(), &staged.name, selected)
        .map_err(super::validation)?;
    let inputs = dispatch_body::Inputs { server, selected, base, vectors, builtin, pending,
        batch: &batch, citations: &citations, tools: &tools };
    let view = inputs.issue(&mut staged, &report)?;
    Ok(DispatchAttempt { program: staged, view })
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
    let toolchain_digest = toolchain_digest(server, report)?;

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
                // A v2 run ID excludes the certificate. Replay also requires
                // the exact bytes, while explicit trust cites the verdict.
                && (attempt.trusted || row.get("certificate") == attempt.certificate))
        }) {
            ids.push(id.to_owned());
            continue;
        }
        if attempt.trusted {
            return Err(super::validation("trusted verification run no longer matches the obligation"));
        }
        let certificate = attempt.certificate
            .map(|certificate| serde_json::from_value::<VerificationCertificate>(certificate.clone()))
            .transpose()?;
        let (run_id, row) = measured_run_row(
            &obligation_hash, attempt.status, &toolchain_digest, &checked_at, certificate, attempt.metrics,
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

pub(crate) fn run_row(
    obligation_hash: &str,
    status: &str,
    toolchain_digest: &str,
    checked_at: &str,
    certificate: Option<VerificationCertificate>,
) -> Result<(String, Value)> {
    measured_run_row(obligation_hash, status, toolchain_digest, checked_at, certificate, Metrics::default())
}

fn measured_run_row(
    obligation_hash: &str,
    status: &str,
    toolchain_digest: &str,
    checked_at: &str,
    certificate: Option<VerificationCertificate>,
    metrics: Metrics,
) -> Result<(String, Value)> {
    let run_id = run_identity(obligation_hash, status, toolchain_digest, checked_at)?;
    let mut row = json!({
        "run_id": run_id, "obligation_hash": obligation_hash, "status": status,
        "toolchain_digest": toolchain_digest, "checked_at": checked_at,
    });
    metrics.write(&mut row);
    if let Some(proof) = &certificate {
        proof_metrics::certificate(&mut row, proof.payload().len(), None);
    }
    if let Some(certificate) = certificate.filter(|proof| metrics.retains(proof)) {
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

/// A selected proof uses the same tool identities as a recorded run,
/// including the solver fingerprint when one is available.
pub(super) fn toolchain_digest(server: &Server, report: &Value) -> Result<String> {
    hash(&("llmlang-verification-toolchain/v1", toolchain(server, report)?))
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
    fn scalar_contracts_require_a_read_only_formal_scope() -> Result<()> {
        for mut bad in [
            json!({"force_verify":{"scalar_contracts":true}}),
            json!({"force_verify":{"scalar_contracts":false},"skip_update":true}),
            json!({"force_verify":{"scalar_contracts":true},"skip_update":false}),
            json!({"force_verify":{"scalar_contracts":true},"skip_update":true,"run_process_cases":true}),
            json!({"force_verify":{"scalar_contracts":true,"obligation_hashes":["a".repeat(64)]},"skip_update":true}),
        ] {
            assert!(Fresh::take(&mut bad).is_err());
        }
        let mut args = json!({"force_verify":{"scalar_contracts":true},"skip_update":true});
        let request = Fresh::take(&mut args)?.unwrap();
        assert!(request.scalar_contracts && request.skip_update && args == json!({}));
        assert!(!Fresh::pending_process(&json!({"status":"PROCESS_CASES_PENDING",
            "process_status":"NOT_RUN","formal_status":"REJECTED"})));
        Ok(())
    }

    #[test]
    fn decimal_equations_need_current_layout_owner_and_role() -> Result<()> {
        let state = crate::tests::private_state_directory();
        let mut server = Server::open(state.path())?;
        let roots = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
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
            let mut misbound = job.clone();
            misbound["record_result"]["inputs"] = json!({"another_input":"record_input_0"});
            assert!(!history.decimal_owner(&misbound));
            let mut reordered = job.clone();
            for side in ["result", "expected"] {
                let map = reordered["record_result"][side].as_object_mut().unwrap();
                let keys: Vec<_> = map.keys().take(2).cloned().collect();
                let saved = map[&keys[0]].clone();
                map.insert(keys[0].clone(), map[&keys[1]].clone());
                map.insert(keys[1].clone(), saved);
            }
            assert!(!history.decimal_owner(&reordered));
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
            let certificate: VerificationCertificate = serde_json::from_value(run["certificate"].clone())?;
            row["certificate_size_bytes"] = json!(certificate.payload().len().to_string());
            row["certificate_evidence"] = json!({
                "query_digest":query,"wire_digest":"ac60a171102d1fa8bbaa58ce1b72af0772d47b8de055fd9bb76ddd7e7cc6fd11",
                "source":"replayed","tools":{"format":"llmlang-u64-decimal/v1","checker":"native-u64-decimal/v1"}
            });
            history.describe_certificate(&mut row, run);
            let accepts = |value: &Value| crate::state_solver::verified_record_result(
                job, value, &plan.request["package"]["manifest"], Some(&history),
            );
            assert!(accepts(&row));
            for field in ["certificate_size_bytes", "solver_cpu_ns", "certificate_cpu_ns"] {
                let mut wrong = row.clone();
                wrong[field] = json!("0");
                assert!(!accepts(&wrong), "{field}");
            }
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
        let roots = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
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
        let mut matched_runs = BTreeSet::new();
        for check in &plan.sequence_checks {
            if check["kind"] != "body_conformance" { continue; }
            let Some(wire) = check["conditions"].as_str() else { continue };
            let key = crate::boolean_certificates::key(&plan.request["package"]["manifest"], wire).unwrap();
            if check.get("c_string_providers").is_some() {
                assert_eq!(key, CSTRING);
                let (current, context) = history.trace_identity(check, Some(&key)).unwrap();
                assert_eq!(program.tables["verification_obligations"][&current]["verification_context_hash"], context);
                let mut candidates = history.sequence(check, &key);
                let run = candidates.next().expect("current CString certificate");
                assert_eq!(run["obligation_hash"], current);
                let cert: VerificationCertificate = serde_json::from_value(run["certificate"].clone())?;
                assert!(cert.payload().starts_with(key.as_bytes()));
                let id = run_identity(&current, "VERIFIED", run["toolchain_digest"].as_str().unwrap(),
                    run["checked_at"].as_str().unwrap())?;
                assert_eq!(run["run_id"], id);
                assert_eq!(program.tables["verification_runs"].get(&id), Some(run));
                assert!(candidates.next().is_none());

                // The same proof bytes under a different provider selection
                // must not supply a second run for the selected projection.
                let mut row = sequence_row(check);
                let obligation = obligation(&mut row, &sequence_context(check, &key), &incomplete.input)?;
                assert_ne!(obligation, current);
                assert_ne!(row["verification_context_hash"], context);
                let (other_id, other_run) = run_row(
                    &obligation, "VERIFIED", run["toolchain_digest"].as_str().unwrap(),
                    run["checked_at"].as_str().unwrap(), Some(cert),
                )?;
                assert_eq!(other_run["certificate"], run["certificate"]);
                let mut mixed = program.clone();
                mixed.tables.get_mut("verification_obligations").unwrap().insert(obligation.clone(), row);
                mixed.tables.get_mut("verification_runs").unwrap().insert(other_id, other_run.clone());
                let mixed = History::selected_certificates(&server, &mixed, &dependencies)?;
                assert_eq!(mixed.runs[obligation.as_str()], [&other_run]);
                assert!(mixed.sequence(check, &key).eq([run]));
            }
            let Some(run) = history.sequence(check, &key).next() else { continue };
            matches.insert(key.clone());
            matched_runs.insert(run["run_id"].as_str().unwrap());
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
        // Every stored sequence certificate needs a matching live job, even
        // when two target scopes have the same condition digest.
        let expected = history.runs.values().flatten().filter(|run| {
            matches!(run["certificate"]["format"].as_str(),
                Some("llmlang-sequence-fragments/v1" | "llmlang-sequence-valuation/v1" |
                    "llmlang-bool-enumeration/v1"))
        }).map(|run| run["run_id"].as_str().unwrap()).collect::<BTreeSet<_>>();
        assert_eq!(matched_runs, expected);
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
        for name in ["builtin", "syscalls"] {
            server.call("import_package", json!({"path": packages.join(name)}))?;
        }
        let (provider, _) = Server::load_snapshot(&packages.join("stdlib"))?;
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
            ("shared_forward", json!({"implementation_hash":"other","contexts":["changed"]})),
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
    fn previous_revision_lookup_keeps_the_rule_query_and_boundary() {
        let original = json!({"contract_hash": "old", "rule_hash": "same",
            "check_boundary": "operation_exit", "certificate_query_digest": "exact"});
        let input = "before".to_owned();
        let key = context_hash(&input, &state_context(&original)).unwrap();
        let sequence = context_hash(&input, &sequence_context(&original, "exact")).unwrap();
        let previous = PreviousCertificates {
            input, providers: None,
            contracts_by_rule: BTreeMap::from([("same".into(), BTreeSet::from(["old".into()]))]),
            runs_by_context: BTreeMap::from([
                (key, vec![json!({"run_id": "state"})]),
                (sequence, vec![json!({"run_id": "sequence"})]),
            ]),
        };
        let mut edited = original.clone();
        edited["contract_hash"] = json!("new");
        let lookup = |context| previous.candidates(context).next().map(|run| run["run_id"].clone());
        assert_eq!(lookup(state_context(&edited)), Some(json!("state")));
        assert_eq!(lookup(sequence_context(&edited, "exact")), Some(json!("sequence")));
        assert_eq!(lookup(sequence_context(&edited, "changed premise")), None);
        for field in ["rule_hash", "certificate_query_digest", "check_boundary"] {
            let mut changed = edited.clone();
            changed[field] = json!("changed");
            assert_eq!(lookup(state_context(&changed)), None);
        }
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
    fn measured_run_row_uses_actual_size_and_both_cpu_readings() {
        let raw = vec![7; 100_000];
        let make = |generation: u64| {
            let check = json!({"solver_cpu_ns":"40000000000", "certificate_cpu_ns":generation.to_string(),
                               "certificate_size_bytes":"9999"});
            let proof = VerificationCertificate::for_measured_run("example/v1", &raw, Some(u64::MAX), None).unwrap();
            measured_run_row("key", "VERIFIED", "tools", "1", proof, Metrics::from_check(&check)).unwrap()
        };
        let (id, cheap) = make(20_000_000_000);
        let (other, costly) = make(20_000_000_001);
        assert_eq!(id, other);
        assert!(cheap.get("certificate").is_none());
        assert_eq!(cheap["certificate_size_bytes"], "100000");
        assert_eq!(costly["certificate_size_bytes"], "100000");
        assert_eq!(costly["solver_cpu_ns"], "40000000000");
        assert_eq!(costly["certificate_cpu_ns"], "20000000001");
        let proof: VerificationCertificate = serde_json::from_value(costly["certificate"].clone()).unwrap();
        assert_eq!(proof.payload(), raw);
    }

    #[test]
    fn unmeasured_run_inlines_only_complete_certificates_below_ten_thousand_bytes() {
        let make_row = |certificate| run_row("obligation", "VERIFIED", "toolchain", "42", certificate).unwrap();
        let (plain_id, plain) = make_row(None);
        assert!(plain.get("certificate").is_none());
        let large: VerificationCertificate = serde_json::from_value(json!({
            "format": "example-proof/v1", "payload": "AAAA".repeat(3334),
        })).unwrap();
        assert!(!large.fits_local_run());
        let (_, oversized) = make_row(Some(large));
        assert!(oversized.get("certificate").is_none());
        assert_eq!(oversized["certificate_size_bytes"], "10002");

        for size in [0, 1, 9_999, 10_000, 10_001] {
            let raw = vec![0xab; size];
            let certificate = VerificationCertificate::for_local_run("example-proof/v1", &raw).unwrap();
            let (id, mut row) = make_row(certificate);
            if size > 0 {
                let mut check = json!({});
                proof_metrics::solver(&mut check, Some(99));
                proof_metrics::certificate(&mut check, size, Some(101));
                Metrics::from_check(&check).write(&mut row);
                assert_eq!(row["certificate_size_bytes"], size.to_string());
                assert_eq!(row["solver_cpu_ns"], "99");
                assert_eq!(row["certificate_cpu_ns"], "101");
            }
            assert_eq!(plain_id, id);
            if (1..10_000).contains(&size) {
                assert_eq!(row["certificate"]["format"], "example-proof/v1");
                let encoded = row["certificate"]["payload"].as_str().unwrap();
                assert_eq!(encoded.len(), size.div_ceil(3) * 4);
                assert_ne!(llmlang_spg::content_hash(&id, &row).unwrap(),
                           llmlang_spg::content_hash(&id, &plain).unwrap());
            } else {
                assert!(row.get("certificate").is_none());
                if size == 0 { assert_eq!(row, plain); }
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

            // The same exact but false verdict distinguishes explicit trust
            // from certificate replay and from direct proof search. Rejection
            // must precede catalog activation, including on historical imports.
            for policy in ["trust", "certificate_trust", "verify", "paranoid"] {
                let dir = private_state_directory();
                let mut consumer = Server::open(dir.path()).unwrap();
                let result = consumer.call("import_package", json!({"path":path, "verification_policy":policy}));
                if policy == "trust" || policy == "certificate_trust" && format.is_none() {
                    let accepted = result.unwrap();
                    assert_eq!(accepted["verification_status"], "accepted");
                    let report = &accepted["contract_verification"]["report"]["report"];
                    assert!(rows(report, "floating_checks").all(|r| r["verification_run_reuse"]["trusted"] == true));
                    let ws = consumer.call("open_workspace", json!({
                        "snapshot_id":snapshot, "verification_policy":policy,
                    })).unwrap();
                    let request = json!({"workspace_id":ws["workspace_id"], "expected_revision":0});
                    let checked = consumer.call("verify_workspace", request).unwrap();
                    let cited: BTreeSet<_> = rows(&checked, "run_ids").map(|id| id.as_str().unwrap()).collect();
                    assert_eq!(cited, program.tables["verification_runs"].keys().map(String::as_str).collect());
                    // Losing a citation cannot turn a trusted result into a fresh run.
                    let mut missing = program.clone();
                    missing.tables.get_mut("verification_runs").unwrap().clear();
                    assert!(record(&consumer, &mut missing, &mut checked.clone()).is_err());
                    assert!(missing.tables["verification_runs"].is_empty());
                } else {
                    assert_eq!(result.unwrap_err().code, "VerificationFailed");
                    assert!(!consumer.state.snapshots.contains_key(&snapshot));
                }
            }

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
