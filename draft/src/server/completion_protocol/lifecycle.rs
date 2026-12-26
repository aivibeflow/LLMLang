//! Closed, finite safety projection. Every edge is a local step under
//! exclusive state access or an ordered call in the single owning driver.
//! An idle edge, including rejected stale work, cannot imply progress.
use super::tokens;
use super::{invalid, settlement::STATES};
use crate::Result;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use syn::{Block, Expr, ExprMatch, Stmt};

pub(super) fn guards(blocks: &BTreeMap<String, Block>, poll: &ExprMatch) -> Result<Value> {
    let [_, pending] = poll.arms.as_slice() else {
        return Err(invalid());
    };
    let expected: Block = syn::parse_quote!({
        let end = active.context.dispatch_end.get();
        let cpu_ns = if cpu_started {
            queue.sample_cpu()
        } else {
            None
        };
        drop(active);
        before_handoff_commit(interval);
        queue
            .state
            .lock()
            .unwrap()
            .finish_pending(interval, end, None, cpu_ns);
        if interval.heavy {
            queue.changed.notify_all();
        }
    });
    let [_, Stmt::Expr(Expr::Loop(read), _)] = blocks["Queue.next_on"].stmts.as_slice() else {
        return Err(invalid());
    };
    let [abort, _, _, _, _, done, ..] = read.body.stmts.as_slice() else {
        return Err(invalid());
    };
    let Some(Stmt::Local(next)) = blocks["State.commit_dispatch"].stmts.get(4) else {
        return Err(invalid());
    };
    let Expr::Match(m) = &*next.init.as_ref().ok_or_else(invalid)?.expr else {
        return Err(invalid());
    };
    let [_, _, quantum, suspend] = m.arms.as_slice() else {
        return Err(invalid());
    };
    let expected_arm: syn::Arm = syn::parse_quote!(DispatchEnd::Wait | DispatchEnd::Yield => {
        if pending_wake || (slot.cancel_requested && !slot.blocking_pending()) {
            Execution::Runnable
        } else {
            Execution::Waiting
        }
    });
    let wake: Block = syn::parse_quote!({
        let Some(slot) = self.slots.get_mut(interval.task) else {
            return false;
        };
        if slot.generation != interval.generation {
            return false;
        }
        match &mut slot.execution {
            Execution::Running { pending_wake } => *pending_wake = true,
            Execution::Waiting => {
                slot.execution = Execution::Runnable;
                self.runnable.push_back(interval.task);
                return true;
            }
            Execution::Runnable | Execution::Cleaning | Execution::Terminal => {}
        }
        false
    });
    Ok(json!({
        "park":pending.guard.is_none() && tokens(&pending.pat)=="Poll :: Pending" && tokens(&pending.body)==tokens(&expected),
        "wait_or_yield":tokens(suspend)==tokens(&expected_arm),
        "rotation":tokens(quantum)=="DispatchEnd :: Quantum => Execution :: Runnable ,",
        "wake":tokens(&blocks["State.wake"])==tokens(&wake),
        "non_abort_exit":tokens(abort)=="if state . dispatch_aborted { return None ; }" &&
            tokens(done)=="if state . outstanding == 0 && ! state . admission_open { return None ; }",
    }))
}

// Execution phases 4..11 are the boundaries before the eight ordered
// Ready actions. Resource bits are updated by actions, not by phase.
const QUEUED: u8 = 0;
const PARKED: u8 = 1;
const RUN: u8 = 2;
const WOKEN: u8 = 3;
const CLEAN: u8 = 4;
const DONE: u8 = 12;
const FRAME: u8 = 1;
const LOCALS: u8 = 2;
const CONTEXT: u8 = 4;
const OUTSTANDING: u8 = 8;
const PERMIT: u8 = 16;
const GRANT: u8 = 32;
const STORED: u8 = 64;
const TRANSFER: u8 = 128;
const RECEIPTS: [&str; 5] = ["free", "pending", "abandoned", "empty", "value"];

#[derive(Clone, Copy, Ord, PartialOrd, Eq, PartialEq)]
struct Slot {
    phase: u8,
    requested: bool,
    receipt: usize,
    // 0 absent, 1 normal, 2 cancelled. Includes a saved deferred exit.
    result: u8,
    owns: u8,
}

