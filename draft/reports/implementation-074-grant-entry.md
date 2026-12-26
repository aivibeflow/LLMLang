# Grant ownership at dispatch and terminal destruction calls

This extends [grant consumption](implementation-074-deferred-grant.md)
from `6e563abce236ccb1769652be7026d1a098585b40`. The
[checker](../src/server/completion_protocol/entry.rs) reads the
[task runtime](../src/server/native_local_tasks.rs) and
[policy methods](../src/server/heavy_policy.rs) used by the compiler.
It binds eight more method bodies and signatures, including the
Drop roles of ActiveTask and LocalAccess. It checks the existing
TaskLocals.clear and drive_pinned_on bodies under their earlier pins.

| Evidence | Digest |
| --- | --- |
| Additional methods | `2ff4f56701e71d1df6bd8461b998ed65a9e4424a72f62b7db3ab4aa10e29a9f0` |
| Previous model | `896836d46af18d66a7fc80325f2278cf803a74b4e49f375c6230e90d806d4100` |
| Extended model | `039f365856dadcc4978496c16a5da409893a75b1e9500cd85754843c4c5fc04b` |

## Entry implication

Assume exclusive access to a consistent state. Each ready index must
name a valid runnable slot, each heavy candidate must lack a permit,
and each existing policy grant must be represented in the policy's
live map. The grant counter must dominate every live ID. The lane,
policy and counters have their declared widths. The selected slot
must have room for one more u64 generation. The source uses expect
on generation exhaustion **after** reservation and queue removal.
These checks do not establish safe recovery from that panic.

The snapshot enumerates the ready queue before filtering out ordinary
slots. The recorded index is the original position, independent of task
number. On Linux x86-64 it round trips through u64 and usize.
Selection takes a minimum from the eligible set for this worker.
The proof needs membership and an unchanged queue, without any claim
about fairness, score computation or progress. The ordinary-task
preemption arm returns before heavy reservation.

The five mask bits in increasing order are policy at capacity, duplicate
task, duplicate worker, inactive fair group and exhausted ID counter.
All 32 combinations are checked in guard order. A successful reservation
increments the counter with checked addition and inserts the selected
task, worker and group under that ID. Rejections precede insertion.
Failure of policy selection or reservation sets clock_failed and can
transfer to dispatch_without_policy. No ownership assertion about a
subsequent fallback dispatch follows from the failed reservation.

A successful policy path also checks the lane limit, removes the
selected position, increments live, creates a permit, advances the slot
epoch and enters Running. The dispatcher attaches the returned ID
through running_slot on this interval. This supplies the entry link
for the prior settlement argument, conditional on preservation of the
slot and policy association until the matching handoff.

## Destruction implication

The non-deferred Ready path is checked as a complete ordered sequence
after the existing deferred guard. It takes and drops the frame,
clears locals, conditionally samples CPU, drops the active guard,
takes and drops the context, stores the result, runs the handoff hook
and calls settle. The guard's Drop restores the previous active pointer.
The result requires the corresponding live frame and context at entry,
ordinary Rust Option and drop semantics, no interference from callbacks,
and normal return through each step. A call to drop does not establish
what arbitrary user code freed. No cross-worker TLS theorem is implied.

For task locals, assume distinct successfully initialized keys with
their corresponding live values and no outstanding access. Initialization
records a key after the initializer returns inside get_or_insert_with.
The clear operation rejects a live borrow before sealing. Repeated
clear sees the seal and returns. Access after sealing is rejected.
The reverse iterator removes and takes one value before each drop
attempt. Assuming ordinary map and lock operations, unwinding enabled,
and panic payloads that can be retained and discarded safely, the
loop keeps the first panic, continues cleanup and then resumes it.
A panic in frame destruction, process abort, nested panic during
unwinding or failure inside a hook is outside the normal-return proof.

**Observed unwind boundary.** A temporary stackless frame installed
two local destructors that panic. Both ran in reverse order and the
first panic resumed. The active guard restored TLS during unwinding.
The slot remained Cleaning with a live grant and outstanding count one.
The driver did not publish a result or settle. The test catches the
panic outside the driver. No recovery or release policy was added.

## Focused evidence

All 14 focused Rust tests passed. The added mutation test rejects
12 changed projections and six unsupported syntax changes. Both
stores passed receipt replay with the expected reuse counts. All
eight hosted executions passed, as did the direct probe and the
previous deferred-completion probe at both optimization levels.

* [Independent checks](../build/server/tests/entry_checks.py) compare
  the mask cases with Z3 and reject five altered outcomes. They prove
  the fresh map update preserves a prior grant, check epoch and lane
  arithmetic, and check the induction step and empty base for the live
  prefix of locals. Substituting queue index zero, exhausting the
  generation or removing the first key instead of the last produces
  a counterexample. These are obligations over the extracted rules.
* [Direct compiled probe](../build/server/tests/fixtures/entry_drop.rs)
  runs at O0 and O3. Four driver paths cover normal return, cancellation
  after a poll, cold cancellation and the two-panicking-locals case.
  Other checks exercise queue reordering, stale settlement after
  redispatch, task and worker conflicts, full and inactive policies,
  duplicate settlement, the live-borrow guard and repeated clear.
  The three caught panics per level print expected diagnostics.
* [MCP replay](../build/server/tests/unified_retained_completion_e2e.py)
  uses File and SQLite with clean import, prior-model substitution
  and damaged timer cleanup. Both envelopes have recomputed integrity
  digests. The expected reuse counts are 12 then 14. The two normal
  packages run at O0 and O3 on each store. The separate probe supplies
  synthetic policy and panic cases. Native builds are unchecked.

All nine primitives remain **ASSUMED**. Synchronization, arbitrary
destructor semantics, external wake or I/O delivery, selection policy
correctness, scheduler progress and recovery from unwind remain open.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- \
  completion:: completion_protocol:: concurrency_checks::tests::completion --include-ignored
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
python3 -B draft/build/server/tests/entry_checks.py
python3 -B draft/build/server/tests/deferred_checks.py
python3 -B draft/build/server/tests/unified_retained_completion_e2e.py draft/build/server/target/debug/llmlang-server
```
