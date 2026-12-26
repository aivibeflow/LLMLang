//! Source scheduling evidence for hosted calls and typed scalar computations. No public
//! bound, native implementation guarantee or behavioral proof is minted here.
use super::*;
use llmlang_spg::{SchedulingEffectEvidence as Evidence, SchedulingExclusionCheck as Check};
use serde_json::json;
use llmlang_spg::scheduling::{SchedulingClause, EFFECTS};

const KERNEL: u32 = 1;
const SWITCH: u32 = 2;
const WAIT: u32 = 4;
const YIELD_THREAD: u32 = 8;
const BLOCK: u32 = 16;
const ALL: u32 = 31;

#[derive(Default)]
pub(super) struct Local {
    known: u32,
    unknown: u32,
    syscall_candidates: Vec<(String, ResolvedCall, u32)>,
}

impl Local {
    pub(super) fn new(summary: &ThreadBlockSummary) -> Self {
        match summary {
            ThreadBlockSummary::Excludes => Self::default(),
            ThreadBlockSummary::MayBlock(_) => Self { known: BLOCK, unknown: ALL & !BLOCK, ..Self::default() },
            _ => Self { known: 0, unknown: ALL, ..Self::default() },
        }
    }

    pub(super) fn poll(&mut self) {
        // No readiness proof for an ordinary user computation.
        self.known |= WAIT;
    }

    pub(super) fn call(&mut self, call: &Call, polled: bool) {
        match call {
            Call::Source { .. } => (),
            Call::HostThread(p) => {
                // Hosted adapters have no admitted platform scheduling catalog.
                self.unknown |= KERNEL | YIELD_THREAD;
                if matches!(p.thread_block(), host_thread::ThreadBlock::MayBlock) {
                    self.known |= BLOCK;
                }
                self.known |= match p.name {
                    "task_yield" | "task_switch_worker" | "task_fiber_yield"
                    | "task_fiber_switch_worker" | "task_fiber_return_worker" => SWITCH,
                    "task_fiber_wait_cancel" | "task_fiber_wait_cancel_forced"
                    | "task_fiber_wait_completion_for" | "task_fiber_sleep_for"
                    | "task_fiber_offload_libc_i64" => WAIT,
                    "thread_spawn_i64" | "thread_run_scoped_i64" => KERNEL,
                    _ if polled => WAIT,
                    _ => 0,
                };
            }
            Call::Syscall(_) => {
                self.known |= KERNEL;
                self.unknown |= ALL;
            }
            _ => self.unknown |= ALL,
        }
    }

    // Delay catalog resolution until projection. The inline safety walk does
    // not need a receipt to reject a possible wait and can revisit this body.
    pub(super) fn syscall_candidate(&mut self, namespace: &str, pin: &ResolvedCall, pause: bool) {
        let effect = if pause { BLOCK } else { YIELD_THREAD };
        self.syscall_candidates.push((namespace.into(), pin.clone(), effect));
    }

    fn evidence(&self) -> Result<Evidence> {
        Evidence::from_masks(self.known, self.unknown).map_err(validation)
    }
}

type Edges = Vec<(String, String)>;
struct Node {
    local: Evidence,
    syscall_receipts: BTreeMap<String, String>,
    inline: Edges,
    separate: Edges,
    cold: Edges,
    offloaded: Edges,
    pins: BTreeSet<ResolvedCall>,
    coroutine: bool,
}

