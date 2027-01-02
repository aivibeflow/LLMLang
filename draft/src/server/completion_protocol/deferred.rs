//! Conditional local effects. Heavy policy grants and ordinary blocking
//! invocations are disjoint. No scheduling or external completion premise.
use super::{invalid, tokens};
use crate::{hash, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use syn::{Block, Expr, ImplItem, Item, Stmt, Type};

pub(super) const LOCAL: &[&str] = &[
    "Slot.interval",
    "State.wake",
    "State.finish_pending",
    "State.start_blocking",
    "State.finish_blocking",
    "State.discard_blocking_receipt",
    "State.blocking_receipt",
];
pub(super) const POLICY: &str = include_str!("../heavy_policy.rs");
pub(super) fn reviewed_deferred() -> String {
    crate::reviewed_digest("VERILANG_REVIEW_LOCAL_TASK_DEFERRED")
}
type Methods = BTreeMap<String, String>;

fn test(stmt: &Stmt) -> Result<&syn::ExprIf> {
    match stmt {
        Stmt::Expr(Expr::If(branch), _) => Ok(branch),
        _ => Err(invalid()),
    }
}
fn initializer(stmt: &Stmt) -> Result<&Expr> {
    let Stmt::Local(local) = stmt else {
        return Err(invalid());
    };
    Ok(&local.init.as_ref().ok_or_else(invalid)?.expr)
}

// The exact method digest also covers signatures and statements outside
// these projections. The relation is checked separately before that pin.
fn policy(source: &str, methods: &mut Methods, commit: &Block) -> Result<Value> {
    let mut blocks = BTreeMap::new();
    for item in syn::parse_file(source).map_err(|_| invalid())?.items {
        let Item::Impl(i) = item else { continue };
        let Type::Path(owner) = *i.self_ty else {
            continue;
        };
        for method in i.items {
            let ImplItem::Fn(f) = method else { continue };
            let name = format!("{}.{}", tokens(&owner), f.sig.ident);
            if !matches!(
                name.as_str(),
                "HeavyPolicy.settle" | "HeavyPolicy.discard_after_handoff" | "Policy.quantum"
            ) {
                continue;
            }
            if i.trait_.is_some() || methods.insert(name.clone(), hash(&tokens(&f))?).is_some() {
                return Err(invalid());
            }
            blocks.insert(name, f.block);
        }
    }
    let [lookup, update, remove, charge] = blocks
        .get("HeavyPolicy.settle")
        .ok_or_else(invalid)?
        .stmts
        .as_slice()
    else {
        return Err(invalid());
    };
    let [group, addition] = test(update)?.then_branch.stmts.as_slice() else {
        return Err(invalid());
    };
    let discard: Block = syn::parse_quote!({
        self.live
            .remove(&id)
            .map(|_| ())
            .ok_or(PolicyError::UnknownGrant)
    });
    let quantum: Block = syn::parse_quote!({
        match self {
            Self::Fifo => None,
            Self::Uniform(value) | Self::FairShare(value) => Some(value.get()),
        }
    });
    if tokens(blocks.get("Policy.quantum").ok_or_else(invalid)?) != tokens(&quantum)
        || tokens(blocks.get("HeavyPolicy.discard_after_handoff").ok_or_else(invalid)?) != tokens(&discard)
        || tokens(lookup) != "let grant = self . live . get (& id) . ok_or (PolicyError :: UnknownGrant) ? ;"
        || tokens(&test(update)?.cond) != "let Some (fair) = & mut self . fair_share"
        || tokens(group) != "let group = fair . groups . get_mut (& grant . group) . expect (\"registered live group\") ;"
        || tokens(remove) != "self . live . remove (& id) ;" {
        return Err(invalid())
    }
    let checked = match tokens(addition).as_str(){
        "group . committed = group . committed . checked_add (measured_ns) . ok_or (PolicyError :: CounterOverflow) ? ;" => true,
        "group . committed = group . committed . wrapping_add (measured_ns) ;" => false,
        _ => return Err(invalid()),
    };
    let expected: Expr = syn::parse_quote!(Ok(CpuCharge {
        measured_ns,
        overrun_ns: self
            .policy
            .quantum()
            .map(|quantum| measured_ns.saturating_sub(quantum)),
    }));
    if tokens(charge) != tokens(&expected) {
        return Err(invalid());
    }
    let held = &test(commit.stmts.get(7).ok_or_else(invalid)?)?.then_branch;
    let arm = test(held.stmts.get(3).ok_or_else(invalid)?)?;
    let [owner, handle] = arm.then_branch.stmts.as_slice() else {
        return Err(invalid());
    };
    let handle = test(handle)?;
    let failure: Block = syn::parse_quote!({
        policy
            .discard_after_handoff(id)
            .expect("checked live grant");
        lane.clock_failed = true;
    });
    if tokens(owner) != "let policy = lane . policy . as_mut () . expect (\"policy grant owner\") ;"
        || handle.else_branch.is_some()
        || tokens(&handle.then_branch) != tokens(&failure)
    {
        return Err(invalid());
    }
    let discard_missing = match tokens(&handle.cond).as_str() {
        "measured . is_none_or (| (_ , ns) | policy . settle (id , ns) . is_err ())" => true,
        "measured . is_some_and (| (_ , ns) | policy . settle (id , ns) . is_err ())" => false,
        _ => return Err(invalid()),
    };
    // On overflow '?' returns before either the assignment or removal.
    // The outer handoff then consumes that same live id via discard.
    let mut rows = vec![];
    for (fair, sampled, overflow) in [
        (false, false, false),
        (false, true, false),
        (true, false, false),
        (true, true, false),
        (true, true, true),
    ] {
        let error = overflow && checked;
        let discard = if sampled { error } else { discard_missing };
        rows.push(json!([
            fair,
            sampled,
            overflow,
            if !sampled {
                "skip"
            } else if error {
                "overflow"
            } else {
                "settle"
            },
            sampled && fair && !error,
            discard
        ]));
    }
    Ok(json!({"grant":rows,"overrun":"saturating_sub"}))
}

fn deferred(commit: &Block, ready: &Block, pending: &Block, driver: &Block) -> Result<()> {
    // The outer Some preserves even a cancelled outcome (Some(None)).
    // A subsequent dispatch takes it before the cancel and poll branches.
    let [.., init, Stmt::Expr(Expr::While(dispatch), _), _] = driver.stmts.as_slice() else {
        return Err(invalid());
    };
    let [.., poll, Stmt::Expr(Expr::Match(outcome), _)] = dispatch.body.stmts.as_slice() else {
        return Err(invalid());
    };
    let Expr::If(resume) = initializer(poll)? else {
        return Err(invalid());
    };
    let matched = outcome.arms.first().ok_or_else(invalid)?;
    if tokens(init) != "let mut pending_exit = [None ; N] ;"
        || tokens(&resume.cond) != "let Some (value) = pending_exit [interval . task] . take ()"
        || tokens(&resume.then_branch) != "{ Poll :: Ready (value) }"
        || tokens(&outcome.expr) != "outcome"
        || matched.guard.is_some()
        || tokens(&matched.pat) != "Poll :: Ready (value)"
    {
        return Err(invalid());
    }
    let guard = initializer(&commit.stmts[1])?;
    let expected: Expr = syn::parse_quote!(match (end, slot.execution) {
        (DispatchEnd::Terminal, Execution::Cleaning) => false,
        (DispatchEnd::Terminal, _) => return None,
        (_, Execution::Running { pending_wake }) => pending_wake,
        _ => return None,
    });
    let Expr::Match(next) = initializer(&commit.stmts[4])? else {
        return Err(invalid());
    };
    let call: Block = syn::parse_quote!({
        self.commit_dispatch(interval, end, move_to, cpu_ns)
            .expect("current suspended dispatch");
    });
    let defer: Stmt =
        syn::parse_quote!(
            if !queue.state.lock().unwrap().cleanup_when_settled(interval) {
                pending_exit[interval.task] = Some(value);
                continue;
            }
        );
    // The settlement checker fixes the second guard, permit.take and
    // accounting. A deferred commit reaches neither counter branch.
    if tokens(guard) != tokens(&expected)
        || tokens(pending) != tokens(&call)
        || tokens(ready.stmts.first().ok_or_else(invalid)?) != tokens(&defer)
        || tokens(next.arms.get(1).ok_or_else(invalid)?)
            != "DispatchEnd :: DeferredExit => Execution :: Waiting ,"
    {
        return Err(invalid());
    }
    Ok(())
}

fn receipts(blocks: &BTreeMap<String, Block>) -> Result<Vec<Value>> {
    let start = &blocks["State.start_blocking"];
    let finish = &blocks["State.finish_blocking"];
    let discard = &blocks["State.discard_blocking_receipt"];
    let poll = &blocks["State.blocking_receipt"];
    let [_, guard, increment, counter, reserve, id] = start.stmts.as_slice() else {
        return Err(invalid());
    };
    if tokens(&test(guard)?.cond) != "slot . heavy || slot . blocking . is_some () || slot . cancel_requested || ! matches ! (slot . execution , Execution :: Running { .. })"
        || tokens(initializer(increment)?) != "self . next_invocation . checked_add (1) ?" {
        return Err(invalid())
    }
    if tokens(counter) != "self . next_invocation = invocation ;"
        || tokens(reserve) != "slot . blocking = Some (BlockingCall { invocation , receipt : None , deliver_receipt : true }) ;"
        || tokens(id) != "Some (invocation)" {
        return Err(invalid());
    }
    let [_, lookup, store, interval, wake] = finish.stmts.as_slice() else {
        return Err(invalid());
    };
    let exact = match tokens(initializer(lookup)?).as_str(){
        "slot . blocking . as_mut () . filter (| call | call . invocation == invocation && call . receipt . is_none ())" => true,
        "slot . blocking . as_mut () . filter (| call | call . receipt . is_none ())" => false,
        _ => return Err(invalid()),
    };
    let deliver: Stmt = syn::parse_quote!(if call.deliver_receipt {
        call.receipt = Some(receipt);
    } else {
        slot.blocking = None;
    });
    if tokens(store) != tokens(&deliver)
        || tokens(interval) != "let interval = slot . interval (task) ;"
        || tokens(wake) != "self . wake (interval)"
    {
        return Err(invalid());
    }
    let [_, find, clear] = discard.stmts.as_slice() else {
        return Err(invalid());
    };
    let [_, current, take, release, result] = poll.stmts.as_slice() else {
        return Err(invalid());
    };
    let retain: Stmt = syn::parse_quote!(if call.receipt.is_some() {
        *blocking = None;
    } else {
        call.deliver_receipt = false;
    });
    if tokens(initializer(find)?) != "blocking . as_mut () . filter (| call | call . invocation == invocation)"
        || tokens(clear) != tokens(&retain)
        || tokens(initializer(current)?) != "slot . blocking . as_mut () . filter (| call | call . invocation == invocation) . expect (\"current blocking invocation\")"
        || tokens(initializer(take)?) != "call . receipt . take ()" || tokens(release) != "slot . blocking = None ;" {
        return Err(invalid())
    }
    let suppress = match tokens(result).as_str() {
        "Poll :: Ready (if slot . cancel_requested { None } else { receipt })" => true,
        "Poll :: Ready (receipt)" => false,
        _ => return Err(invalid()),
    };
    let [_, _, Stmt::Expr(Expr::Match(wakes), _), _] = blocks["State.wake"].stmts.as_slice() else {
        return Err(invalid());
    };
    let waiting: syn::Arm = syn::parse_quote!(Execution::Waiting=>{
        slot.execution=Execution::Runnable;
        self.runnable.push_back(interval.task);
        return true;
    });
    if tokens(wakes.arms.get(1).ok_or_else(invalid)?) != tokens(&waiting)
        || tokens(wakes.arms.first().ok_or_else(invalid)?)
            != "Execution :: Running { pending_wake } => * pending_wake = true ,"
    {
        return Err(invalid());
    }
    let mut rows = vec![];
    for prior in ["free", "pending", "abandoned", "empty", "value"] {
        for event in [
            "late",
            "finish_empty",
            "finish_value",
            "abandon",
            "poll",
            "cancel_poll",
        ] {
            let pending = matches!(prior, "pending" | "abandoned");
            let (after, action) = match event {
                "abandon" if prior != "free" => {
                    (if pending { "abandoned" } else { "free" }, "discard")
                }
                "poll" | "cancel_poll" if prior == "free" => continue, // expect requires a current id
                "poll" | "cancel_poll" if pending => (prior, "pending"),
                "poll" | "cancel_poll" => (
                    "free",
                    if event == "cancel_poll" && suppress {
                        "empty"
                    } else {
                        prior
                    },
                ),
                "late" if exact => (prior, "ignore"),
                _ if pending => (
                    if prior == "abandoned" {
                        "free"
                    } else if event == "finish_empty" {
                        "empty"
                    } else {
                        "value"
                    },
                    "wake",
                ),
                _ => (prior, "ignore"),
            };
            rows.push(json!([prior, event, after, action]));
        }
    }
    Ok(rows)
}

pub(super) fn derive(
    blocks: &BTreeMap<String, Block>,
    mut methods: Methods,
    ready: &Block,
    source: &str,
) -> Result<Value> {
    let commit = &blocks["State.commit_dispatch"];
    let mut model = policy(source, &mut methods, commit)?;
    model["methods"] = json!(methods);
    model["receipts"] = json!(receipts(blocks)?);
    model["defer"] = json!(deferred(
        commit,
        ready,
        &blocks["State.finish_pending"],
        &blocks["drive_pinned_on"]
    )
    .is_ok());
    Ok(model)
}
pub(super) fn check(model: &Value) -> Result<()> {
    if model["defer"] != true
        || model["grant"]
            != json!([
                [false, false, false, "skip", false, true],
                [false, true, false, "settle", false, false],
                [true, false, false, "skip", false, true],
                [true, true, false, "settle", true, false],
                [true, true, true, "overflow", false, true]
            ])
    {
        return Err(invalid());
    }
    let rows = model["receipts"].as_array().ok_or_else(invalid)?;
    if rows.len() != 28 {
        return Err(invalid());
    }
    for row in rows {
        let old = &row[0];
        let new = &row[2];
        let action = &row[3];
        let live = old == "pending" || old == "abandoned";
        let ok = match row[1].as_str() {
            Some("late") => new == old && action == "ignore",
            Some("finish_empty" | "finish_value") if !live => new == old && action == "ignore",
            Some("finish_empty" | "finish_value") => {
                action == "wake"
                    && if old == "abandoned" {
                        new == "free"
                    } else if row[1] == "finish_empty" {
                        new == "empty"
                    } else {
                        new == "value"
                    }
            }
            Some("abandon") => {
                if live {
                    new == "abandoned"
                } else {
                    new == "free"
                }
            }
            Some("poll" | "cancel_poll") if live => new == old && action == "pending",
            Some("poll" | "cancel_poll") => {
                new == "free"
                    && if row[1] == "cancel_poll" {
                        action == "empty"
                    } else {
                        action == old
                    }
            }
            _ => false,
        };
        if !ok {
            return Err(invalid());
        }
    }
    Ok(())
}
