//! Normal-return contracts for the checked hosted task and pair AST.
//! The abstraction ranges over observations, not scheduler traces. Every
//! possible interleaving can advance the peer between operations. Readiness
//! is monotone, but carries no information about the peer's result.
fn operation(node: &serde_json::Value) -> Option<&str> {
    llmlang_spg::canonical_ast::hosted::operation(node["operation"].as_str()?)
}

use crate::{hosted, native, primitive_contracts::Boundaries, validation, Package, Result};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

mod ownership;

pub(super) const MODEL: &str = "llmlang.hosted-completion.v2";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Peer {
    NoParameter,
    Detached,
    PreCancelled,
    Pending,
    Requested,
    Terminal,
}
use Peer::*;

impl Peer {
    fn successors(self) -> &'static [Peer] {
        match self {
            NoParameter => &[NoParameter],
            Detached => &[Detached, PreCancelled, Pending, Requested, Terminal],
            PreCancelled => &[PreCancelled, Requested, Terminal],
            Pending => &[Pending, Requested, Terminal],
            Requested => &[Requested, Terminal],
            Terminal => &[Terminal],
        }
    }
    fn admitted(self) -> bool {
        !matches!(self, NoParameter | Detached | PreCancelled)
    }
}

#[derive(Clone)]
struct Trace {
    initial: Peer,
    // Only a fixed initial observation without an assumed intervening
    // dispatch is a counterexample. Other paths are conservative bounds.
    concrete: bool,
    events: Vec<&'static str>,
}
type States = BTreeMap<Peer, Trace>;
type Returns = BTreeMap<i64, Value>;
fn bad() -> crate::ServerError {
    validation("unclassified hosted completion transition")
}
fn record(results: &mut Returns, n: &Value, trace: Trace) -> Result<()> {
    let value = n["i64"].as_i64().ok_or_else(bad)?;
    if !results.contains_key(&value) || trace.concrete {
        results.insert(
            value,
            json!({"initial_peer":format!("{:?}",trace.initial),
            "events":trace.events,"source_confirmed":trace.concrete}),
        );
    }
    Ok(())
}
fn guard(mut expr: &Value) -> (&Value, bool) {
    let mut inverted = false;
    while let Some(child) = expr.get("not") {
        inverted = !inverted;
        expr = child;
    }
    (expr, inverted)
}

