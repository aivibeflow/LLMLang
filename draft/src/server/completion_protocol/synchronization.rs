//! Selected Rust temporary and lexical guard scopes. Assumes Rust 2021
//! drop order, std mutex/condvar semantics and non-unwinding operations.
use super::{invalid, tokens};
use crate::{hash, Result};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use syn::{Block, Expr, Item, Stmt};

// Include impl headers (in particular Wake and Drop) and the actual queue
// representation. These wrappers are additional to the reviewed core.
pub(super) fn wrappers(file: &syn::File) -> Result<String> {
    let mut selected = Vec::new();
    for item in &file.items {
        let Item::Mod(m) = item else { continue };
        if m.ident != "__llmlang_local_tasks" {
            continue;
        }
        for item in &m.content.as_ref().ok_or_else(invalid)?.1 {
            let keep = match item {
                Item::Struct(s) => matches!(s.ident.to_string().as_str(), "Queue" | "Registration"),
                Item::Impl(i) => matches!(
                    tokens(&i.self_ty).as_str(),
                    "Queue" | "Registration" | "BlockingPool" | "BlockingReceiptWait"
                ),
                Item::Fn(f) => matches!(
                    f.sig.ident.to_string().as_str(),
                    "submit_offload" | "task_offload_with_errno_i64" | "task_completion_block_for"
                ),
                _ => false,
            };
            if keep {
                selected.push(tokens(item));
            }
        }
    }
    hash(&selected)
}
fn reviewed_synchronization() -> String {
    crate::reviewed_digest("VERILANG_REVIEW_LOCAL_TASK_SYNCHRONIZATION")
}

pub(super) fn regions(b: &BTreeMap<String, Block>, wrappers: String) -> Value {
    let poll = &b["CompletionWait.poll"].stmts;
    let register = matches!(poll.as_slice(),[clone,lock,_,ready,timeout,_,insert,release,discard,arm,_]
        if tokens(clone)=="let waker = context . waker () . clone () ;"
        && tokens(lock)=="let mut state = self . completion . queue . state . lock () . unwrap () ;"
        && tokens(ready).starts_with("if state . slots [task] . execution == Execution :: Terminal")
        && tokens(timeout).contains("deadline . expires <= now ()")
        && tokens(insert)=="let previous = state . slots [task] . completion_waiters . insert (registration , waker) ;"
        && tokens(release)=="drop (state) ;" && tokens(discard)=="drop (previous) ;"
        && tokens(arm)=="if let Some (deadline) = & mut self . deadline { deadline . arm () ; }");
    let publish: Block = syn::parse_quote!({
        let waiters = self.state.lock().unwrap().settle(interval, cpu_ns);
        self.changed.notify_all();
        for waiter in waiters.into_values() {
            waiter.wake();
        }
    });
    let next = matches!(b["Queue.next_on"].stmts.as_slice(),[lock,Stmt::Expr(Expr::Loop(body),_)]
        if tokens(lock)=="let mut state = self . state . lock () . unwrap () ;"
        && body.body.stmts.iter().any(|s|tokens(s)==
            "state = if let Some ((& (deadline , _) , _)) = state . timers . first_key_value () { self . changed . wait_timeout (state , deadline . saturating_duration_since (Instant :: now ())) . unwrap () . 0 } else { self . changed . wait (state) . unwrap () } ;"));
    let cancel = matches!(b["request_admitted_task_cancel"].stmts.as_slice(),[_,request,notify,_]
        if tokens(request)=="let Some (enqueued) = queue . state . lock () . unwrap () . request_cancel (target . task) else { return false ; } ;"
        && tokens(notify)=="if enqueued { queue . changed . notify_all () ; }");
    let driver = matches!(b["drive_pinned_on"].stmts.as_slice(),[..,Stmt::Expr(Expr::While(w),_),_]
        if matches!(w.body.stmts.last(),Some(Stmt::Expr(Expr::Match(m),_))
            if matches!(m.arms.first().map(|a|&*a.body),Some(Expr::Block(block))
                if matches!(block.block.stmts.as_slice(),[check,drop_frame,..,hook,commit]
                    if tokens(check)=="if ! queue . state . lock () . unwrap () . cleanup_when_settled (interval) { pending_exit [interval . task] = Some (value) ; continue ; }"
                    && tokens(drop_frame)=="drop (task . take ()) ;"
                    && tokens(hook)=="before_handoff_commit (interval) ;"
                    && tokens(commit)=="queue . settle (interval , cpu_ns) ;"))));
    json!({"wrappers":wrappers,"register":register,"publish":tokens(&b["Queue.settle"])==tokens(&publish),"next":next,"cancel":cancel,"driver":driver})
}

// One or two serialized polls of one non-expired key, detach, and independent
// terminal commit followed by unlocked delivery. IDs are owned waker
// references (they need not designate distinct underlying tasks).
pub(super) fn compose(regions: &Value) -> Result<Value> {
    if regions
        != &json!({"wrappers":reviewed_synchronization(),"register":true,"publish":true,"next":true,"cancel":true,"driver":true})
    {
        return Err(invalid());
    }
    let mut traces = vec![];
    for polls in 1..=2 {
        for commit in 0..polls + 2 {
            for deliver in commit + 1..polls + 3 {
                let (mut map, mut owned, mut released, mut woken, mut ready) =
                    (0u8, 0u8, 0u8, 0u8, 0u8);
                let mut waiter = 0;
                let mut trace = vec![];
                for step in 0..polls + 3 {
                    let action = if step == commit {
                        owned = std::mem::take(&mut map);
                        "publish"
                    } else if step == deliver {
                        woken = std::mem::take(&mut owned);
                        "deliver"
                    } else if waiter == polls {
                        released |= std::mem::take(&mut map);
                        waiter += 1;
                        "detach"
                    } else {
                        let key = 1 << waiter;
                        waiter += 1;
                        if step > commit {
                            ready |= key;
                            released |= key;
                            // Ready ends polling. A second poll after Ready is
                            // excluded below, not an admitted caller behavior.
                        } else {
                            released |= std::mem::replace(&mut map, key);
                        }
                        "poll"
                    };
                    let live = (1u8 << waiter.min(polls)) - 1;
                    if (map | owned | released | woken) != live
                        || (map.count_ones()
                            + owned.count_ones()
                            + released.count_ones()
                            + woken.count_ones())
                            != live.count_ones()
                        || (step >= commit && map != 0)
                        || (step >= deliver && owned != 0)
                    {
                        return Err(invalid());
                    }
                    trace.push((action, map, owned, released, woken, ready));
                }
                if polls == 1 || ready & 1 == 0 {
                    traces.push(trace);
                }
            }
        }
    }
    Ok(json!({"profile":"llmlang.queue-scope/v1","regions":regions,"traces":traces}))
}