fn node(owner: &str, package: &Package, row: &Value, bindings: &CallBindings) -> Result<Node> {
    let coroutine = package.function_signature(row).map_err(validation)?.callable_kind()
        != llmlang_spg::CallableKind::Synchronous;
    let mut local = Local::default();
    let mut inline = Vec::new();
    let mut separate = Vec::new();
    let mut cold = Vec::new();
    let mut offloaded = Vec::new();
    let mut pins = BTreeSet::new();
    if llmlang_spg::is_c_import(row) {
        local.unknown = ALL;
    } else if row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::record_mutation::KIND {
        let sig = package.function_signature(row).map_err(validation)?;
        let (pin, _) = llmlang_spg::structure::receiver_type(&sig.typed["parameters"][0]["type"])
            .ok_or_else(||validation("missing release receiver"))?;
        let edge = crate::parent_record::frame_release(package, pin)?;
        if row["impl_hash"] != edge["callee_impl_hash"] {
            return Err(validation("changed frame release"));
        }
        local.unknown = edge["public_allowed_mask"].as_u64().ok_or_else(||validation("missing public release mask"))? as u32;
    } else if crate::scalar_source::supported_signature(package, row) {
        let body = crate::scalar_source::body(package, row)?;
        crate::obligations::collect_pins(&body, &mut pins);
        inline.extend(pins.iter().map(|pin| (pin.callee_impl_hash.clone(), pin.callee_impl_hash.clone())));
    } else {
        let mut r = resolve_source(owner, package, row, bindings, LINUX_X86_64, Some(&bindings.cleanup_owners))?;
        local = r.effects;
        pins = r.resolved;
        inline = r.inline;
        inline.extend(r.activated_callbacks.split_off(r.submitted_callback_count));
        inline.extend(local_cleanup_calls(package, bindings, &bindings.cleanup_owners,
            LINUX_X86_64, &r.local_cleanup_records)?);
        cold = r.cold;
        offloaded = r.offloaded;
        separate = r.submitted_tasks;
        separate.extend(r.activated_callbacks);
    }
    let mut syscall_receipts = BTreeMap::new();
    for (namespace, pin, effect) in local.syscall_candidates.drain(..) {
        let caller = row["impl_hash"].as_str().ok_or_else(|| validation("missing scheduling caller"))?;
        if let Some(hash) = cleanup_edge::approved_syscall(
            package, bindings, caller, &pin, &namespace, LINUX_X86_64,
        )? {
            // Positive observations only. No v3 catalog exclusion is inferred.
            local.known |= effect;
            syscall_receipts.insert(pin.callee_impl_hash, hash);
        }
    }
    Ok(Node { syscall_receipts, local: local.evidence()?, inline, separate, offloaded, cold, pins, coroutine })
}

fn result(check: Check) -> Value {
    match check {
        Check::Satisfied => json!({"status":"satisfied"}),
        Check::Disallowed(mask) => json!({"status":"disallowed","mask":mask}),
        Check::Unresolved(mask) => json!({"status":"unresolved","mask":mask}),
    }
}

// Least fixed point, including recursive components. Requeue callers
// only when an effect becomes unresolved or known. A cold, submitted or
// offloaded activation never contributes its body to this interval.
fn summaries(graph: &BTreeMap<String, Node>) -> Result<BTreeMap<&str, Evidence>> {
    let mut callers = BTreeMap::<&str, BTreeSet<&str>>::new();
    let mut summaries = BTreeMap::new();
    let mut pending = BTreeSet::new();
    for (id, node) in graph {
        summaries.insert(id.as_str(), node.local);
        pending.insert(id.as_str());
        for (_, child) in &node.inline {
            if !graph.contains_key(child) {
                return Err(validation("unresolved inline scheduling provider"));
            }
            callers.entry(child).or_default().insert(id);
        }
    }
    while let Some(id) = pending.pop_first() {
        let child = summaries[id];
        for &caller in callers.get(id).into_iter().flatten() {
            let merged = summaries[caller].merge(child);
            if summaries[caller] != merged {
                summaries.insert(caller, merged);
                pending.insert(caller);
            }
        }
    }
    Ok(summaries)
}

