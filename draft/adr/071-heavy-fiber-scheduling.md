# ADR-071 — Schedule CPU-heavy stackful tasks with execution permits

- **Status** — Accepted on 2026-12-08
- **Date** — 2026-12-08
- **Scope** — CPU-heavy stackful tasks, admission, safe preemption, and executor policies
- **Depends on** — [ADR-052](052-ownership-and-memory-model.md), [ADR-053](053-threads-coroutines-and-local-storage.md), and [ADR-070](070-scheduling-effect-contracts.md). Use the execution-interval attribution terminology of [ADR-056](056-resource-accounting-and-attribution.md).

## Context and decision

A stackful task can keep a worker busy indefinitely without calling
`Yield`, waiting, or initiating a kernel entry. A pool of such tasks
can starve short callbacks even when no thread is blocked. Blocking
I/O and blocking foreign calls are separate. The inline `thread_block`
ban applies to all stackless and stackful coroutines, not only heavy
fibers. Use coroutine-aware I/O or explicitly delegate the blocking
operation to a native thread and park the coroutine while it is pending.

Add an **opt-in heavy executor** for explicitly admitted CPU-heavy
stackful work. Its scheduler limits live **execution permits**,
independently of the number of native workers, and selects eligible
ready tasks using a configurable policy and CPU quantum. Start with
pinned fibers and compiler-inserted safe points on Linux x86-64.
A fiber resumes on the worker to which it is pinned; that worker can
run other eligible tasks while the fiber is parked. Reserve workers
outside the heavy dispatch set when foreground work needs its own
capacity. A permit does not allocate a physical core, regulate other
executors, or guarantee a foreground deadline.

### Configuration and admission

These are logical runtime types, not new grammar, package schema, or
SPG identity inputs. Configuration is fixed for the initial executor
lifetime.

| Field | Type and default | Meaning |
| --- | --- | --- |
| `max_running_heavy` | Required positive `U32` | Executor-wide ceiling on live heavy execution permits, not a thread count or OS CPU quota. |
| `max_outstanding_heavy` | Required positive `U32`, at least `max_running_heavy` | Bounds admitted but unsettled tasks, including runnable, parked, waiting, running, and cleaning up. Waiting in the queue does not hold a CPU permit. |
| `policy` | `uniform` (default), `fifo`, or `fair_share` | Selection and rotation policy. |
| `quantum_cpu_time` | Positive duration in CPU nanoseconds, required for `uniform` and `fair_share` | Nominal CPU budget for one dispatch. Reject it for `fifo`, which does not rotate on a timer. Publish the supported duration range and clock resolution. |
| `group_weights` | Optional map from registered group IDs to positive `U32` weights; default weight 1 | Only valid with `fair_share`. Assign the group from an executor-authorized scope or tenant. A task may not choose a new identity or weight to claim more service. |
| `worker_cpu_policy` | `unchanged` (default), `nice(value)`, or `sched_idle` | Target-specific worker priority, not a way to suspend a fiber, supply an execution permit, or enforce a deadline. |

Use the ordinary `SpawnFiber` and scope ownership rules. Classify the
task and resolve its group before admission. Reject invalid or
unsupported configuration, incompatible entry or placement, and
exhausted admission capacity without admitting work. Do not silently
run it in the foreground pool or block the submitting thread. An
executor may offer a separate coroutine-aware wait for capacity.

The strict limit applies to work classified as heavy **before it
starts**. Sampling CPU use on ordinary workers can report starvation;
it cannot make an already running interval count retroactively. The
initial backend does not auto-promote a live pinned fiber. Any later
promotion must occur at an eligible safe boundary with a new admission
decision respecting effects, placement, and ownership.

### Execution permits and task lifecycle

A scheduler authority atomically accounts for each grant and release.
A permit records an executor, task, worker, and unique dispatch epoch.
The running limit counts grants in flight and running intervals,
including intervals with a pending pause or cancel request.
Only one dispatch epoch for a task may be live.

1. Choose an eligible ready task with a compatible worker. Commit
   its permit before it enters the task body or cleanup.
2. Execute it on that worker. Quantum expiry marks a request for the
   active epoch; the request does not free the permit.