// Run the same transfer functions with terminal observations removed to
// find the results a worker can publish before its borrowed peer settles.
fn task(body: &Value, before_terminal: bool) -> Result<Returns> {
    let initial: &[Peer] = if body["parameters"][0] != "TaskCancelRef" {
        &[NoParameter]
    } else {
        &[Detached, PreCancelled, Pending, Requested, Terminal]
    };
    task_from(
        body,
        initial,
        if before_terminal {
            Perspective::BeforeTerminal
        } else {
            Perspective::Any
        },
    )
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Perspective {
    Any,
    BeforeTerminal,
    Own,
    // Results possible while a separate, unattached control remains fresh.
    StillDetached,
}

fn task_from(body: &Value, initial: &[Peer], perspective: Perspective) -> Result<Returns> {
    let before_terminal = matches!(perspective, Perspective::BeforeTerminal | Perspective::Own);
    let mut states: States = initial
        .iter()
        .copied()
        .map(|initial| {
            (
                initial,
                Trace {
                    initial,
                    concrete: !matches!(initial, Requested),
                    events: vec![],
                },
            )
        })
        .collect();
    let mut returns = Returns::new();
    for step in body["statements"].as_array().ok_or_else(bad)? {
        let mut next = States::new();
        for (prior, path) in states {
            for &peer in prior.successors() {
                // The initial set is also the invariant for this capture.
                // A separate local control cannot acquire a target while the
                // synchronous driver is inside this pair.
                if !initial.contains(&peer) || before_terminal && peer == Terminal {
                    continue;
                }
                // The reviewed local stackless runner drops a requested frame
                // on redispatch. Yield always parks once. Even zero-deadline
                // waits check cancellation before observing their target.
                // A synchronous return in the requesting poll still wins.
                if perspective == Perspective::Own
                    && peer == Requested
                    && (step["kind"] == "await"
                        || step["kind"] == "if_return"
                            && guard(&step["condition"]).0["kind"] == "await")
                {
                    continue;
                }
                let mut trace = path.clone();
                trace.concrete &= peer == prior;
                let mut target = peer;
                match step["kind"].as_str() {
                    Some("return") => {
                        record(&mut returns, &step["value"], trace)?;
                        continue;
                    }
                    Some("let") if step["initializer"]["kind"] == "completion" => {
                        if !peer.admitted() {
                            trace.events.push("view_unavailable");
                            record(&mut returns, &step["initializer"]["otherwise"], trace)?;
                            continue;
                        }
                        trace.events.push("view_only");
                    }
                    Some("await")
                        if operation(step) == Some("task_completion_wait")
                            && peer.admitted() =>
                    {
                        // The cancelled waiter has no normal continuation.
                        // On any normal continuation the peer has settled.
                        if before_terminal {
                            continue;
                        }
                        trace.concrete &= peer == Terminal;
                        target = Terminal;
                        trace.events.push("acquire_terminal");
                    }
                    Some("await") if operation(step) == Some("task_yield") => {
                        trace.events.push("yield");
                        if peer != Terminal && peer != NoParameter {
                            trace.concrete = false;
                        }
                    }
                    Some("if_return") => {
                        let (condition, inverted) = guard(&step["condition"]);
                        let observed = match operation(condition) {
                            Some("task_cancel") => {
                                target = match peer {
                                    Detached => PreCancelled,
                                    Pending => Requested,
                                    _ => peer,
                                };
                                if perspective == Perspective::StillDetached
                                    && target == PreCancelled
                                {
                                    continue;
                                }
                                trace.events.push(if target != peer {
                                    "request_accepted"
                                } else {
                                    "request_declined"
                                });
                                target != peer
                            }
                            Some("task_completion_is_ready") if peer.admitted() => {
                                trace.events.push(if peer == Terminal {
                                    "acquire_terminal"
                                } else {
                                    "pending"
                                });
                                peer == Terminal
                            }
                            Some(
                                "task_completion_wait_for"
                                | "task_completion_wait_yield_for",
                            ) if peer.admitted() => {
                                // A terminal observation wins even at deadline zero.
                                // A timeout makes no claim on the target or its result.
                                if peer != Terminal {
                                    trace.concrete &= condition["arguments"][1]["u32"] == 0;
                                    trace.events.push("timeout");
                                } else {
                                    trace.events.push("acquire_terminal");
                                }
                                peer == Terminal
                            }
                            _ => return Err(bad()),
                        };
                        if observed != inverted {
                            record(&mut returns, &step["value"], trace)?;
                            continue;
                        }
                    }
                    Some("unit") => (),
                    _ => return Err(bad()),
                }
                if trace.concrete || !next.contains_key(&target) {
                    next.insert(target, trace);
                }
            }
        }
        states = next;
    }
    if !states.is_empty() || (perspective == Perspective::Any && returns.is_empty()) {
        return Err(bad());
    }
    Ok(returns)
}

struct Summary {
    normal: Returns,
    before_terminal: Returns,
    captures: Option<Captures>,
}

// Only a successful admission attaches both controls before either poll.
// The current slot cannot publish until after its own return and cleanup.
// A different slot can advance even when its cancellation was requested.
struct Captures {
    own: Returns,
    peer: Returns,
    detached: Returns,
    still_detached: Returns,
    peer_before_terminal: Returns,
    retained: Returns,
}

impl Captures {
    fn new(body: &Value) -> Result<Self> {
        Ok(Self {
            own: task_from(body, &[Pending, Requested], Perspective::Own)?,
            peer_before_terminal: task_from(
                body,
                &[Pending, Requested],
                Perspective::BeforeTerminal,
            )?,
            still_detached: task_from(body, &[Detached], Perspective::StillDetached)?,
            peer: task_from(body, &[Pending, Requested, Terminal], Perspective::Any)?,
            detached: task_from(body, &[Detached, PreCancelled], Perspective::Any)?,
            retained: task_from(body, &[Terminal], Perspective::Any)?,
        })
    }
}

pub(super) fn owner_worker(body: &Value) -> Result<&str> {
    ownership::pairs(body)?.into_iter().flat_map(|p| p.workers).find(|w| w.owner.is_some())
        .map(|w| w.operation).ok_or_else(bad)
}

pub(super) fn local_ownership(body: &Value) -> Result<()> {
    match body["mode"].as_str() {
        Some("driver") => {
            ownership::pairs(body)?;
        }
        Some("task") => {
            ownership::task(body)?;
        }
        Some("scope") => (),
        _ => return Err(bad()),
    }
    Ok(())
}

// Only a matching non-tail pattern continues. Both controls then retain
// terminal slots even if one outcome was None. A later borrowed view can
// observe readiness but cannot take either result again.
fn driver(body: &Value, workers: &BTreeMap<String, Summary>) -> Result<(Returns, Value)> {
    let mut settled = BTreeMap::new();
    let mut pre_cancelled = BTreeMap::new();
    let no_poll = Returns::new();
    let mut sites = Vec::new();
    let mut returns = Returns::new();
    let mut exit = |value: &Value, event: &str, confirmed: bool| -> Result<()> {
        let key = if body["result"] == "I64" {
            "i64"
        } else {
            "exit_status"
        };
        let n = value[key].as_i64().ok_or_else(bad)?;
        returns
            .entry(n)
            .or_insert_with(|| json!({"event":event,"source_confirmed":confirmed}));
        Ok(())
    };
    let mut continuing = true;
    let pairs = ownership::pairs(body)?;
    let transfer = pairs.iter().find(|pair| pair.workers.iter().any(|w| w.owner.is_some())).map(|pair| pair.site);
    for pair in pairs {
        let branch = pair.branch;
        let fresh = pair.controls[0] != pair.controls[1]
            && pair.controls.iter().all(|c| !settled.contains_key(c));
        let mut possible = true;
        let mut requires_other = [false; 2];
        let mut slots = vec![];
        let mut requests = vec![];
        for (i, work) in pair.workers.iter().enumerate() {
            let results = workers.get(work.operation).ok_or_else(bad)?;
            let previous = work.control.and_then(|c| settled.get(&c).copied());
            let (kind, normal) = match (work.control, &results.captures) {
                (None, None) => ("none", &results.normal),
                (Some(_), Some(c)) if previous.is_some() => ("retained", &c.retained),
                (Some(id), Some(c)) if id == pair.controls[i] => ("own", &c.own),
                (Some(id), Some(c)) if id == pair.controls[1 - i] => ("peer", &c.peer),
                (Some(_), Some(c)) => ("detached", &c.detached),
                _ => return Err(bad()),
            };
            // A matched value can force a request on an unattached
            // control. Carry only necessary facts down the success edge.
            // Pair admission attaches even a pre-cancelled slot, then
            // destroys its cold capture without ever polling that worker.
            let cancelled_at = pre_cancelled.get(&pair.controls[i]);
            let normal = if cancelled_at.is_some() {
                &no_poll
            } else {
                normal
            };
            if let Some(expected) = branch["pattern"][i].as_i64() {
                possible &= normal.contains_key(&expected);
                if let Some(c) = &results.captures {
                    requires_other[i] =
                        kind == "peer" && !c.peer_before_terminal.contains_key(&expected);
                    if kind == "detached" && !c.still_detached.contains_key(&expected) {
                        requests.push(work.control.ok_or_else(bad)?);
                    }
                }
            }
            let mut slot = json!({"token":work.origin,"moves":work.bindings,"worker":work.operation,
                "capture_kind":kind,"if_admitted_results":normal.keys().collect::<Vec<_>>(),
                "control":pair.controls[i],"capture":work.control,"retained_from":previous});
            if work.owner.is_some() {
                slot["owner_parameter"] = json!(0);
                slot["frame_parameter"] = json!(usize::from(work.control.is_some()));
                if work.control.is_none() { slot["capture_kind"] = json!("owned_record"); }
            }
            if let Some(site) = cancelled_at {
                slot["pre_cancelled_at"] = json!(site);
            }
            slots.push(slot);
        }
        if !continuing {
            continue;
        }
        let may_match = fresh && possible && requires_other != [true, true];
        sites.push(
            json!({"site":pair.site,"slots":slots,"pattern":branch["pattern"],
            "may_admit":fresh,"may_match":may_match,
            "on_non_admission":"drop_unpolled_pair","on_settlement":"consume_pair_once"}),
        );
        if let Some(site) = transfer {
            let current = sites.last_mut().ok_or_else(bad)?;
            current["on_owner_exit"] = json!(match pair.site.cmp(&site) {
                std::cmp::Ordering::Less => "drop_driver_parameter",
                std::cmp::Ordering::Equal => "drop_in_frame",
                std::cmp::Ordering::Greater => "already_consumed",
            });
        }
        exit(
            &branch["unavailable"],
            "not_admitted",
            settled.is_empty() && !fresh,
        )?;
        if fresh {
            exit(&branch["mismatch"], "settled_mismatch", false)?;
        }
        continuing = may_match && !pair.tail;
        if continuing {
            if branch["success"]["kind"] != "unit" {
                return Err(bad());
            }
            for control in requests {
                pre_cancelled.entry(control).or_insert(pair.site);
            }
            for control in pair.controls {
                settled.insert(control, pair.site);
            }
        } else if may_match {
            exit(&branch["success"], "settled_match", false)?;
        }
    }
    if continuing {
        let last = body["statements"]
            .as_array()
            .and_then(|s| s.last())
            .ok_or_else(bad)?;
        exit(&last["value"], "return", settled.is_empty())?;
    }
    if returns.is_empty() {
        return Err(bad());
    }
    Ok((returns, json!({"pair_sites":sites})))
}

pub(super) fn job(
    package: &Package,
    implementation: &str,
    check: &Value,
    rules: &[&Value],
    boundaries: &Boundaries<'_>,
    catalog: &native::Catalog,
) -> Result<Value> {
    let row = &package.tables["functions"][implementation];
    let ast = &row["canonical_body"];
    let body = &ast["body"];
    if !matches!(
        check["kind"].as_str(),
        Some("body_conformance" | "public_refinement" | "call_refinement")
    ) || rules.iter().any(|r| {
        r["kind"] != "ensures" || !r["predicate"].is_string() || !r["check_boundary"].is_null()
    }) {
        return Err(validation(
            "hosted completion contracts support result-only ensures",
        ));
    }
    let mut selected = BTreeMap::new();
    let mut domains = BTreeMap::new();
    for name in hosted::workers(ast)?.keys() {
        let binding = hosted::worker_binding(catalog, name)?;
        let (scope, id) = binding.select(native::LINUX_X86_64, &package.tables["functions"])?;
        let worker = &package.tables["functions"][id];
        if scope != native::LINUX_X86_64
            || !hosted::covers(worker)
            || worker["canonical_body"]["body"]["mode"] != "task"
            || worker["provided_contract_hash"] != binding.pin.required_contract_hash
        {
            return Err(bad());
        }
        let worker_body = &worker["canonical_body"]["body"];
        let domain = Summary {
            normal: task(worker_body, false)?,
            before_terminal: task(worker_body, true)?,
            captures: if worker_body["parameters"][0] == "TaskCancelRef" {
                Some(Captures::new(worker_body)?)
            } else {
                None
            },
        };
        selected.insert(
            name.clone(),
            json!({"implementation_hash":id,"interface":binding.pin,
            "body_hash":worker["body_hash"],"provided_contract_hash":worker["provided_contract_hash"],
            "ownership":ownership::task(worker_body)?,
            "retained_terminal_results":domain.captures.as_ref().map(|c| c.retained.keys().collect::<Vec<_>>()),
            "before_peer_terminal":domain.before_terminal.keys().collect::<Vec<_>>(),
            "normal_results":domain.normal.keys().collect::<Vec<_>>() }),
        );
        domains.insert(name.clone(), domain);
    }
    let (returns, ownership) = match body["mode"].as_str() {
        Some("task") => (task(body, false)?, ownership::task(body)?),
        Some("driver") => driver(body, &domains)?,
        _ => return Err(bad()),
    };
    let pins = boundaries
        .dependencies
        .get(implementation)
        .ok_or_else(bad)?;
    // Require the complete primitive closure of this exact driver and
    // selected workers. A receipt from one worker cannot cover its sibling.
    let mut expected = BTreeSet::new();
    for caller in std::iter::once(implementation).chain(
        selected.values().filter_map(|w| w["implementation_hash"].as_str()),
    ) {
        for pin in hosted::refs(&package.tables["functions"][caller])? {
            let name = llmlang_spg::canonical_ast::hosted::registration(&pin.qualified_interface)
                .ok_or_else(bad)?;
            expected.insert((caller, name, pin.required_contract_hash, pin.function_signature_hash));
        }
    }
    let mut observed = BTreeSet::new();
    let mut assumptions = vec![];
    for &id in pins {
        let boundary = boundaries
            .rows
            .iter()
            .find(|b| b["implementation_hash"] == id)
            .ok_or_else(bad)?;
        let provider = &package.tables["functions"][id];
        let name = crate::unified_source::primitive_name(provider)?.ok_or_else(bad)?;
        let binding = crate::completion_protocol::selected(package, id, boundary)?;
        if boundary["completion_protocol"] != binding {
            return Err(bad());
        }
        let calls: Vec<_> = boundary["calls"]
            .as_array()
            .ok_or_else(bad)?
            .iter()
            .filter(|edge| {
                let caller = &edge["caller_impl_hash"];
                caller == implementation
                    || selected
                        .values()
                        .any(|w| w["implementation_hash"] == *caller)
            })
            .collect();
        if calls.is_empty()
            || calls.iter().any(|edge| {
                edge["callee_impl_hash"] != id
                    || edge["caller_required_contract_hash"] != provider["provided_contract_hash"]
                    || !edge["obligation_hash"].is_string()
                    || !edge["verification_context_hash"].is_string()
            })
        {
            return Err(bad());
        }
        for edge in &calls {
            if edge["kind"] != "call_compatibility" {
                return Err(bad());
            }
            observed.insert((
                edge["caller_impl_hash"].as_str().ok_or_else(bad)?,
                name.to_owned(),
                provider["provided_contract_hash"].as_str().ok_or_else(bad)?.to_owned(),
                provider["function_signature_hash"].as_str().ok_or_else(bad)?.to_owned(),
            ));
        }
        assumptions.push(json!({"primitive":name,"implementation_hash":id,"contract_hash":boundary["primitive_contract_hash"],
            "protocol":binding,"calls":calls,"runtime_digest":boundary["primitive_runtime_digest"]}));
    }
    if observed != expected {
        return Err(validation("incomplete hosted completion primitive evidence"));
    }
    let mut proof = check.clone();
    proof["implementation_hash"] = json!(implementation);
    proof["target"] = json!({"arch":"x86_64","os":"linux"});
    proof["completion"] = json!({"body_hash":row["body_hash"],"mode":body["mode"],"result_type":body["result"],"workers":selected,
        "ownership_profile":"llmlang.hosted-local-ownership/v1","ownership":ownership,"domain":returns,"result_access":if body["mode"]=="driver"{"settled_pair"}else{"readiness_only"},
        "cancelled_waiter_returns_value":false,"progress_assumed":false});
    if let Some(release) = hosted::frame_release(package, row)? {
        proof["completion"]["ownership"]["frame_release"] = release;
    }
    proof["primitive_assumptions"] = json!(assumptions);
    proof["rules"] = json!(rules);
    Ok(proof)
}

#[cfg(test)]
mod tests {
    use super::*;
    use llmlang_spg::canonical_ast::{hosted::project, PackageCall};

    fn analyze(statements: &str) -> Returns {
        let src = format!(
            "{{ let view = match builtin::task_completion(peer) {{
            Some(view) => view, None => return -1i64,
        }}; {statements} 1i64 }}"
        );
        let (_, ast) = project("async (peer: TaskCancelRef) -> I64", &src, |name| {
            Ok(PackageCall {
                package_slot: "builtin".into(),
                qualified_interface: name.into(),
                required_interface_hash: "1".repeat(64),
                required_contract_hash: "2".repeat(64),
                function_signature_hash: "3".repeat(64),
            })
        })
        .unwrap();
        task(&ast["body"], false).unwrap()
    }

    #[test]
    fn acquire_persists_across_dispatch_and_deadline() {
        let domain = analyze(
            "
            builtin::task_completion_wait(&view).await;
            builtin::task_yield().await;
            if !builtin::task_completion_wait_for(&view, 0u32).await { return 2i64; }
            if builtin::task_cancel(peer) { return 3i64; }",
        );
        assert_eq!(domain.keys().copied().collect::<Vec<_>>(), [-1, 1]);
    }

    #[test]
    fn request_does_not_publish_and_cannot_be_accepted_twice() {
        let domain = analyze(
            "
            if !builtin::task_cancel(peer) { return 2i64; }
            if builtin::task_cancel(peer) { return 3i64; }
            if !builtin::task_completion_is_ready(&view) { return 0i64; }",
        );
        assert_eq!(domain.keys().copied().collect::<Vec<_>>(), [-1, 0, 1, 2]);
        assert_eq!(domain[&0]["source_confirmed"], true);
        assert_eq!(domain[&1]["source_confirmed"], false);
    }

    #[test]
    fn elapsed_time_is_not_a_source_witness() {
        let domain = analyze(
            "
            if !builtin::task_completion_wait_for(&view, 10u32).await { return 0i64; }
            if !builtin::task_completion_is_ready(&view) { return 2i64; }",
        );
        assert_eq!(domain.keys().copied().collect::<Vec<_>>(), [-1, 0, 1]);
        assert_eq!(domain[&0]["source_confirmed"], false);
    }
}