pub(in crate) fn projection(server: &crate::Server, program: &crate::Program, package: &Package) -> Result<Option<Value>> {
    if program.name == BUILTIN || (!program.unified
        && program.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION) {
        return Ok(None);
    }
    let mut pending = BTreeSet::new();
    let mut async_root = false;
    for (id, row) in &program.tables["functions"] {
        if package.function_signature(row).map_err(validation)?.callable_kind()
            != llmlang_spg::CallableKind::Synchronous
        {
            async_root = true;
        }
        if (row["canonical_body"].is_string() || crate::hosted::covers(row))
            && llmlang_spg::target_matches(llmlang_spg::target_scope(row).map_err(validation)?, LINUX_X86_64)
        {
            pending.insert(id.clone());
        }
    }
    let mut graph = BTreeMap::new();
    if program.unified && async_root {
        use llmlang_spg::scheduling::{SchedulingBoundary::*, SchedulingCall::Exact};
        let checked = crate::inspection::resolved_graph(&program.name, &mut package.clone())?;
        for (id, (local, calls)) in checked.computation_scheduling().map_err(validation)? {
            let mut inline = Vec::new();
            let mut cold = Vec::new();
            for edge in calls {
                match edge {
                    Inline(Exact(child)) => inline.push(("direct".into(), child.to_owned())),
                    DeferredCold(Exact(child)) => cold.push(("construct".into(), child.to_owned())),
                    _ => return Err(validation("unclassified scalar computation invocation")),
                }
            }
            let row = &package.tables["functions"][id];
            let coroutine = package.function_signature(row).map_err(validation)?.callable_kind()
                != llmlang_spg::CallableKind::Synchronous;
            graph.insert(id.to_owned(), Node {
                syscall_receipts: BTreeMap::new(), local, inline, separate: Vec::new(), offloaded: Vec::new(), cold, pins: BTreeSet::new(), coroutine,
            });
        }
        if pending.is_empty() {
            return report(program, package, graph, "portable_scalar_computation", "portable");
        }
    }
    if !async_root && !program.tables["verification_obligations"].values().any(|edge| {
        edge["callee_impl_hash"].as_str().and_then(|id| package.tables["functions"].get(id))
            .is_some_and(|row| matches!(host_thread::primitive(package, row, LINUX_X86_64), Ok(Some(_))))
    }) {
        return Ok(None);
    }
    let (_, deferred) = crate::obligations::from_ir(&program.package())?;
    pending.retain(|id| !deferred.contains_key(id) || crate::hosted::covers(&program.tables["functions"][id]));
    if pending.is_empty() {
        return Ok(None);
    }
    let bindings = server.native_catalogs(program)?;
    while let Some(id) = pending.pop_first() {
        if graph.contains_key(&id) {
            continue;
        }
        let row = package.tables["functions"].get(&id).ok_or_else(|| validation("missing scheduling provider"))?;
        let owner = if program.tables["functions"].contains_key(&id) { &program.name } else { "" };
        let n = match node(owner, package, row, &bindings) {
            Ok(n) => n,
            Err(e) if !program.unified && e.code == "MissingImplementation" => return Ok(None),
            Err(e) => return Err(e),
        };
        pending.extend(n.inline.iter().chain(&n.separate).chain(&n.offloaded).map(|(_, id)| id.clone()));
        graph.insert(id, n);
    }
    report(program, package, graph, "hosted_source_calls", "linux-x86_64")
}

// For each policy, link a failure to its nearest inline origin. A node
// reporting a known conflict must never point at an unresolved origin.
// Keep one hop per node instead of copying every prefix of a deep chain.
// Following a link strictly decreases distance, even inside a recursive SCC.
fn witnesses<'a>(
    graph: &'a BTreeMap<String, Node>,
    summaries: &BTreeMap<&str, Evidence>,
) -> Result<BTreeMap<&'a str, BTreeMap<&'static str, Value>>> {
    use std::collections::VecDeque;
    let mut callers = BTreeMap::<&str, Vec<(&str, &str)>>::new();
    for (id, node) in graph {
        for (operation, child) in &node.inline {
            callers.entry(child).or_default().push((id, operation));
        }
    }
    let mut links = BTreeMap::<&str, BTreeMap<_, _>>::new();
    for (name, bit) in EFFECTS {
        let policy = SchedulingClause::forbidding(bit).map_err(validation)?;
        let mut pending = VecDeque::new();
        let mut seen = BTreeSet::new();
        for (id, node) in graph {
            let finding = policy.check(node.local);
            if finding != Check::Satisfied
                && std::mem::discriminant(&finding) == std::mem::discriminant(&policy.check(summaries[id.as_str()]))
            {
                seen.insert(id.as_str());
                pending.push_back((id.as_str(), finding, 0usize));
            }
        }
        while let Some((child, finding, distance)) = pending.pop_front() {
            for &(parent, operation) in callers.get(child).into_iter().flatten() {
                if std::mem::discriminant(&policy.check(summaries[parent])) != std::mem::discriminant(&finding)
                    || !seen.insert(parent)
                {
                    continue;
                }
                links.entry(parent).or_default().insert(name, json!({
                    "operation":operation,"callee_impl_hash":child,"distance":distance + 1,
                    "origin":result(finding),
                }));
                pending.push_back((parent, finding, distance + 1));
            }
        }
    }
    Ok(links)
}