impl Slot {
    fn valid(self, heavy: bool) -> bool {
        let mut want = 0;
        if self.phase <= CLEAN {
            want |= FRAME
        }
        if self.phase <= CLEAN + 1 {
            want |= LOCALS
        }
        if self.phase <= CLEAN + 4 {
            want |= CONTEXT
        }
        if self.phase < DONE {
            want |= OUTSTANDING
        } else {
            want |= TRANSFER
        }
        if self.phase >= CLEAN + 6 {
            want |= STORED
        }
        if heavy && (RUN..DONE).contains(&self.phase) {
            want |= PERMIT
        }
        self.phase <= DONE
            && self.owns & !GRANT == want
            && (self.owns & GRANT == 0 || want & PERMIT != 0)
            && (!(heavy || self.phase >= CLEAN) || self.receipt == 0)
            && (self.phase < CLEAN || self.result != 0)
            && (!heavy || self.phase >= CLEAN || self.result == 0)
    }
    fn wake(&mut self) {
        self.phase = match self.phase {
            PARKED => QUEUED,
            RUN => WOKEN,
            p => p,
        }
    }
    fn pending(self) -> bool {
        matches!(self.receipt, 1 | 2)
    }
    fn relinquish(&mut self, source: &Value) -> Result<()> {
        if self.owns & GRANT != 0 {
            // Each measured, failed or overflow path must consume exactly
            // one grant. The other accounting fields are checked upstream.
            for row in source["deferred"]["grant"].as_array().ok_or_else(invalid)? {
                if (row[3] == "settle") == (row[5] == true) {
                    return Err(invalid());
                }
            }
        }
        self.owns &= !(GRANT | PERMIT);
        Ok(())
    }
}

fn steps(s: Slot, heavy: bool, source: &Value) -> Result<Vec<(&str, Slot)>> {
    let mut out = Vec::new();
    let mut push = |name, slot| out.push((name, slot));
    let mut w = s;
    w.wake();
    if w != s {
        push("wake", w)
    }
    let execution = match s.phase {
        QUEUED => 0,
        PARKED => 3,
        RUN => 1,
        WOKEN => 2,
        DONE => 5,
        _ => 4,
    };
    let row = &source["handoff"]["cancel"]
        [execution * 4 + 2 * usize::from(s.requested) + usize::from(s.pending())];
    if row[0] != STATES[execution] {
        return Err(invalid());
    }
    if let Some(enqueue) = row[3].as_bool() {
        let mut next = Slot {
            requested: true,
            ..s
        };
        if enqueue {
            next.phase = QUEUED
        }
        push("request", next);
    }
    let polling = matches!(s.phase, RUN | WOKEN) && s.result == 0;
    if !heavy && s.phase < CLEAN {
        if polling && !s.requested && s.receipt == 0 {
            push("start", Slot { receipt: 1, ..s })
        }
        for row in source["deferred"]["receipts"]
            .as_array()
            .ok_or_else(invalid)?
        {
            if row[0] != RECEIPTS[s.receipt] {
                continue;
            }
            let event = row[1].as_str().ok_or_else(invalid)?;
            if matches!(event, "poll" | "cancel_poll")
                && (!polling || s.requested != (event == "cancel_poll"))
            {
                continue;
            }
            let mut next = Slot {
                receipt: RECEIPTS
                    .iter()
                    .position(|name| row[2] == *name)
                    .ok_or_else(invalid)?,
                ..s
            };
            if row[3] == "wake" {
                next.wake()
            }
            if next != s {
                push(event, next)
            }
        }
    }
    match s.phase {
        QUEUED => {
            let running = Slot {
                phase: RUN,
                owns: s.owns | if heavy { PERMIT } else { 0 },
                ..s
            };
            push("dispatch", running);
            if heavy && source["entry"]["reserve"][0] == "insert" {
                push(
                    "grant",
                    Slot {
                        owns: running.owns | GRANT,
                        ..running
                    },
                );
            }
        }
        RUN | WOKEN => {
            if polling {
                let mut next = s;
                next.relinquish(source)?;
                next.phase = if s.phase == WOKEN || (s.requested && !s.pending()) {
                    QUEUED
                } else {
                    PARKED
                };
                push("suspend", next);
                if heavy {
                    // Only when pause has been requested. Allowing it
                    // nondeterministically overapproximates eligibility.
                    push(
                        "quantum",
                        Slot {
                            phase: QUEUED,
                            ..next
                        },
                    );
                }
            }
            // Poll results are external choices. Neither a saved exit nor
            // cancellation after it may replace the saved outcome.
            for result in [1, 2] {
                if s.result != 0 && s.result != result {
                    continue;
                }
                let mut next = Slot { result, ..s };
                if s.pending() {
                    next.phase = PARKED;
                    push("defer", next);
                } else {
                    next.phase = CLEAN;
                    next.receipt = 0;
                    push("clean", next);
                }
            }
        }
        CLEAN..DONE => {
            let action = source["entry"]["steps"][usize::from(s.phase - CLEAN)]
                .as_str()
                .ok_or_else(invalid)?;
            let mut next = Slot {
                phase: s.phase + 1,
                ..s
            };
            match action {
                "take_frame" => next.owns ^= FRAME,
                "clear" => next.owns ^= LOCALS,
                "take_context" => next.owns ^= CONTEXT,
                "store" => next.owns ^= STORED,
                "settle" => {
                    next.relinquish(source)?;
                    next.owns ^= OUTSTANDING | TRANSFER;
                }
                "sample" | "restore" | "hook" => {}
                _ => return Err(invalid()),
            }
            push(action, next);
        }
        PARKED | DONE => {}
        _ => return Err(invalid()),
    }
    Ok(out)
}

