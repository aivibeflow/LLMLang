# Queue synchronization for the local completion lifecycle

The [source checker](../src/server/completion_protocol/synchronization.rs)
adds a queue-scope component to the [lifecycle](implementation-074-lifecycle.md)
receipt. It checks guard and callback order in the parsed Rust blocks,
including the statement boundaries that end temporary guard lifetimes.
It also pins ten additional or enclosing items by their ordered syntax
digest. These include the Queue and Registration definitions and impls,
blocking pool creation and drop, receipt drop, submission, receipt polling
and the synchronous observer. The 33 core function pins and earlier
ownership, settlement and grant checks still apply.

## Scope of the argument

Assume the selected [runtime](../src/server/native_local_tasks.rs) resolves
to the reviewed std types and methods, Rust 2021 temporary and local
destruction order, non-poisoned mutual exclusion with release/acquire
visibility, condition waits that release and reacquire the same lock,
and ordinary returns. Use stable queue and slot identity, unique live
registration keys with no counter exhaustion, one owner per future,
and the non-aborted, non-transferred lifecycle premises. In particular,
exclude the test-only cancellation forwarding path that takes an owner
lock from a home queue. Assume internal policy and clock operations
under the lock do not reenter the queue. This is a syntax projection and
a conditional finite proof. There is no general inference of Rust guard
lifetimes, trait implementations, hidden effects or memory semantics.

| Path | Held region and release boundary |
| --- | --- |
| Queue.next_on | The local guard covers dispatch including internal policy selection and grant reservation. Clock-failure notification may occur under this guard. Both waits move the guard into the condvar and reassign the returned guard before checking again. Returning an interval drops the guard before driver poll. |
| Driver | CPU callbacks run outside the state lock. Start accounting, pending commit and the cleanup eligibility test take separate temporary guards. The Boolean condition releases its guard before either branch, including before frame drop, local clear, context teardown and the handoff hook. A deferred exit retains the frame. |
| Cancel and wake | The request let-else and Registration.wake_by_ref let statement obtain an owned result before notify. Cancellation can interleave with Cleaning. The terminal commit excludes later acceptance. Local control cells remain dispatcher-local. |
| CompletionWait.poll | Waker clone precedes lock. Terminal check, timeout test and insert share a guard. The time callback runs **inside** it and the admitted caller passes Instant::now. Early return drops the later-declared guard before the cloned waker. Replacement explicitly drops the guard before the old waker and before arming a timer on the waiting queue. |
| Detach | CompletionWait.drop removes by key with a statement temporary, then drops the removed waker. Deadline drop uses its own timer key. Neither holds the completion lock while taking the timer lock. |
| Queue.settle | State.commit_dispatch takes the waiter map, sets Terminal, accounts for the permit and decrements outstanding under one guard. The let statement releases it before notify and consumed-waker calls. Each wake may acquire a queue again. Readiness and synchronous observers read execution with the same queue mutex. |
| Offload | BlockingPool workers serialize recv under their receiver mutex. Its statement ends before job invocation. The submitter drops the start guard before sending. The worker calls entry outside both guards, restores errno, then commits under the queue lock. The Boolean test releases before notification. Receipt polling and discard use separate short guards. |

On these routes there is no required nested acquisition of two queue
locks or of the receiver and queue locks. Internal policy computations,
timer reads and condition notification are distinct from polling a
future or calling a waker. Atomic terminal visibility here means the
mutex protects the whole transition. The driver writes its private result
before settlement. A readiness observation does not grant access to this
private array. There is no independent atomic readiness flag. The
test-only destination-waiting flag does not publish a result.

## Waiter ownership

For one key, serialize each non-expired poll and detach by the target
mutex. Serialize publication by that same mutex and place delivery later,
outside it. Track each cloned waker reference separately even when two
references would wake the same task. Across one or two polls the checker
enumerates 12 legal orders, excluding another poll after Ready. At every
cut each created reference is in exactly one of the map, publishing
thread, release obligation or consumed wake. Release records the ownership
decision at removal or replacement, without assuming the destructor
has finished at that cut. Delivery denotes transfer to the callback.
Publication empties the map, later polls observe Ready, and detach
cannot recall an already extracted waker. For instance a re-poll can
observe Ready before the old waker runs. No wake is required when the
key was removed before publication. No progress property follows from
enumerating completed orders.

The [independent oracle](../build/server/tests/synchronization_checks.py)
generates event permutations, computes each reference owner by its
registration interval and checks every cut. Z3 rejects missing or
duplicate ownership over the reported rows and finds witnesses for
three deliberately altered relations. This checks one bounded waiter
projection separately from the lifecycle products. It does not cover
all waiter counts, arbitrary polling histories, delivery fairness or
timer races.

## Focused evidence

All 16 focused Rust tests passed, including nine source mutations in
the new guard test. All 136 concurrent probe cases and eight hosted
executions passed. Both stores regenerated the expected receipts.

The [native probe](../build/server/tests/fixtures/synchronization.rs)
runs four controlled schedules and 64 simultaneous-start races at
each of Linux O0 and O3. An observer uses the synchronous timeout API.
The custom waker reads readiness on final destruction and checks terminal
visibility and rejected cancellation on wake. One schedule holds wake
open while another thread detaches. These are observations under real
threads, with no inference that every interleaving occurred.

The [ordinary MCP test](../build/server/tests/unified_retained_completion_e2e.py)
removes the synchronization component from a private receipt's model
hash and damages a separate timer receipt. It checks File and SQLite
reimport and repair, 12 then 14 reusable checks, and unchecked executions
of two packages at O0 and O3. Use the lifecycle report commands and
run the additional native probe with the same PYTHONPATH.

```sh
python3 -B draft/build/server/tests/synchronization_checks.py
```

All nine primitive statuses stay ASSUMED. The [individual gaps](implementation-074-lifecycle.md)
still require correct handle attachment, actual worker and wake routing,
visibility and platform synchronization semantics, clock and scheduling
behavior, and full polling and destructor correspondence. The observed
[double panic](implementation-074-grant-entry.md#destruction-implication)
still leaves Cleaning with a live grant. This work supplies neither
unwind recovery nor a new policy.
