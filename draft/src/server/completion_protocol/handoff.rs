//! Local branches immediately before and inside terminal dispatch.
//! No test transfer, policy grant, actual wake, clock or progress premise.
use super::{invalid, settlement::STATES, tokens};
use crate::Result;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use syn::{Block, Expr, Stmt};

pub(super) const SUPPORT: &[&str] = &[
    "Slot.blocking_pending",
    "State.running_dispatch",
    "State.running_slot",
];

fn branch(stmt: &Stmt) -> Result<&syn::ExprIf> {
    match stmt {
        Stmt::Expr(Expr::If(test), _) => Ok(test),
        _ => Err(invalid()),
    }
}

// The enclosing settlement checker fixes the position of permit.take()
// after publication and before the outstanding decrement. Specialize the
// guarded policy arm to no grant, even when compiled with policy support.
fn permit(body: &Block) -> Result<Value> {
    let [_, release, measure, policy, charge] = body.stmts.as_slice() else {
        return Err(invalid());
    };
    let policy = &branch(policy)?.then_branch;
    let charge = &branch(charge)?.then_branch;
    let shape: Block = syn::parse_quote!({
        let lane = self.heavy_lane.as_mut().unwrap();
        #release
        #measure
        #[cfg(any(llmlang_heavy_policy_probe, llmlang_pinned_heavy_policy))]
        if let Some(id) = permit.policy_grant #policy
        if let Some((finish, ns)) = measured #charge else {
            lane.clock_failed = true;
        }
    });
    if tokens(body) != tokens(&shape) {
        return Err(invalid());
    }
    let live = match tokens(release).as_str() {
        "lane . live -= 1 ;" => 1,
        "lane . live -= 2 ;" => 2,
        _ => return Err(invalid()),
    };
    let mut measurement = None;
    for (condition, predicate) in [
        ("ge", syn::parse_quote!(finish >= permit.last_cpu)),
        ("gt", syn::parse_quote!(finish > permit.last_cpu)),
    ] as [(&str, Expr); 2]
    {
        for (delta, amount) in [
            ("elapsed", syn::parse_quote!(finish - start)),
            ("absolute", syn::parse_quote!(finish)),
        ] as [(&str, Expr); 2]
        {
            let expected: Stmt = syn::parse_quote!(let measured = permit.cpu_start.zip(cpu_ns)
                .filter(|&(_, finish)| #predicate)
                .map(|(start, finish)| (finish, #amount)););
            if tokens(measure) == tokens(&expected) {
                measurement = Some((condition, delta));
            }
        }
    }
    let (guard, delta) = measurement.ok_or_else(invalid)?;
    let mut updates = vec![];
    for action in &charge.stmts {
        updates.push(match tokens(action).as_str() {
            "self . last_heavy_cpu_finish . insert (interval . worker , finish) ;" => {
                "record_finish"
            }
            "lane . charged_cpu_ns += u128 :: from (ns) ;" => "add_charge",
            _ => return Err(invalid()),
        })
    }
    Ok(
        json!({"live_decrement":live,"sample_guard":guard,"delta":delta,"measured":updates,"missing_or_regressed":["clock_failed"]}),
    )
}

fn cancellation(body: &Block) -> Result<Vec<Value>> {
    let [_, reject, test, _, enqueue, _] = body.stmts.as_slice() else {
        return Err(invalid());
    };
    let reject = &branch(reject)?.cond;
    let test = &branch(test)?.then_branch;
    let enqueue = &branch(enqueue)?.cond;
    let shape: Block = syn::parse_quote!({
        let slot = &mut self.slots[task];
        if #reject {return None;}
        #[cfg(test)]
        if let Some(destination) = &slot.transferred_to #test
        slot.cancel_requested = true;
        if #enqueue {
            slot.execution = Execution::Runnable;
            self.runnable.push_back(task);
            return Some(true);
        }
        Some(false)
    });
    if tokens(&shape) != tokens(body) {
        return Err(invalid());
    }
    let terminal_guard = match tokens(reject).as_str() {
        "slot . cancel_requested || slot . execution == Execution :: Terminal" => true,
        "slot . cancel_requested" => false,
        _ => return Err(invalid()),
    };
    let blocking_guard = match tokens(enqueue).as_str() {
        "slot . execution == Execution :: Waiting && ! slot . blocking_pending ()" => true,
        "slot . execution == Execution :: Waiting" => false,
        _ => return Err(invalid()),
    };
    let mut rows = vec![];
    for state in STATES {
        for requested in [false, true] {
            for pending in [false, true] {
                let response = if requested || (terminal_guard && state == "Terminal") {
                    None
                } else {
                    Some(state == "Waiting" && !(blocking_guard && pending))
                };
                rows.push(json!([state, requested, pending, response]));
            }
        }
    }
    Ok(rows)
}

pub(super) fn derive(
    blocks: &BTreeMap<String, Block>,
    support: BTreeMap<String, String>,
) -> Result<Value> {
    let required: [(&str, Block); 4] = [
        (
            "Slot.blocking_pending",
            syn::parse_quote!({
                self.blocking
                    .as_ref()
                    .is_some_and(|call| call.receipt.is_none())
            }),
        ),
        (
            "State.running_dispatch",
            syn::parse_quote!({
                self.dispatch_slot(interval)
                    .filter(|slot| matches!(slot.execution, Execution::Running { .. }))
            }),
        ),
        (
            "State.running_slot",
            syn::parse_quote!({
                self.running_dispatch(interval)
                    .expect("current running dispatch")
            }),
        ),
        (
            "State.begin_cleanup",
            syn::parse_quote!({
                self.running_slot(interval).execution = Execution::Cleaning;
            }),
        ),
    ];
    for (name, expected) in required {
        if tokens(&blocks[name]) != tokens(&expected) {
            return Err(invalid());
        }
    }
    // Stop the pending case at entry to finish_pending. No external
    // blocking operation is assumed to deliver a receipt.
    let body = &blocks["State.cleanup_when_settled"];
    let [_, test, first, second, _] = body.stmts.as_slice() else {
        return Err(invalid());
    };
    let cond = &branch(test)?.cond;
    let shape: Block = syn::parse_quote!({
        let slot = self.running_slot(interval);
        if #cond {
            self.finish_pending(interval, DispatchEnd::DeferredExit, None, None);
            return false;
        }
        #first
        #second
        true
    });
    if tokens(body) != tokens(&shape) {
        return Err(invalid());
    }
    let mut ready = vec![];
    for step in [first, second] {
        ready.push(match tokens(step).as_str() {
            "slot . blocking = None ;" => "clear_blocking",
            "self . begin_cleanup (interval) ;" => "cleaning",
            _ => return Err(invalid()),
        });
    }
    let defer = match tokens(cond).as_str() {
        "slot . blocking_pending ()" => true,
        "! slot . blocking_pending ()" => false,
        _ => return Err(invalid()),
    };
    let commit = &blocks["State.commit_dispatch"].stmts;
    let held = permit(&branch(commit.get(7).ok_or_else(invalid)?)?.then_branch)?;
    Ok(
        json!({"profile":"llmlang.local-handoff/v1","support":support,
        "permit":held,"cancel":cancellation(&blocks["State.request_cancel"])?,
        "defer_if_pending":defer, "ready":ready}),
    )
}

pub(super) fn check(model: &Value) -> Result<()> {
    // The three additional helper signatures and attributes are outside
    // the original reviewed 33-function digest. Bind them independently.
    if crate::hash(&model["support"])?
        != "944055ba4b3ad5cc7b3fe03404e82f5364e03b6e1712dc1ef18d171167ec9b48"
    {
        return Err(invalid());
    }
    if model["permit"]
        != json!({"live_decrement":1,"sample_guard":"ge","delta":"elapsed",
        "measured":["record_finish","add_charge"],"missing_or_regressed":["clock_failed"]})
        || model["defer_if_pending"] != true
        || model["ready"] != json!(["clear_blocking", "cleaning"])
    {
        return Err(invalid());
    }
    let rows = model["cancel"].as_array().ok_or_else(invalid)?;
    if rows.len() != STATES.len() * 4 {
        return Err(invalid());
    }
    for (i, row) in rows.iter().enumerate() {
        let state = STATES[i / 4];
        let requested = i & 2 != 0;
        let pending = i & 1 != 0;
        let response = match (state, requested, pending) {
            ("Terminal", _, _) | (_, true, _) => None,
            ("Waiting", false, false) => Some(true),
            _ => Some(false),
        };
        if row != &json!([state, requested, pending, response]) {
            return Err(invalid());
        }
    }
    Ok(())
}