struct Graph {
    states: Vec<Slot>,
    edges: Vec<Vec<(String, usize)>>,
}

impl Graph {
    fn close(heavy: bool, source: &Value) -> Result<Self> {
        let start = Slot {
            phase: QUEUED,
            receipt: 0,
            result: 0,
            requested: false,
            owns: FRAME | LOCALS | CONTEXT | OUTSTANDING,
        };
        let mut states = vec![start];
        let mut ids = BTreeMap::from([(start, 0)]);
        let mut edges = vec![];
        while let Some(&s) = states.get(edges.len()) {
            if !s.valid(heavy) {
                return Err(invalid());
            }
            let mut outgoing = vec![];
            for (op, next) in steps(s, heavy, source)? {
                let acquired = next.owns & !s.owns;
                let released = s.owns & !next.owns;
                let grant_change = (acquired | released) & GRANT != 0;
                if grant_change
                    && !(op == "grant" && acquired & GRANT != 0
                        || matches!(op, "suspend" | "quantum" | "settle") && released & GRANT != 0)
                    || s.phase == DONE
                    || (s.result != 0 && s.result != next.result)
                    || (s.phase >= CLEAN && next.phase < s.phase)
                    || (next.phase == DONE && (op != "settle" || s.phase != DONE - 1))
                {
                    return Err(invalid());
                }
                let id = *ids.entry(next).or_insert_with(|| {
                    states.push(next);
                    states.len() - 1
                });
                outgoing.push((op.to_owned(), id));
            }
            edges.push(outgoing);
        }
        Ok(Self { states, edges })
    }
    fn evidence(&self) -> Value {
        let rows: Vec<_> = self
            .states
            .iter()
            .map(|s| json!([s.phase, s.requested, s.receipt, s.result, s.owns]))
            .collect();
        json!({"states":rows,"edges":self.edges})
    }
}

// Composition at stable method boundaries. Local IDs are scoped to a
// slot. Distinct current grant IDs and dispatch epochs follow from the
// entry proof under its counter and exclusive-access premises.
fn pair(graphs: [&Graph; 2], capacity: u8) -> Result<Value> {
    let mut todo = VecDeque::from([([0usize; 2], false)]);
    let mut seen = BTreeSet::new();
    let mut edges = 0;
    let mut takes = 0;
    while let Some((ids, taken)) = todo.pop_front() {
        if !seen.insert((ids, taken)) {
            continue;
        }
        let slots = [graphs[0].states[ids[0]], graphs[1].states[ids[1]]];
        let count = |bit| slots.iter().filter(|s| s.owns & bit != 0).count() as u8;
        let live = count(PERMIT);
        if live > capacity || count(GRANT) > live || count(TRANSFER) + count(OUTSTANDING) != 2 {
            return Err(invalid());
        }
        if count(OUTSTANDING) == 0 {
            if count(STORED) != 2 || live != 0 {
                return Err(invalid());
            }
            if !taken {
                takes += 1;
                edges += 1;
                todo.push_back((ids, true))
            }
        } else if taken {
            return Err(invalid());
        }
        for i in 0..2 {
            for (_, target) in &graphs[i].edges[ids[i]] {
                let new = graphs[i].states[*target];
                if new.owns & PERMIT != 0 && slots[i].owns & PERMIT == 0 && live == capacity {
                    continue;
                }
                let mut next = ids;
                next[i] = *target;
                edges += 1;
                todo.push_back((next, taken));
            }
        }
    }
    Ok(json!([seen.len(), edges, takes]))
}

pub(super) fn compose(source: &Value) -> Result<Value> {
    let guards = &source["suspension"];
    if guards
        != &json!({"park":true,"wait_or_yield":true,"rotation":true,"wake":true,"non_abort_exit":true})
    {
        return Err(invalid());
    }
    let ordinary = Graph::close(false, source)?;
    let heavy = Graph::close(true, source)?;
    Ok(
        json!({"profile":"llmlang.local-lifecycle/v1","guards":guards,
        "ordinary":ordinary.evidence(),"heavy":heavy.evidence(),
        "products":{"ordinary":pair([&ordinary,&ordinary],0)?,"mixed":pair([&ordinary,&heavy],1)?,
          "shared":pair([&heavy,&heavy],1)?,"parallel":pair([&heavy,&heavy],2)?}}),
    )
}
