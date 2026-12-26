//! A terminating specialization of State::commit_dispatch to the call in
//! State::settle. Permit effects are checked in handoff. The output is an
//! ordered effect trace, independently checked against the slot relation.
use super::{invalid, tokens};
use crate::Result;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use syn::{Block, Expr, ExprMatch, Stmt};

pub(super) const STATES: [&str; 6] = [
    "Runnable",
    "Running(false)",
    "Running(true)",
    "Waiting",
    "Cleaning",
    "Terminal",
];
const PROFILE: &str = "llmlang.terminal-dispatch/v1";

fn init(stmt: &Stmt) -> Result<&ExprMatch> {
    let Stmt::Local(local) = stmt else {
        return Err(invalid());
    };
    let Expr::Match(m) = &*local.init.as_ref().ok_or_else(invalid)?.expr else {
        return Err(invalid());
    };
    Ok(m)
}

// The enclosing expressions and all unconditionally executed statements
// must be accounted for, including the '?' rejection before the first write.
// Ignore bodies only under conditions known false in this specialization.
fn conditional(stmt: &Stmt) -> Result<&Block> {
    let Stmt::Expr(Expr::If(branch), _) = stmt else {
        return Err(invalid());
    };
    Ok(&branch.then_branch)
}

fn accepts(m: &ExprMatch, execution: &str) -> Result<bool> {
    for arm in &m.arms {
        if !arm.attrs.is_empty() || arm.guard.is_some() {
            return Err(invalid());
        }
        let applies = match tokens(&arm.pat).as_str() {
            "(DispatchEnd :: Terminal , Execution :: Cleaning)" => execution == "Cleaning",
            "(DispatchEnd :: Terminal , Execution :: Terminal)" => execution == "Terminal",
            "(DispatchEnd :: Terminal , Execution :: Waiting)" => execution == "Waiting",
            "(DispatchEnd :: Terminal , _)" | "_" => true,
            "(_ , Execution :: Running { pending_wake })" => execution.starts_with("Running("),
            _ => return Err(invalid()),
        };
        if applies {
            return match tokens(&arm.body).as_str() {
                "return None" => Ok(false),
                "false" | "true" | "pending_wake" => Ok(true),
                _ => Err(invalid()),
            };
        }
    }
    Err(invalid())
}

fn terminal_effects(
    next: &ExprMatch,
    accounting: &Stmt,
    result: &Stmt,
) -> Result<Vec<&'static str>> {
    // Require the terminal arm first, without a guard. The other arms
    // cannot execute for this caller, even if their order changes.
    let first = next.arms.first().ok_or_else(invalid)?;
    if !first.attrs.is_empty()
        || first.guard.is_some()
        || tokens(&first.pat) != "DispatchEnd :: Terminal"
    {
        return Err(invalid());
    }
    let Expr::Block(body) = &*first.body else {
        return Err(invalid());
    };
    if body.label.is_some() || !body.attrs.is_empty() {
        return Err(invalid());
    }
    let (state, actions) = body.block.stmts.split_last().ok_or_else(invalid)?;
    let mut trace = vec![];
    for action in actions {
        match tokens(action).as_str() {
            "waiters = std :: mem :: take (& mut slot . completion_waiters) ;" => {
                trace.push("take_all")
            }
            "waiters = BTreeMap :: new () ;" => trace.push("discard_waiters"),
            _ => return Err(invalid()),
        }
    }
    let terminal = match tokens(state).as_str() {
        "Execution :: Terminal" => true,
        "Execution :: Waiting" => false,
        _ => return Err(invalid()),
    };
    trace.push(if terminal { "terminal" } else { "waiting" });
    let Stmt::Expr(Expr::If(first), _) = accounting else {
        return Err(invalid());
    };
    let Some((_, second)) = &first.else_branch else {
        return Err(invalid());
    };
    let Expr::If(second) = &**second else {
        return Err(invalid());
    };
    let decrement = &second.then_branch;
    let expected: Stmt = syn::parse_quote!(if next == Execution::Runnable {
        self.runnable.push_back(interval.task);
    } else if next == Execution::Terminal #decrement);
    if tokens(accounting) != tokens(&expected) {
        return Err(invalid());
    }
    if terminal {
        for stmt in &decrement.stmts {
            match tokens(stmt).as_str() {
                "self . outstanding -= 1 ;" => trace.push("decrement"),
                "self . outstanding -= 2 ;" => trace.push("decrement_two"),
                _ => return Err(invalid()),
            }
        }
    }
    trace.push(match tokens(result).as_str() {
        "Some (waiters)" => "return_waiters",
        "Some (BTreeMap :: new ())" => "return_empty",
        "None" => "reject",
        _ => return Err(invalid()),
    });
    Ok(trace)
}

