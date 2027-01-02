//! Source evidence for the nine selected Linux local-task operations.
//! This checks a projection of the embedded Rust syntax, not Rust semantics.
//! The mutex, poll/drop behavior and the rest of dispatch remain assumed.
use crate::{hash, validation, Result};
use quote::ToTokens;
use serde_json::{json, Value};
use std::{collections::BTreeMap, sync::OnceLock};
use syn::{Block, Expr, ImplItem, Item, Stmt, Type};

mod deferred;
mod entry;
mod handoff;
mod lifecycle;
mod settlement;
mod synchronization;

const RUNTIME: &str = include_str!("native_local_tasks.rs");
const PROFILE: &str = "llmlang.local-pair-protocol/v1";
fn reviewed_runtime() -> String {
    crate::reviewed_digest("VERILANG_REVIEW_LOCAL_TASK_RUNTIME")
}
const OPERATIONS: &[&str] = &[
    "task_yield",
    "task_cancel_new",
    "task_cancel",
    "task_completion",
    "task_completion_is_ready",
    "task_completion_wait",
    "task_completion_wait_for",
    "task_completion_wait_yield_for",
    "task_run_cancellable_pair_i64",
];
const HELPERS: &[&str] = &[
    "task_current_cancel_requested",
    "task_cancel_checkpoint",
    "wait_for_completion",
    "request_admitted_task_cancel",
    "cancellable_pair",
    "cancellable_pair_on",
    "drive_pair",
    "drive_pinned_on",
    "Computation.poll",
    "State.request_cancel",
    "State.dispatch_slot",
    "State.begin_cleanup",
    "State.cleanup_when_settled",
    "State.commit_dispatch",
    "State.settle",
    "Queue.next_on",
    "Queue.settle",
    "CompletionWait.poll",
    "CompletionWait.drop",
    "TaskDeadline.after",
    "TaskDeadline.arm",
    "TaskDeadline.drop",
    "TaskLocals.clear",
    "ExecutionGuard.enter",
];

fn invalid() -> crate::ServerError {
    validation("hosted completion protocol differs from the reviewed local-task source")
}

fn tokens(node: &impl ToTokens) -> String {
    node.to_token_stream().to_string()
}

// Select only immediate module functions and methods. A similarly named
// helper in the test module cannot supply missing production evidence.
fn extract(source: &str) -> Result<Value> {
    project(source, deferred::POLICY)
}

