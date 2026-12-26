# Non-unwinding hosted lifecycle

Based on `70ce12d04aa8c935dd534713a0cdc7902ee6c464`. The
[server checker](../src/server/completion_protocol/lifecycle.rs)
checks safety over finite prefixes of the projected transitions.
The result is conditional on the entry, synchronization, arithmetic
and normal-return premises below. All nine registered primitives
remain **ASSUMED**.

## Result

In the closed model a live policy grant always has its current heavy
owner. It stays with that owner through cleanup. Suspension, rotation
and terminal commit release the current permit and consume its grant
once if present. A grant can remain live forever on a stalled task.
No edge loses an outstanding slot, initiates the same cleanup twice,
transfers a waiter map twice or publishes from an unowned state.
A result saved on deferral cannot be replaced on redispatch. Pair
transfer is possible only after two owned publications and at most once.

| Projection | Reachable states | Non-stuttering labeled edges | Pair transfers |
| --- | ---: | ---: | ---: |
| Ordinary slot | 141 | 445 | — |
| Heavy slot | 79 | 143 | — |
| Two ordinary slots | 19,897 | 125,506 | 16 |
| Ordinary and heavy | 11,155 | 55,334 | 16 |
| Two heavy slots sharing one permit | 1,073 | 2,450 | 16 |
| Two heavy slots with two permits | 6,257 | 22,610 | 16 |

Each product includes a taken bit. The 16 transfer edges correspond
to four possible terminal states per slot (two request bits times two
outcome classes), each with a single successor. Different labels may
lead to the same state. Products count projected interleavings, not
distinct native schedules. Poll outcomes are overapproximated,
including both success and cancellation. The model allows either
kind of heavy dispatch with or without a policy grant and permits
rotation nondeterministically. Its extra behaviors give no evidence
that a dispatch is actually eligible or that any outcome occurs.

## State, invariants and source correspondence

The MCP model `llmlang.local-lifecycle/v1` carries a numbered adjacency
list per slot class. Each state is a tuple of phase, cancellation
request, receipt, saved or final result, and resource mask.

* Phases 0 and 1 are runnable and parked. Phases 2 and 3 are running
  without and with a pending wake. Phases 4 through 11 precede the
  eight ordered Ready actions. Phase 12 is terminal.
* Receipts use 0 through 4 for free, pending, abandoned, delivered
  empty and delivered value. Results use 0 for no outcome, 1 for a
  normal value and 2 for cancellation. This retains the distinction
  between no saved exit and a saved cancellation.
* Bits from low to high represent frame, local cleanup obligation,
  context, outstanding slot, permit, policy grant, result stored and
  waiter map transferred. The initial mask is 15. Terminal is 192.
  A cleanup obligation exists even with zero initialized keys.
  The map bit represents transfer of the entire map, possibly empty.
  It does not assert wake delivery.

The checker enumerates successors to a fixed point. It compares the
action-updated resources with the obligations at each phase. The
terminal phase has no local successors. Each product changes one slot
at a time and checks the shared capacity before dispatch. The sums
of retained grants and permits are bounded by live permit ownership
and capacity, respectively. Outstanding and transferred counts sum
to two. Under the non-abort exit guard, taking the pair requires zero
outstanding slots, both results stored and no live permit.