pub(super) fn derive(blocks: &BTreeMap<String, Block>) -> Result<Value> {
    let settle: Block = syn::parse_quote!({
        self.commit_dispatch(interval, DispatchEnd::Terminal, None, cpu_ns)
            .expect("current terminal dispatch")
    });
    // Preserve the block around the predicate in the selected source.
    let lookup = |predicate: Expr| -> Block {
        let body: Block = syn::parse_quote!({ #predicate });
        syn::parse_quote!({ self.slots.get_mut(interval.task).filter(|slot| #body) })
    };
    let actual = tokens(&blocks["State.dispatch_slot"]);
    let both = lookup(syn::parse_quote!(
        slot.generation == interval.generation && slot.worker == interval.worker
    ));
    let either = lookup(syn::parse_quote!(
        slot.generation == interval.generation || slot.worker == interval.worker
    ));
    if tokens(&blocks["State.settle"]) != tokens(&settle)
        || (actual != tokens(&both) && actual != tokens(&either))
    {
        return Err(invalid());
    }
    let conjunction = actual == tokens(&both);
    let body = &blocks["State.commit_dispatch"];
    let [_, guard, _, _, next, movement, _, permit, accounting, result] = body.stmts.as_slice()
    else {
        return Err(invalid());
    };
    let (guard, next) = (init(guard)?, init(next)?);
    let (movement, permit) = (conditional(movement)?, conditional(permit)?);
    let shape: Block = syn::parse_quote!({
        let slot = self.dispatch_slot(interval)?;
        let pending_wake = #guard;
        match end {
            DispatchEnd::Quantum if !slot.permit.is_some_and(|permit| permit.pause_requested) => {
                return None;
            }
            DispatchEnd::DeferredExit if !slot.blocking_pending() => return None,
            _ => {}
        }
        let mut waiters = BTreeMap::new();
        let next = #next;
        if let Some(worker) = move_to #movement
        slot.execution = next;
        if let Some(permit) = slot.permit.take() #permit
        #accounting
        #result
    });
    if tokens(body) != tokens(&shape)
        || !guard.attrs.is_empty()
        || !next.attrs.is_empty()
        || tokens(&guard.expr) != "(end , slot . execution)"
        || tokens(&next.expr) != "end"
    {
        return Err(invalid());
    }
    let success = terminal_effects(next, accounting, result)?;
    let mut rows = Vec::new();
    for execution in STATES {
        let admitted = accepts(guard, execution)?;
        for mask in 0..8 {
            // get_mut succeeds, same generation, same worker.
            let current = if conjunction {
                mask & 6 == 6
            } else {
                mask & 6 != 0
            };
            let effects = if mask & 1 != 0 && current && admitted {
                success.as_slice()
            } else {
                &["reject"]
            };
            rows.push(json!([execution, mask, effects]));
        }
    }
    Ok(json!({"profile":PROFILE,"rows":rows}))
}

// A rejection must have an empty write set. Success transfers the old
// map (even if empty), leaving a fresh empty map and no runnable enqueue.
// At least one outstanding task is a precondition of successful settlement.
pub(super) fn check(table: &Value) -> Result<()> {
    let rows = table["rows"].as_array().ok_or_else(invalid)?;
    if table["profile"] != PROFILE || rows.len() != 8 * STATES.len() {
        return Err(invalid());
    }
    for (i, row) in rows.iter().enumerate() {
        let expected = if STATES[i / 8] == "Cleaning" && i % 8 == 7 {
            json!(["take_all", "terminal", "decrement", "return_waiters"])
        } else {
            json!(["reject"])
        };
        if row != &json!([STATES[i / 8], i % 8, expected]) {
            return Err(invalid());
        }
    }
    Ok(())
}