fn report(program: &crate::Program, package: &Package, graph: BTreeMap<String, Node>,
    scope: &str, target: &str) -> Result<Option<Value>> {
    if graph.is_empty() {
        return Ok(None);
    }
    let summaries = summaries(&graph)?;
    let links = witnesses(&graph, &summaries)?;
    let unrestricted = SchedulingClause::from_mask(ALL).map_err(validation)?;
    let mut rows = BTreeMap::new();
    for (id, n) in &graph {
        let summary = summaries[id.as_str()];
        let (known, unknown) = summary.masks();
        let limit = if n.coroutine { unrestricted.in_coroutine() } else { unrestricted };
        let allowed = limit.allowed_mask();
        let compatibility = limit.check(summary);
        if let Check::Disallowed(_) = compatibility {
            return Err(validation(format!("inline coroutine {id} can block the OS thread (thread_block)")));
        }
        let mut forbids = BTreeMap::new();
        for (name, bit) in EFFECTS {
            forbids.insert(name, result(summary.check_exclusions(bit).map_err(validation)?));
        }
        rows.insert(id, json!({
            "contract":package.tables["functions"][id]["provided_contract_hash"],
            "pins":n.pins, "inline":n.inline, "submitted":n.separate, "cold":n.cold, "offloaded":n.offloaded,
            "local_masks":n.local.masks(), "known_may_mask":known, "unknown_mask":unknown,
            "intrinsic_allowed_mask":allowed, "compatibility":result(compatibility), "forbids":forbids,
        }));
        if let Some(witnesses) = links.get(id.as_str()) {
            rows.get_mut(id).unwrap()["inline_witnesses"] = json!(witnesses);
        }
        if !n.syscall_receipts.is_empty() {
            rows.get_mut(id).unwrap()["syscall_receipts"] = json!(n.syscall_receipts);
        }
    }
    let calls: Vec<_> = package.tables["verification_obligations"].values()
        .filter(|edge| edge["kind"] == "call_compatibility"
            && edge["caller_impl_hash"].as_str().is_some_and(|id| graph.contains_key(id)))
        .collect();
    let context = crate::hash(&json!(["llmlang-source-scheduling/v1", program.name,
        program.manifest.dependencies, scope, target, calls,
        crate::verification_runs::server_digest()?, rows]))?;
    Ok(Some(json!({"target":target,"scope":scope,"native":"UNCHECKED",
        "context":context,"functions":rows})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheduling_clause_identity_uses_only_normalized_rule_material() {
        let manifest = llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        };
        let identity = |source: Option<&str>| {
            let rule = source.map(|text| {
                let bound = text.parse::<SchedulingClause>().unwrap();
                crate::changes::rule_identity(&bound.canonical_rule()).unwrap()
            });
            let contract = crate::changes::contract_identity(&manifest, "function", &Value::Null, rule.iter()).unwrap();
            (rule, contract)
        };
        let wait = identity(Some("effects { allows_up_to(coroutine_wait) forbids(kernel_entry) }"));
        assert_eq!(wait, identity(Some("effects { allows(coroutine_wait) }")));
        assert_eq!(wait, identity(Some("effects { allows(coroutine_wait, coroutine_switch) }")));
        assert_ne!(wait.1, identity(Some("effects { allows(coroutine_switch) }")).1);
        assert_ne!(identity(None).1, identity(Some("effects { allows() }")).1);
    }

    #[test]
    fn recursive_cleanup_with_delegation_and_unknowns() {
        let edge = |id: &str| ("call".to_owned(), id.to_owned());
        let node = |known, unknown, inline| Node {
            syscall_receipts: BTreeMap::new(),
            local: Evidence::from_masks(known, unknown).unwrap(),
            inline, cold: vec![], separate: vec![], offloaded: vec![],
            pins: BTreeSet::new(), coroutine: false,
        };
        let mut graph = BTreeMap::from([
            ("a".to_owned(), node(0, KERNEL, vec![edge("b")])),
            ("b".to_owned(), node(WAIT, 0, vec![edge("a"), edge("cleanup")])),
            ("cleanup".to_owned(), node(YIELD_THREAD, 0, vec![])),
            ("worker".to_owned(), node(KERNEL | BLOCK, 0, vec![])),
        ]);
        graph.get_mut("b").unwrap().offloaded.push(edge("worker"));
        let actual = summaries(&graph).unwrap();
        for id in ["a", "b"] {
            assert_eq!(actual[id].masks(), (SWITCH | WAIT | YIELD_THREAD, KERNEL));
            assert_eq!(actual[id].check_allowed_mask(15).unwrap(), Check::Satisfied);
            assert_eq!(actual[id].check_allowed_mask(7).unwrap(), Check::Disallowed(YIELD_THREAD));
        }
        graph.get_mut("cleanup").unwrap().inline.push(edge("worker"));
        assert_eq!(summaries(&graph).unwrap()["a"].masks(), (ALL, 0));
        let links = witnesses(&graph, &summaries(&graph).unwrap()).unwrap();
        // Prefer the concrete conflict through cleanup over a local unknown.
        for (id, target, distance) in [("a", "b", 3), ("b", "cleanup", 2), ("cleanup", "worker", 1)] {
            assert_eq!(links[id]["kernel_entry"], json!({
                "operation":"call","callee_impl_hash":target,"distance":distance,
                "origin":{"status":"disallowed","mask":1}
            }));
        }
        assert!(!links.contains_key("worker"));
        graph.remove("worker");
        assert!(summaries(&graph).is_err());
    }

    #[test]
    fn stale_scheduling_projection_fails_commit_until_verified_again() {
        let state = crate::tests::private_state_directory();
        let mut server = crate::Server::open(state.path()).unwrap();
        let w = server.call("create_package", json!({
            "name":"scheduling", "language_version":llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        })).unwrap();
        let id = w["workspace_id"].as_str().unwrap();
        let staged = server.call("apply_change_set", json!({
            "workspace_id":id, "expected_revision":0, "idempotency_key":"stage",
            "operations":[
                {"op":"set_version","version":"1","expected_version":null},
                {"op":"put_contract","id":"plain","rules":[]},
                {"op":"put_function","id":"work","signature":"() -> I64 effects(suspends)",
                 "canonical_body":"{ 19i64 }","provided_contract":{"local":"plain"}},
                {"op":"put_interface","id":"api","name":"scheduling.work","public_contract":{"local":"plain"}},
                {"op":"bind","interface":{"local":"api"},"implementation":{"local":"work"},"expected_implementation":null}
            ],
        })).unwrap();
        let revision = staged["revision"].as_u64().unwrap();
        let scope = json!({"workspace_id":id,"expected_revision":revision});
        let verified = server.call("verify_workspace", scope.clone()).unwrap();
        assert_eq!(verified["report"]["ok"], true);
        let pin = staged["identities"]["work"].as_str().unwrap();
        assert_eq!(verified["scheduling_projection"]["functions"][pin]["intrinsic_allowed_mask"], 15);
        for field in ["target", "context", "functions", "absent"] {
            let reports = &mut server.state.workspaces.get_mut(id).unwrap().reports;
            let saved = reports.get_mut(&revision).unwrap();
            if field == "absent" {
                saved.as_object_mut().unwrap().remove("scheduling_projection");
            } else {
                saved["scheduling_projection"][field] = json!("stale");
            }
            let error = server.call("commit_workspace", scope.clone()).unwrap_err();
            assert_eq!(error.code, "VerificationFailed");
            assert!(error.message.contains("scheduling inputs changed"));
            let refreshed = server.call("verify_workspace", scope.clone()).unwrap();
            assert_eq!(refreshed["scheduling_projection"], verified["scheduling_projection"]);
        }
        server.call("commit_workspace", scope).unwrap();
    }
}