3. At a permitted safe point, save live state and leave the fiber
   stack. A wait, voluntary yield, or terminal exit can also return
   to the dispatcher. Close the matching interval, settle measured
   CPU usage, and release the permit exactly once. Only then may a
   different task receive it. Ignore stale requests or acknowledgments.
4. A yielded or rotated task becomes ready again. A waiting task
   becomes ready only on notification. Terminal readiness still
   requires structured cleanup.

Cancellation does not free a live permit. Wake a parked task if it
needs to unwind; its cleanup runs with a permit even if the body never
resumes. Preserve scope ownership, publication, and TLS/FLS semantics.
An excess worker may retire only when quiescent and when no live
pinned continuation depends on it. Do not kill a native worker to
reduce the number of permits.

### CPU time and safe points

Charge each task only for the delta in a validated per-thread CPU clock
during its own execution interval: start after its task context and
TLS/FLS are installed and end before removing that context and restoring
the previous one. Include cleanup executed in that interval. Exclude
ready-queue time, parked time, time descheduled by the OS, dispatcher
work outside the interval, and CPU used by other tasks or delegated native
operations. ADR-056 may aggregate delegated CPU separately; it is not
charged to this quantum or to heavy scheduler group service. An
observer may request a pause against the current dispatch epoch. A wall clock can measure latency but cannot substitute
for the CPU clock. Keep runtime accounting outside leaf regions that
forbid kernel entry or switching. A clock failure may not grant an
extra permit or invent usage; drain or fail the affected executor
explicitly at safe boundaries.

Insert checks at safe loop backedges, recursive edges, or other
certified boundaries. A bounded work counter may amortize clock
reads. For the preemptible profiles, admission requires checked finite work
coverage from entry and from each resume or checkpoint to the next
permitted handoff checkpoint or exit from the interval. This applies
transitively to reachable loops, recursion, foreign calls, critical
sections, and cleanup; an uncheckpointed segment needs an admitted
finite work bound. A check at a point that cannot hand off does not
provide that coverage. Reject admission when coverage is unproven.
Opaque native code with unbounded runtime cannot run in the
preemptible heavy profile. Validate that checkpoints
survive optimization and preserve live machine and language state.
A task can exceed its nominal quantum before a safe point. Charge the
overrun; do not claim a hard deadline.

A budget-driven handoff has the existing `coroutine_switch` effect and
must meet stackful suspension rules. The compiler must not insert one
where the effective bound forbids it or where live guards, borrows,
foreign frames, cleanup, or partially published state make switching
invalid. Validate this transitively through calls and bindings; do not
silently widen a non-suspending public contract. Coroutine waits such
as `WaitFor` are allowed where their effects are admitted, but
thread-blocking operations are not. No new effect names or effect
ordering are needed. Involuntary OS preemption is outside these
source-level effects.

### Ready-queue policies

Choose only tasks that can run on a currently eligible worker. A task
pinned to an unavailable worker does not block other compatible tasks.
An increasing ready sequence orders concurrent ready events and
breaks ties. If there is no other eligible task, the scheduler may
account for an expired interval and renew its grant without an actual
stack switch.

| Policy | Selection and rotation |
| --- | --- |
| `fifo` | Oldest eligible ready event first. Run until completion, a wait, or a voluntary yield. A yield or wake creates a new ready event. A long-running task can monopolize a permit under this policy. |
| `uniform` | Round-robin across individual ready tasks. Choose the oldest eligible ready event. At a safe quantum handoff, return the old task to the tail. Each new dispatch receives the configured CPU quantum. |
| `fair_share` | Allocate CPU service by group weight. Choose the eligible group with least normalized service, then its oldest eligible task. Use the same safe quantum handoff as `uniform`. |

