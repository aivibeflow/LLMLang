//! Normal-return contracts for the checked hosted task and pair AST.
//! The abstraction ranges over observations, not scheduler traces. Every
//! possible interleaving can advance the peer between operations. Readiness
//! is monotone, but carries no information about the peer's result.
use crate::{hosted, native, primitive_contracts::Boundaries, validation, Package, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;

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
    let initial: &[Peer] = if body["parameters"] == json!([]) {
        &[NoParameter]
    } else {
        &[Detached, PreCancelled, Pending, Requested, Terminal]
    };
    task_from(body, initial, before_terminal)
}

fn task_from(body: &Value, initial: &[Peer], before_terminal: bool) -> Result<Returns> {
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
                if before_terminal && peer == Terminal {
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
                        if step["operation"] == "builtin.task_completion_wait"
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
                    Some("await") if step["operation"] == "builtin.task_yield" => {
                        trace.events.push("yield");
                        if peer != Terminal && peer != NoParameter {
                            trace.concrete = false;
                        }
                    }
                    Some("if_return") => {
                        let (condition, inverted) = guard(&step["condition"]);
                        let observed = match condition["operation"].as_str() {
                            Some("builtin.task_cancel") => {
                                target = match peer {
                                    Detached => PreCancelled,
                                    Pending => Requested,
                                    _ => peer,
                                };
                                trace.events.push(if target != peer {
                                    "request_accepted"
                                } else {
                                    "request_declined"
                                });
                                target != peer
                            }
                            Some("builtin.task_completion_is_ready") if peer.admitted() => {
                                trace.events.push(if peer == Terminal {
                                    "acquire_terminal"
                                } else {
                                    "pending"
                                });
                                peer == Terminal
                            }
                            Some(
                                "builtin.task_completion_wait_for"
                                | "builtin.task_completion_wait_yield_for",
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
    if !states.is_empty() || (!before_terminal && returns.is_empty()) {
        return Err(bad());
    }
    Ok(returns)
}

struct Summary {
    normal: Returns,
    before_terminal: Returns,
    retained: Option<Returns>,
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
    for pair in ownership::pairs(body)? {
        let branch = pair.branch;
        let fresh = pair.controls[0] != pair.controls[1]
            && pair.controls.iter().all(|c| !settled.contains_key(c));
        let mut possible = true;
        let mut requires_other = [false; 2];
        let mut slots = vec![];
        for (i, work) in pair.workers.iter().enumerate() {
            let results = workers.get(work.operation).ok_or_else(bad)?;
            let previous = work.control.and_then(|c| settled.get(&c).copied());
            let normal = if previous.is_some() {
                results.retained.as_ref().ok_or_else(bad)?
            } else {
                &results.normal
            };
            if let Some(expected) = branch["pattern"][i].as_i64() {
                possible &= normal.contains_key(&expected);
                if let Some(peer) = work.control {
                    requires_other[i] = peer == pair.controls[1 - i]
                        && !results.before_terminal.contains_key(&expected);
                    if peer == pair.controls[i] && !results.before_terminal.contains_key(&expected)
                    {
                        possible = false;
                    }
                }
            }
            slots.push(
                json!({"token":work.origin,"moves":work.bindings,"worker":work.operation,
                "control":pair.controls[i],"capture":work.control,"retained_from":previous}),
            );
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
        let binding = catalog.get(name).ok_or_else(bad)?;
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
            retained: if worker_body["parameters"] == json!(["TaskCancelRef"]) {
                Some(task_from(worker_body, &[Terminal], false)?)
            } else {
                None
            },
        };
        selected.insert(
            name.clone(),
            json!({"implementation_hash":id,"interface":binding.pin,
            "body_hash":worker["body_hash"],"provided_contract_hash":worker["provided_contract_hash"],
            "ownership":ownership::task(worker_body)?,
            "retained_terminal_results":domain.retained.as_ref().map(|r| r.keys().collect::<Vec<_>>()),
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
        assumptions.push(json!({"primitive":name,"implementation_hash":id,"contract_hash":boundary["primitive_contract_hash"],
            "protocol":binding,"calls":calls,"runtime_digest":boundary["primitive_runtime_digest"]}));
    }
    let mut proof = check.clone();
    proof["implementation_hash"] = json!(implementation);
    proof["target"] = json!({"arch":"x86_64","os":"linux"});
    proof["completion"] = json!({"body_hash":row["body_hash"],"mode":body["mode"],"result_type":body["result"],"workers":selected,
        "ownership_profile":"llmlang.hosted-local-ownership/v1","ownership":ownership,"domain":returns,"result_access":if body["mode"]=="driver"{"settled_pair"}else{"readiness_only"},
        "cancelled_waiter_returns_value":false,"progress_assumed":false});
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