fn project(source: &str, policy: &str) -> Result<Value> {
    let file = syn::parse_file(source).map_err(|_| invalid())?;
    let wrappers = synchronization::wrappers(&file)?;
    let mut blocks = BTreeMap::new();
    let mut digests = BTreeMap::new();
    let mut support = BTreeMap::new();
    let mut extra = BTreeMap::new();
    let mut owners = BTreeMap::new();
    let mut add = |name: String, block: Block, syntax: String| -> Result<()> {
        if entry::LOCAL.contains(&name.as_str()) {
            if owners.insert(name.clone(), hash(&syntax)?).is_some() {
                return Err(invalid());
            }
            blocks.insert(name, block);
        } else if deferred::LOCAL.contains(&name.as_str()) {
            if extra.insert(name.clone(), hash(&syntax)?).is_some() {
                return Err(invalid());
            }
            blocks.insert(name, block);
        } else if handoff::SUPPORT.contains(&name.as_str()) {
            if support.insert(name.clone(), hash(&syntax)?).is_some() {
                return Err(invalid());
            }
            blocks.insert(name, block);
        } else if OPERATIONS.contains(&name.as_str()) || HELPERS.contains(&name.as_str()) {
            if blocks.insert(name.clone(), block).is_some() {
                return Err(invalid());
            }
            digests.insert(name, hash(&syntax)?);
        }
        Ok(())
    };
    for item in file.items {
        let Item::Mod(module) = item else { continue };
        if module.ident != "__llmlang_local_tasks" {
            continue;
        }
        for item in module.content.ok_or_else(invalid)?.1 {
            match item {
                Item::Fn(f) => {
                    let syntax = tokens(&f);
                    add(f.sig.ident.to_string(), *f.block, syntax)?;
                }
                Item::Impl(i) => {
                    let Type::Path(path) = &*i.self_ty else {
                        continue;
                    };
                    let owner = &path.path.segments.last().ok_or_else(invalid)?.ident;
                    for method in i.items {
                        if let ImplItem::Fn(f) = method {
                            let name = format!("{owner}.{}", f.sig.ident);
                            if entry::LOCAL.contains(&name.as_str()) {
                                if f.sig.ident == "drop" {
                                    if !matches!(&i.trait_, Some((None,p,_)) if p.is_ident("Drop"))
                                        || tokens(&path) != format!("{owner} < '_ >")
                                    {
                                        return Err(invalid());
                                    }
                                } else if i.trait_.is_some()
                                    || !path.path.is_ident(owner)
                                    || path.qself.is_some()
                                {
                                    return Err(invalid());
                                }
                            }
                            if (deferred::LOCAL.contains(&name.as_str())
                                || handoff::SUPPORT.contains(&name.as_str())
                                || (owner == "State" && HELPERS.contains(&name.as_str())))
                                && (i.trait_.is_some()
                                    || !path.path.is_ident(owner)
                                    || path.qself.is_some())
                            {
                                return Err(invalid());
                            }
                            // A method named drop in an inherent impl is not a
                            // destructor. The method digest alone omits this role.
                            if f.sig.ident == "drop"
                                && (owner == "CompletionWait" || owner == "TaskDeadline")
                                && !matches!(&i.trait_, Some((None, path, _)) if path.is_ident("Drop"))
                            {
                                return Err(invalid());
                            }
                            let syntax = tokens(&f);
                            add(name, f.block, syntax)?;
                        }
                    }
                }
                _ => {}
            }
        }
    }
    for name in OPERATIONS
        .iter()
        .chain(HELPERS)
        .chain(handoff::SUPPORT)
        .chain(deferred::LOCAL)
        .chain(entry::LOCAL)
    {
        if !blocks.contains_key(*name) {
            return Err(invalid());
        }
    }
    // The conditional frame obligations refer to these exact owners
    // and keys. A key may already have been removed by settlement or expiry.
    // Require a removal attempt with the original key, never a removal count.
    let wait_drop: Block = syn::parse_quote!({
        if let Some(registration) = self.registration {
            let removed = self.completion.queue.state.lock().unwrap().slots[self.completion.task]
                .completion_waiters
                .remove(&registration);
            drop(removed);
        }
    });
    let timer_drop: Block = syn::parse_quote!({
        if let Some(timer) = self.timer {
            self.queue
                .state
                .lock()
                .unwrap()
                .timers
                .remove(&(self.expires, timer));
        }
    });
    let retained: Block = syn::parse_quote!({ control.target.get().cloned() });
    if tokens(&blocks["CompletionWait.drop"]) != tokens(&wait_drop)
        || tokens(&blocks["TaskDeadline.drop"]) != tokens(&timer_drop)
        || tokens(&blocks["task_completion"]) != tokens(&retained)
    {
        return Err(invalid());
    }
    let driver = &blocks["drive_pinned_on"].stmts;
    let [.., Stmt::Expr(Expr::While(dispatch), _), Stmt::Expr(Expr::Path(result), None)] =
        driver.as_slice()
    else {
        return Err(invalid());
    };
    if !result.path.is_ident("results") {
        return Err(invalid());
    }
    let Some(Stmt::Expr(Expr::Match(outcome), _)) = dispatch.body.stmts.last() else {
        return Err(invalid());
    };
    let ready = outcome
        .arms
        .iter()
        .find(|arm| tokens(&arm.pat) == "Poll :: Ready (value)")
        .ok_or_else(invalid)?;
    let Expr::Block(body) = &*ready.body else {
        return Err(invalid());
    };
    let mut cleanup = Vec::new();
    for stmt in &body.block.stmts {
        match tokens(stmt).as_str() {
            "drop (task . take ()) ;" => cleanup.push("drop_frame"),
            "active . context . locals . clear () ;" => cleanup.push("clear_locals"),
            "drop (active) ;" => cleanup.push("leave_task"),
            "drop (context . take ()) ;" => cleanup.push("drop_context"),
            "results [interval . task] = value ;" => cleanup.push("store_result"),
            "queue . settle (interval , cpu_ns) ;" => cleanup.push("publish"),
            _ => {} // Remaining statements are covered by the reviewed AST digest.
        }
    }
    let mut priority = Vec::new();
    for stmt in &blocks["CompletionWait.poll"].stmts {
        if let Stmt::Expr(Expr::If(branch), _) = stmt {
            match (tokens(&branch.cond).as_str(), tokens(&branch.then_branch).as_str()) {
                ("state . slots [task] . execution == Execution :: Terminal", "{ return Poll :: Ready (true) ; }") => priority.push("ready"),
                ("self . deadline . as_ref () . is_some_and (| deadline | deadline . expires <= now ())", "{ return Poll :: Ready (false) ; }") => priority.push("timeout"),
                _ => {}
            }
        }
    }
    let mut checks = vec![];
    for stmt in &blocks["wait_for_completion"].stmts {
        let s = tokens(stmt);
        if s == "task_cancel_checkpoint () . await ;" {
            checks.push("checkpoint")
        } else if s.starts_with("let ready = poll_fn ") {
            checks.push("poll")
        } else if s == "drop (wait) ;" {
            checks.push("detach")
        }
    }
    Ok(
        json!({"synchronization":synchronization::regions(&blocks, wrappers), "source_hash":hash(&digests)?, "suspension":lifecycle::guards(&blocks,outcome)?, "settlement":settlement::derive(&blocks)?, "handoff":handoff::derive(&blocks, support)?, "entry":entry::derive(&blocks,owners,&dispatch.body,&body.block,policy)?, "deferred":deferred::derive(&blocks, extra, &body.block,policy)?, "functions":digests,
        "cleanup":cleanup,"priority":priority,"wait":checks}),
    )
}