For `fair_share`, track committed service in CPU nanoseconds, charging
the entire measured interval, including overruns. With multiple
permits, estimate one nominal quantum per outstanding grant so a
group cannot take multiple free slots before any usage is reported.
Order groups by `(committed_service + outstanding_estimates) / weight`;
use exact comparisons or checked bounded arithmetic. Replace the
estimate with actual usage on settlement. Maintain a normalized
service floor, initially zero. A group is active if it has a live permit
or a ready task that could dispatch on a currently eligible worker
ignoring only the executor-wide permit ceiling. On each scheduling
decision, first advance the floor to the greater of its previous value
and the minimum committed service divided by weight of groups that
remain active. With no such group, keep the previous floor. Before
including an entering or re-entering group in the active set or ranking
it, raise its committed service to at least the current floor times its
weight (round up to a CPU nanosecond), without erasing existing debt.
A group whose ready tasks are all affinity-ineligible and that has no
live permit is inactive and cannot hold down the floor or earn
catch-up credit. Break ties by oldest eligible ready event, then stable
group identity. Another group may use excess capacity rather than leave
it idle. Weighted shares are targets under sustained
contention, not exact ratios in finite windows or under affinity
constraints.

Example: with one permit, one continuously ready task in group A and
nine in group B, `uniform` targets about one tenth of the CPU service
for A. With equal weights, `fair_share` targets half for each group.
With two permits and three ready tasks under `uniform`, the third
cannot run while a pause is merely pending on one of the first two.

### Native worker treatment

A worker may leave the ordinary dispatch set while carrying heavy
work. Change dispatch eligibility, not the live stack or the pinned
OS-thread identity. Lowering its OS priority affects all work on that
thread. A worker must restore its original policy and priority before
taking ordinary work. Offer `nice(value)` only when reversible and
`sched_idle` only for explicitly selected independent background
work. On Linux, larger numeric nice values lower priority, nice has
no effect under `SCHED_IDLE`, and restoring settings can require
privileges or a suitable resource limit. Validate the policy on the
target, reject unsupported configuration, and quarantine a worker
from ordinary dispatch if restoration fails. These options do not
guarantee hard CPU isolation or minimum progress.

Do not use `SIGSTOP` or `SIGCONT` to control a single worker: their
stop/continue actions are process-wide. A separate process can be used
for opaque work requiring OS-level stop/resume, provided it does not
hold resources needed for foreground progress. A future catchable
signal backend may request a safe handoff. It must validate the
current epoch and safe instruction, defer at unsafe addresses, and
transfer to a trampoline outside the handler before scheduling.
Preserving live scalar/vector registers, stack, TLS/FLS, signal
nesting and native ABI constraints is a separate target acceptance
gate, not part of the initial implementation.

[Linux `pthread_kill`](https://man7.org/linux/man-pages/man3/pthread_kill.3.html) ·
[Linux scheduling policies](https://man7.org/linux/man-pages/man7/sched.7.html) ·
[Go signal preemption precedent](https://go.dev/src/runtime/signal_unix.go)

## Integration and acceptance

1. **Deterministic model:** use a fake CPU clock and affinity
   constraints to check permit conservation under concurrent
   submissions, expiry, cancellation, wakes, stale epochs, and
   shutdown. Verify release only after the matching handoff or
   terminal acknowledgment.
2. **Pinned backend:** optimized loops and recursion without user
   yields return control. With one permit, multiple fibers progress
   under `uniform` without changing stack addresses, borrow states,
   TLS/FLS, or cleanup. Ordinary work progresses on reserved workers.
3. **Policy traces:** cover FIFO order and no forced FIFO rotation,
   equal round-robin quanta, unequal weights and unequal task counts,
   reactivation debt, two simultaneous grants, and affinity loss and
   recovery without catch-up credit. Check overrun accounting, exclusion
   of delegated CPU from the quantum, and work conservation.
4. **Negative cases:** reject transitive thread blocking and opaque
   unbounded helpers; prohibit handoffs in declared no-switch regions;
   handle unsupported clock and policy restoration; test cancellation
   while pending admission, running, and parked. Never dispatch
   ordinary work on a worker with an unrestored priority.
5. **Measurements:** report foreground queue latency, heavy CPU
   shares, pause-request latency, overshoot, throughput, and live
   permits on fixed workloads, including oversubscription. Record
   clock resolution, work-bound assumptions, and CPU topology.
   Select a numeric default quantum only after target measurements.

The first version adds accounting and compiler instrumentation but
does not require stack migration, a signal ABI, or an OS privilege
change. Acceptance of this decision and a passing scheduler model alone are
not evidence that a native target supports the feature.