| Source path | Connection to the finite steps |
| --- | --- |
| [Grant entry](implementation-074-grant-entry.md) | Successful dispatch acquires a current interval. The heavy path obtains a permit and the policy branch attaches a fresh grant. The caller must maintain the ID and epoch association. |
| [Cancellation and handoff](implementation-074-permit-handoff.md) | The request rows distinguish first requests from duplicate or terminal requests. Only an unblocked parked waiter enqueues. The new check matches the Running wake flag, Wait/Yield condition, quantum requeue and pending-driver handoff against the Rust AST. |
| [Deferred completion](implementation-074-deferred-grant.md) | Receipt transitions drive storage, abandonment and wake. A pending exit parks with the result retained. A wake can cause another deferral. A saved outcome takes precedence over further polling and cancellation. |
| [Destruction sequence](implementation-074-grant-entry.md#destruction-implication) | After blocking state clears, take the frame, clear locals, sample, restore active task, take context, store, invoke the hook and settle. A request during Cleaning cannot repeat a step. |
| [Settlement](implementation-074-terminal-dispatch.md) | At the last action, the current Cleaning interval transfers the map, publishes Terminal, releases any permit, settles or discards the grant, and decrements outstanding. Stale identities and duplicate takes are rejected or stutter. |
| [Runtime](../src/server/native_local_tasks.rs) | Queue.next_on has an independent early abort return. The proof checks both exit guards and excludes dispatch abort. A driver exiting through that branch cannot infer settlement from exiting alone. |

## Premises and open scope

State methods run with exclusive, consistent state. The model treats
their locked updates as indivisible. It assumes well-formed queues,
unique owners and worker dispatch, current identity checks, valid
indexes, no movements between executors, and stable snapshots at
selection. IDs are local symbolic ownership facts. Fresh grant IDs,
monotone epochs and non-resetting invocation counters rely on the
source checks above. Epoch increment must fit, and successful paths
require the earlier live count, CPU delta, registered group and
accumulator premises. The run has fixed membership and no abort.
Extra ready choices and independent slot steps deliberately forget
worker affinity and policy scores. Clock failure can prevent dispatch.

The cross-product admits a single owner for each local frame. It
hides intermediate writes inside a locked method and does not expose
its partial state to another invocation. It assumes standard Rust
Option, collection and drop behavior, no allocator failure in those
methods, no stale outstanding borrows, and normal, non-interfering
returns from frame, local, context, hook and wake code. No mutex
implementation, memory ordering, external result, arbitrary callback,
foreign effect or scheduler liveness is established.

The [double-panic witness](implementation-074-grant-entry.md#destruction-implication)
still resumes the first panic after reverse cleanup. The slot stays
Cleaning with one live grant and one outstanding task. It violates
normal return, so no terminal transition or recovery is inferred.
No panic policy changed.

| ASSUMED entry | Missing obligation for the full primitive |
| --- | --- |
| task_cancel_new | Actual allocation, fresh control storage and single attachment to the intended task |
| task_cancel | Correct target routing, synchronized request and actual wake delivery |
| task_completion | Correct attachment, view lifetime and retained queue identity |
| task_completion_is_ready | Synchronized observation of the matching slot and visibility after destruction |
| task_completion_wait | Registration, wake delivery, recheck and cancellation during suspension |
| task_completion_wait_for | Those wait obligations plus actual clock, deadline and timer delivery |
| task_completion_wait_yield_for | Timed wait obligations plus resumption, re-acquisition and cancellation after yield |
| task_yield | Concrete self-wake and same-task continuation on a future dispatch |
| task_run_cancellable_pair_i64 | Admission and worker ownership, correct polling and destruction, synchronized publication, result routing and any required progress |

## Focused checks

All 15 focused Rust tests passed, including five changed runtime
guards or paths and five altered model inputs. Both stores reproduced
the expected receipt repair and all eight hosted binaries ran
successfully. The 24 mixed-driver cases passed at each optimization
level. The preceding entry probe reproduced the unwind boundary.

The [independent checker](../build/server/tests/lifecycle_checks.py)
reconstructs every enabled non-stuttering successor from the state
tuple, checks reachability and counts products by Cartesian enumeration
instead of the server's queue traversal. Z3 checks the resource
consumption and production relation on every distinct projected edge.
Dropping a live grant, consuming the frame twice, unowned publication
and repeated terminal publication each give a satisfiable violation.

The [direct probe](../build/server/tests/fixtures/lifecycle.rs) runs
24 cases per Linux optimization level. An ordinary frame starts an
invocation and returns 37. Its heavy peer yields and redispatches with
a different grant, attempts stale reuse, supplies a synthetic receipt
and returns 19. The grid combines three cancellation timings, abandoned
or retained delivery, empty or populated result and an extra early wake.
The test checks that the deferred frame is retained until cleanup,
each boxed frame drops once, the old interval cannot consume the new
grant, the two stored results survive, and no slot remains outstanding.
This exercises real driver calls without relying on real blocking I/O.

The [MCP test](../build/server/tests/unified_retained_completion_e2e.py)
uses File and SQLite with the two previous package versions. It drops
the lifecycle component from the model hash in one private receipt
and damages timer cleanup in another, recomputing envelope digests.
Expected reuse is 12 then 14 after repair. All native builds remain
unchecked. Package status remains PARTIALLY_VERIFIED.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- \
  completion:: completion_protocol:: concurrency_checks::tests::completion --include-ignored
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
python3 -B draft/build/server/tests/lifecycle_checks.py
python3 -B draft/build/server/tests/entry_checks.py
python3 -B draft/build/server/tests/unified_retained_completion_e2e.py draft/build/server/target/debug/llmlang-server
```