// One slot starts live (0) or requested (1). A normal return wins a
// race with a request if it did not observe cancellation. From cleanup
// onwards parity distinguishes the normal and cancelled outcomes.
fn model(source: &Value) -> Result<Value> {
    settlement::check(&source["settlement"])?;
    handoff::check(&source["handoff"])?;
    deferred::check(&source["deferred"])?;
    entry::check(&source["entry"])?;
    let mut edges = vec![
        (0u8, "request", 1u8),
        (0, "return", 2),
        (1, "return", 2),
        (1, "cancel", 3),
    ];
    let cleanup = [
        "drop_frame",
        "clear_locals",
        "leave_task",
        "drop_context",
        "store_result",
        "publish",
    ];
    for (i, event) in source["cleanup"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .enumerate()
    {
        if cleanup.get(i).copied() != event.as_str() {
            return Err(invalid());
        }
        for parity in [0, 1] {
            let from = 2 + 2 * i as u8 + parity;
            edges.push((from, event.as_str().ok_or_else(invalid)?, from + 2));
        }
    }
    if source["cleanup"] != json!(cleanup)
        || source["wait"] != json!(["checkpoint", "poll", "detach", "checkpoint"])
    {
        return Err(invalid());
    }
    // Bit 0 is terminal readiness, bit 1 deadline expiration, bit 2
    // cancellation observed at a waiter checkpoint. Park is a recheck,
    // not an outcome. None of the observations takes the pair's results.
    let mut observations = vec![];
    for mask in 0..8 {
        let mut observation = "park";
        for event in source["priority"].as_array().ok_or_else(invalid)? {
            match event.as_str() {
                Some("ready") if mask & 1 != 0 => {
                    observation = "ready";
                    break;
                }
                Some("timeout") if mask & 2 != 0 => {
                    observation = "timeout";
                    break;
                }
                Some("timeout" | "ready") => {}
                _ => return Err(invalid()),
            }
        }
        observations.push(if mask & 4 != 0 { "cancel" } else { observation });
    }
    if observations
        != [
            "park", "ready", "timeout", "ready", "cancel", "cancel", "cancel", "cancel",
        ]
    {
        return Err(invalid());
    }
    // Reachability closure of two admitted slots. Polling and waking
    // stutter on this projection. There is no dispatch or progress bound.
    let mut seen = std::collections::BTreeSet::new();
    let mut todo = vec![([0u8; 2], false)];
    let mut transitions = 0;
    let mut pair_take = std::collections::BTreeSet::new();
    while let Some((slots, taken)) = todo.pop() {
        if !seen.insert((slots, taken)) {
            continue;
        }
        let settled = slots.iter().all(|&phase| phase >= 14);
        if taken && !settled {
            return Err(invalid());
        }
        if settled && !taken {
            pair_take.insert((slots, taken));
            todo.push((slots, true));
            transitions += 1;
        }
        for i in 0..2 {
            for &(before, _, after) in &edges {
                if before != slots[i] {
                    continue;
                }
                if taken || before >= 14 || (before >= 2 && after != before + 2) {
                    return Err(invalid());
                }
                let mut next = slots;
                next[i] = after;
                todo.push((next, false));
                transitions += 1;
            }
        }
    }
    if seen.len() != 16 * 16 + 4 {
        return Err(invalid());
    }
    Ok(
        json!({"synchronization":synchronization::compose(&source["synchronization"])?, "lifecycle":lifecycle::compose(source)?,"entry":source["entry"],"deferred":source["deferred"],"handoff":source["handoff"],"settlement":source["settlement"],"slot_edges":edges,"observations":observations,"terminal":[14,15],
        "reachable_pairs":seen.len(),"pair_edges":transitions,"pair_take_from":pair_take}),
    )
}

fn review(source: &str) -> Result<Value> {
    let syntax = extract(source)?;
    let machine = model(&syntax)?;
    if syntax["source_hash"] != reviewed_runtime()
        || hash(&syntax["deferred"]["methods"])? != deferred::reviewed_deferred()
        || hash(&syntax["entry"]["methods"])? != entry::reviewed_entry()
    {
        return Err(invalid());
    }
    Ok(json!({"profile":PROFILE,"syntax":syntax,"model":machine,
        "model_hash":hash(&(PROFILE,&machine))?,"implementation_status":"ASSUMED"}))
}

pub(super) fn evidence() -> Result<&'static Value> {
    static CHECK: OnceLock<Option<Value>> = OnceLock::new();
    CHECK
        .get_or_init(|| review(RUNTIME).ok())
        .as_ref()
        .ok_or_else(invalid)
}

pub(super) fn covers(primitive: &str) -> bool {
    primitive
        .strip_prefix("builtin__")
        .is_some_and(|name| OPERATIONS.contains(&name))
}

pub(super) fn binding(
    operation: crate::builtin::host_thread::Primitive,
    provider: &Value,
) -> Result<Value> {
    let protocol = evidence()?;
    let name = operation.name;
    let arity: usize = match name {
        "task_cancel_new" | "task_yield" => 0,
        "task_completion_wait_for" | "task_completion_wait_yield_for" => 2,
        "task_run_cancellable_pair_i64" => 4,
        _ => 1,
    };
    let arguments = (0..arity)
        .map(|i| -> Expr {
            let id = quote::format_ident!("arg{}", i);
            syn::parse_quote!(#id)
        })
        .collect::<syn::punctuated::Punctuated<Expr, syn::Token![,]>>();
    let entry = quote::format_ident!("{}", name);
    let expected: Expr = syn::parse_quote!(__llmlang_local_tasks::#entry(#arguments));
    if !OPERATIONS.contains(&name) || tokens(&operation.lower(&arguments)) != tokens(&expected) {
        return Err(invalid());
    }
    Ok(json!({"profile":PROFILE,"entry":name,"arity":arity,
        "function_hash":protocol["syntax"]["functions"][name],"source_hash":reviewed_runtime(),
        "model_hash":protocol["model_hash"],"implementation_status":"ASSUMED",
        "binding_hash":hash(&(PROFILE,reviewed_runtime(),&protocol["model_hash"],name,arity,
            &provider["target"],&provider["implementation_hash"],&provider["primitive_runtime_digest"],
            &provider["primitive_contract_hash"]))?}))
}

// Reconstruct the registered model and its context at the consumer, rather
// than accepting any strings in the provider's digest fields.
pub(super) fn selected(package: &crate::Package, id: &str, boundary: &Value) -> Result<Value> {
    let row = &package.tables["functions"][id];
    let name = crate::unified_source::primitive_name(row)?.ok_or_else(invalid)?;
    let operation =
        crate::builtin::host_thread::primitive(package, row, crate::native::LINUX_X86_64)?
            .ok_or_else(invalid)?;
    let runtime = crate::primitive_contracts::runtime_digest()?;
    let target = json!({"arch":"x86_64","os":"linux"});
    let contract = hash(&(
        "llmlang-host-thread-primitive/v1",
        &target,
        id,
        runtime,
        &package.manifest.language_version,
        &package.manifest.language_component_registry_digest,
        operation.evidence(),
    ))?;
    if !covers(name)
        || boundary["primitive"] != name
        || boundary["implementation_hash"] != id
        || boundary["status"] != "ASSUMED"
        || boundary["target"] != target
        || boundary["contract_hash"] != row["provided_contract_hash"]
        || boundary["primitive_contract"] != operation.evidence()
        || boundary["primitive_runtime_digest"] != runtime
        || boundary["primitive_contract_hash"] != format!("sha256:{contract}")
    {
        return Err(invalid());
    }
    binding(operation, boundary)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(from: &str, to: &str) -> String {
        let changed = RUNTIME.replacen(from, to, 1);
        assert_ne!(changed, RUNTIME);
        changed
    }

    #[test]
    fn queue_scope_rejects_lock_and_callback_changes() {
        for source in [
            edit("state.preparing_batch = false;","state.preparing_batch = true;"),
            edit(
                "drop(state);\n            drop(previous);",
                "drop(previous); drop(state);",
            ),
            edit("let waker = context.waker().clone();", ""),
            edit("waiter.wake();", "drop(waiter);"),
            edit("self.changed.wait(state).unwrap()", "state"),
            edit(
                "queue.state.lock().unwrap().request_cancel(target.task)",
                "Some(false)",
            ),
            edit(
                "before_handoff_commit(interval);",
                "drop(queue.state.lock().unwrap());",
            ),
            edit(
                "let job = receiver.lock().unwrap().recv();",
                "let guard = receiver.lock().unwrap(); let job = guard.recv();",
            ),
            edit("impl Wake for Registration", "impl Registration"),
            edit("state.preparing_batch = false;", "state.preparing_batch = true;"),
            edit(
                "if queue.state.lock().unwrap().finish_blocking(task, invocation, receipt)",
                "if false",
            ),
        ] {
            let projection = extract(&source).unwrap();
            assert!(synchronization::compose(&projection["synchronization"]).is_err());
        }
        let input = extract(RUNTIME).unwrap();
        assert_eq!(
            synchronization::compose(&input["synchronization"]).unwrap()["traces"]
                .as_array()
                .unwrap()
                .len(),
            12
        );
    }

    #[test]
    fn selected_source_and_finite_pair_closure() {
        let syntax = extract(RUNTIME).unwrap();
        let graph = model(&syntax).unwrap();
        assert_eq!(syntax["source_hash"], reviewed_runtime());
        assert_eq!(graph["reachable_pairs"], 260);
        assert_eq!(graph["pair_edges"], 516);
        assert_eq!(graph, evidence().unwrap()["model"]);
        assert_eq!(syntax["functions"].as_object().unwrap().len(), 33);
    }

    #[test]
    fn earlier_publication_or_missing_checkpoint_invalidates_projection() {
        let early = edit("queue.settle(interval, cpu_ns);", "").replacen(
            "drop(task.take());",
            "queue.settle(interval, cpu_ns); drop(task.take());",
            1,
        );
        let source = extract(&early).unwrap();
        assert_eq!(source["cleanup"][0], "publish");
        assert!(model(&source).is_err());
        let removed = edit("task_cancel_checkpoint().await;\n        ready", "ready");
        assert!(model(&extract(&removed).unwrap()).is_err());
        let mut source = extract(RUNTIME).unwrap();
        source["priority"] = json!(["timeout", "ready"]);
        assert!(model(&source).is_err());
    }

    #[test]
    fn capture_domains_require_the_reviewed_pair_attachment_and_order() {
        for changed in [
            edit("std::ptr::eq(first_control, second_control)", "false"),
            edit("second_control.target.get().is_some()", "false"),
            edit("[first_control, second_control].into_iter().enumerate()",
                 "[second_control, first_control].into_iter().enumerate()"),
            edit("queue: Arc::clone(&queue),\n                    task\n",
                 "queue: Arc::clone(&queue), task: 0\n"),
            edit("let queue = cancellable_pair(first_control, second_control)?;",
                 "let queue = cancellable_pair(second_control, first_control)?;"),
        ] {
            assert!(review(&changed).is_err());
        }
    }

    #[test]
    fn capture_settlement_requires_cold_drop_and_checkpoint_dispatch() {
        for changed in [
            edit("if control.requested.get() {\n                queue.state", "if false { queue.state"),
            edit("interval.cancel_requested && !resume_for_cleanup", "false"),
            edit("drop(task.take());", "std::mem::forget(task.take());"),
            edit("drop(task.take());", "drop(task.take()); drop(task.take());"),
            edit("mark_voluntary_yield();\n                context.waker()", "return Poll::Ready(()); context.waker()"),
            edit("task_cancel_checkpoint().await;\n        let mut wait", "let mut wait"),
            edit("results[interval.task] = value;", "results[interval.task] = None;"),
        ] {
            assert!(review(&changed).is_err());
        }
    }

    #[test]
    fn retained_views_require_actual_drop_impls_and_matching_keys() {
        for changed in [
            edit(
                "impl Drop for CompletionWait<'_>",
                "impl CompletionWait<'_>",
            ),
            edit("impl Drop for TaskDeadline", "impl TaskDeadline"),
            edit(".remove(&registration);", ".remove(&0);"),
            edit(
                ".remove(&(self.expires, timer));",
                ".remove(&(self.expires, 0));",
            ),
            edit("control.target.get().cloned()", "None"),
        ] {
            assert!(extract(&changed).is_err());
        }
    }

    #[test]
    fn lifecycle_rejects_early_exit_and_lost_suspension() {
        for source in [
            edit(
                "if pending_wake || (slot.cancel_requested",
                "if pending_wake && (slot.cancel_requested",
            ),
            edit(
                "DispatchEnd::Quantum => Execution::Runnable",
                "DispatchEnd::Quantum => Execution::Waiting",
            ),
            edit(
                "state.outstanding == 0 && !state.admission_open",
                "state.outstanding <= 1 && !state.admission_open",
            ),
            edit(
                "if slot.generation != interval.generation",
                "if slot.generation == interval.generation",
            ),
            edit(
                "queue.state.lock().unwrap().finish_pending(interval, end, None, cpu_ns);",
                "",
            ),
        ] {
            let input = extract(&source).unwrap();
            assert!(lifecycle::compose(&input).is_err());
        }
        let syntax = extract(RUNTIME).unwrap();
        let graph = lifecycle::compose(&syntax).unwrap();
        assert_eq!(graph["ordinary"]["states"].as_array().unwrap().len(), 141);
        assert_eq!(graph["heavy"]["states"].as_array().unwrap().len(), 79);
        assert_eq!(graph["products"]["shared"], json!([1073, 2450, 16]));
        for (index, replacement) in [(0, "clear"), (1, "take_frame"), (5, "sample"), (7, "hook")] {
            let mut input = syntax.clone();
            input["entry"]["steps"][index] = json!(replacement);
            assert!(lifecycle::compose(&input).is_err());
        }
        let mut leak = syntax;
        leak["deferred"]["grant"][0][5] = json!(false);
        assert!(lifecycle::compose(&leak).is_err());
    }

    #[test]
    fn grant_identity_and_destruction_before_digest_check() {
        let original = extract(RUNTIME).unwrap();
        assert_eq!(
            hash(&original["entry"]["methods"]).unwrap(),
            entry::reviewed_entry()
        );
        for source in [
            edit(
                "self.begin_dispatch(selected.ready_sequence as usize)",
                "self.begin_dispatch(0)",
            ),
            edit("policy_grant = Some(grant.id);", "policy_grant = None;"),
            edit(
                "self.heavy_lane.as_mut().unwrap().live += 1;",
                "self.heavy_lane.as_mut().unwrap().live += 2;",
            ),
            edit(
                "self.initialized.take().into_iter().rev()",
                "self.initialized.take().into_iter()",
            ),
            edit(
                "self.tearing_down.replace(true)",
                "self.tearing_down.replace(false)",
            ),
            edit("if first_panic.is_none() {", "if first_panic.is_some() {"),
            edit("|| drop(value)", "|| drop(&value)"),
            edit(
                "drop(task.take());",
                "drop(task.take()); drop(task.take());",
            ),
            edit("active.context.locals.clear();", ""),
            edit(
                "drop(active);\n                    drop(context.take());",
                "drop(context.take()); drop(active);",
            ),
            edit(
                "before_handoff_commit(interval);\n                    queue.settle",
                "queue.settle",
            ),
        ] {
            let syntax = extract(&source).unwrap();
            assert!(entry::check(&syntax["entry"]).is_err());
        }
        let conflict = deferred::POLICY.replace(
            "live.task == selected.task || live.worker == selected.worker",
            "live.task == selected.task && live.worker == selected.worker",
        );
        let mutated = project(RUNTIME, &conflict).unwrap();
        assert!(entry::check(&mutated["entry"]).is_err());
        for source in [
            edit("impl Drop for ActiveTask<'_>", "impl ActiveTask<'_>"),
            edit("impl Drop for LocalAccess<'_>", "impl LocalAccess<'_>"),
            edit("ACTIVE_TASK.set(self.previous);", "ACTIVE_TASK.set(None);"),
            edit(
                "ready_sequence: index as u64,",
                "ready_sequence: task as u64,",
            ),
            edit("self.initialized.borrow_mut().push(identity);", ""),
        ] {
            assert!(extract(&source).is_err());
        }
        assert!(project(
            RUNTIME,
            &deferred::POLICY.replace("self.live.insert(grant.id, grant);", "")
        )
        .is_err());
    }

    #[test]
    fn receipt_and_grant_mutations_before_digest_check() {
        let syntax = extract(RUNTIME).unwrap();
        assert_eq!(
            hash(&syntax["deferred"]["methods"]).unwrap(),
            deferred::reviewed_deferred()
        );
        for source in [
            edit(
                "call.invocation == invocation && call.receipt.is_none()",
                "call.receipt.is_none()",
            ),
            edit(
                "Poll::Ready(if slot.cancel_requested { None } else { receipt })",
                "Poll::Ready(receipt)",
            ),
            edit(
                "DispatchEnd::DeferredExit => Execution::Waiting",
                "DispatchEnd::DeferredExit => Execution::Runnable",
            ),
            edit(
                "pending_exit[interval.task].take()",
                "pending_exit[0].take()",
            ),
            edit(
                "pending_exit[interval.task] = Some(value);",
                "pending_exit[interval.task] = None;",
            ),
            edit(
                "measured.is_none_or(|(_, ns)| policy.settle(id, ns).is_err())",
                "measured.is_some_and(|(_, ns)| policy.settle(id, ns).is_err())",
            ),
        ] {
            let changed = extract(&source).unwrap();
            assert!(deferred::check(&changed["deferred"]).is_err());
        }
        let changed=deferred::POLICY.replace("group\n                .committed\n                .checked_add(measured_ns)\n                .ok_or(PolicyError::CounterOverflow)?","group.committed.wrapping_add(measured_ns)");
        assert_ne!(changed, deferred::POLICY);
        let projected = project(RUNTIME, &changed).unwrap();
        assert!(deferred::check(&projected["deferred"]).is_err());
        for source in [
            edit(
                "self.next_invocation.checked_add(1)?",
                "self.next_invocation.wrapping_add(1)",
            ),
            edit(
                "call.deliver_receipt = false;",
                "call.deliver_receipt = true;",
            ),
            edit(
                "self.runnable.push_back(interval.task);",
                "self.runnable.push_back(0);",
            ),
            edit(
                r#"policy.discard_after_handoff(id).expect("checked live grant");"#,
                "",
            ),
        ] {
            assert!(extract(&source).is_err())
        }
        for changed in [
            deferred::POLICY.replace(
                "measured_ns.saturating_sub(quantum)",
                "measured_ns.wrapping_sub(quantum)",
            ),
            deferred::POLICY.replace("self.live.remove(&id);", ""),
        ] {
            assert!(project(RUNTIME, &changed).is_err())
        }
    }

    #[test]
    fn permit_and_cancel_counterexamples_before_digest_check() {
        let original = extract(RUNTIME).unwrap();
        let handoff = &original["handoff"];
        handoff::check(handoff).unwrap();
        let altered = extract(&edit(
            "fn blocking_pending(&self)",
            "#[cfg(test)] fn blocking_pending(&self)",
        ))
        .unwrap();
        assert_eq!(altered["source_hash"], reviewed_runtime());
        assert!(handoff::check(&altered["handoff"]).is_err());
        for changed in [
            edit("lane.live -= 1;", "lane.live -= 2;"),
            edit("finish >= permit.last_cpu", "finish > permit.last_cpu"),
            edit("(finish, finish - start)", "(finish, finish)"),
            edit(
                "lane.charged_cpu_ns += u128::from(ns);",
                "lane.charged_cpu_ns += u128::from(ns); lane.charged_cpu_ns += u128::from(ns);",
            ),
            edit(
                "self.last_heavy_cpu_finish.insert(interval.worker, finish);",
                "",
            ),
            edit(
                "slot.cancel_requested || slot.execution == Execution::Terminal",
                "slot.cancel_requested",
            ),
            edit(
                "slot.execution == Execution::Waiting && !slot.blocking_pending()",
                "slot.execution == Execution::Waiting",
            ),
            edit(
                "if slot.blocking_pending() {",
                "if !slot.blocking_pending() {",
            ),
            edit("slot.blocking = None;", "self.begin_cleanup(interval);"),
        ] {
            let projection = extract(&changed).unwrap();
            assert_ne!(&projection["handoff"], handoff);
            assert!(handoff::check(&projection["handoff"]).is_err());
        }
        for changed in [
            edit("call.receipt.is_none()", "call.receipt.is_some()"),
            edit("slot.permit.take() {", "slot.permit.as_ref() {"),
            edit(
                "self.finish_pending(interval, DispatchEnd::DeferredExit, None, None);",
                "",
            ),
            edit(
                "self.running_slot(interval).execution = Execution::Cleaning;",
                "self.running_slot(interval).execution = Execution::Terminal;",
            ),
            edit(
                "self.last_heavy_cpu_finish.insert(interval.worker, finish);",
                "self.last_heavy_cpu_finish.insert(Worker::Source, finish);",
            ),
        ] {
            assert!(extract(&changed).is_err());
        }
    }

    #[test]
    fn terminal_dispatch_counterexamples_before_digest_check() {
        let original = extract(RUNTIME).unwrap();
        let table = &original["settlement"];
        settlement::check(table).unwrap();
        for changed in [
            edit("interval.generation && slot.worker", "interval.generation || slot.worker"),
            edit("(DispatchEnd::Terminal, Execution::Cleaning) => false", "(DispatchEnd::Terminal, Execution::Terminal) => false"),
            edit("(DispatchEnd::Terminal, _) => return None", "(DispatchEnd::Terminal, _) => false"),
            edit("waiters = std::mem::take(&mut slot.completion_waiters);", ""),
            edit("waiters = std::mem::take(&mut slot.completion_waiters);", "waiters = std::mem::take(&mut slot.completion_waiters); waiters = std::mem::take(&mut slot.completion_waiters);"),
            edit("slot.completion_waiters);\n                    Execution::Terminal", "slot.completion_waiters);\n                    Execution::Waiting"),
            edit("self.outstanding -= 1;", "self.outstanding -= 2;"),
            edit("Some(waiters)", "Some(BTreeMap::new())"),
        ] {
            let extracted = extract(&changed).unwrap();
            assert_ne!(&extracted["settlement"],table);
            assert!(settlement::check(&extracted["settlement"]).is_err());
        }
        for changed in [
            edit("impl State {", "impl Other for State {"),
            edit(
                "slot.execution = next;",
                "slot.execution = next; slot.cancel_requested = true;",
            ),
            edit(
                "if let Some(permit) = slot.permit.take() {",
                "if let Some(permit) = slot.permit.take() { } else {",
            ),
            edit(
                "DispatchEnd::Terminal, None, cpu_ns)",
                "DispatchEnd::Wait, None, cpu_ns)",
            ),
        ] {
            assert!(extract(&changed).is_err());
        }
    }

    #[test]
    fn changing_one_locked_read_or_outcome_invalidates_review() {
        for changed in [
            edit("deadline.expires <= now()", "deadline.expires < now()"),
            edit(
                "slot.execution = next;",
                "slot.execution = Execution::Terminal;",
            ),
            edit(
                "TaskPairOutcomeI64 { first, second }",
                "TaskPairOutcomeI64 { first: second, second }",
            ),
            edit(
                "Some(true) => std::future::pending().await",
                "Some(true) => true",
            ),
        ] {
            assert!(review(&changed).is_err());
        }
    }
}
