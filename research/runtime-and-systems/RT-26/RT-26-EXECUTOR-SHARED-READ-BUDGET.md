# Five-byte shared read budget on the native task executor

- **Registry study ID** `runtime-budget-settlement`
- **Research item** RT-26 · PLAN §5.2.1 · `EXECUTOR-SHARED-READ-BUDGET-01`
- **Status** Criterion c2 remains partial
- **Outcome** Supported within a native executor and research provider composition
- **Decision status** Existing [ADR-056](../../../draft/adr/056-resource-accounting-and-attribution.md) covers resource attribution
- **Historical baseline and current applicability review** `913e03e8319d1ef79e4f023215262eeb292a365b`
- **Evidence type** Executable and source review
- **Normative boundary** Exploratory evidence

## Problem and hypotheses

One shared logical read budget must cover work that remains active after a
cooperative cancellation request. The [cancellation model](RT-26-CANCELLATION-ACCOUNTING.md)
predicts that an outstanding three-byte reservation under a five-byte cap
leaves two available. Another three-byte request must be refused, including
after cancellation acknowledgment. A matching result delivering two bytes
consumes two of the original cap, releases the three-byte reservation and
leaves three available for new admission. Cancellation acknowledgment here
means the executor has recorded the request. The active poll can see that
request and return a normal terminal result under its documented policy.

This study tests that history on the maintained native executor using a
fixture-owned provider and a private pipe. It also probes whether the
ordinary movable-scope entry accepts a budget argument and reviews where that
executor makes its own admission decision. The exact predictions and
falsifiers were recorded before replay in the [preregistration](EXECUTOR-SHARED-READ-BUDGET-01/preregister.json).

## Completion criteria and evidence

| c2 test | Expected result or falsifier | Observed result and scope | Exact evidence and independent check | Remaining work |
| --- | --- | --- | --- | --- |
| A · Shared admission while A holds three bytes | B requests three twice, neither request changes credit or starts a read. Acceptance or a read on either request falsifies the fixture. | Both B requests were refused by the research provider at two bytes available. A ran as an actual native child. B never reached task submission. | [Ordinary package body](EXECUTOR-SHARED-READ-BUDGET-01/main.body.json), [native provider](EXECUTOR-SHARED-READ-BUDGET-01/provider.c) and archived [37](EXECUTOR-SHARED-READ-BUDGET-01/raw-37.json) and [91](EXECUTOR-SHARED-READ-BUDGET-01/raw-91.json) data. The independent credit oracle predicts zero reads and unchanged balances on both rows. | Repeat with an executor-owned quota and two independently submitted task requests. |
| B · Cancellation acknowledgment retains credit | The first cancellation request is accepted while A is active. A sees the request before its sole read. Any accounting change at acknowledgment or early completion falsifies the fixture. | The real scheduler accepted the request while A was held at the gate. A observed `Some(true)` before calling the provider read. Three bytes stayed reserved, zero were committed and two were available. | [Worker body](EXECUTOR-SHARED-READ-BUDGET-01/worker.body.json), [scope body](EXECUTOR-SHARED-READ-BUDGET-01/main.body.json) and the oracle’s zero acknowledgment delta. | Confirm retention in the maintained executor’s own provider authority, once available. |
| C · Matching result settles once | The sole POSIX read and native result both deliver two bytes. The wrong count and repeated claim must leave balances unchanged. Any additional spend, refund or read falsifies the fixture. | The child returned the actual two-byte count. The caller supplied that count to the provider after the native handle delivered it. Wrong-count and repeated settlement were refused. A second native take returned an error. B could reserve three bytes after settlement. | [Provider](EXECUTOR-SHARED-READ-BUDGET-01/provider.c), [scope body](EXECUTOR-SHARED-READ-BUDGET-01/main.body.json) and the separately derived `(−3,+2)` settlement delta in [check.py](EXECUTOR-SHARED-READ-BUDGET-01/check.py). | Repeat against maintained reservation identifiers and a typed provider receipt with wrong-identity and stale-scope controls. |
| D · Executor owns quota authority | Maintained task admission accepts and enforces a hard byte budget. Acceptance of the one-argument scope with an added limit would falsify the exact arity observation. A separate supported integrated entry would supersede this route’s applicability conclusion. | The added five-byte scope argument failed authoring with `ValidationFailed: task_run_movable_scope_i64: wrong thread argument count`. Maintained admission at the baseline checks queue openness and abort state. This leaves provider-owned quota enforcement in A–C. | [Recorded named refusal](EXECUTOR-SHARED-READ-BUDGET-01/raw-37.json), [pinned builtin contract](https://github.com/aivibeflow/LLMLang/blob/913e03e8319d1ef79e4f023215262eeb292a365b/draft/src/server/builtin.rs#L1344) and [pinned native admission](https://github.com/aivibeflow/LLMLang/blob/913e03e8319d1ef79e4f023215262eeb292a365b/draft/src/server/native_local_tasks.rs#L5270). | c2 stays partial. Observe reservation, competing refusal and terminal release through a maintained quota-aware executor entry. |

## Method and scope

`available = limit − reserved − committed` measures byte allowance.
Reserved bytes back a started operation. Committed bytes count delivered
logical data. The provider maintains one fixed shared-scope ledger for
both requests. It reserves A before native submission, uses a sequence
of atomic gates to hold the running child until after cancellation
acknowledgment, and starts its read only after the second refusal. The
caller waits for the native terminal result before calling settlement.
The provider also checks the delivered count against the independently
returned syscall count. The single pipe is prefilled with the two bytes
`OK`, its write end is closed, and the read requests three bytes.
`read` returns the two bytes and the native task returns that same count.
B is a competing provider request, attempted during A’s execution. After A
settles, the provider admits B and tears down B's unused reservation
without a second read. That teardown lies outside the archived trace.

```mermaid
sequenceDiagram
    participant Caller as Scope callback
    participant Quota as Research quota provider
    participant Task as Native executor and child A
    participant Pipe as Private Linux pipe
    Caller->>Quota: Reserve 3 of 5 for A
    Caller->>Task: Submit A and wait for its gate
    Caller->>Quota: Request 3 for B, refused
    Caller->>Task: Record A cancellation request
    Task-->>Caller: Cancellation request accepted
    Caller->>Quota: Request 3 for B again, refused
    Note over Quota,Task: A still holds 3 bytes, gate now opens
    Task->>Task: Observe its cancellation flag
    Task->>Pipe: Read at most 3 bytes through the provider
    Pipe-->>Task: Return 2 logical bytes
    Task-->>Caller: Deliver one native terminal result
    Caller->>Quota: Settle matching count once
    Note over Caller,Quota: Repeated settlement is refused, B can reserve 3
```

The executor owns scheduling, the cancellation flag and one-shot
delivery. The research provider owns quota arithmetic and pipe
mediation. The syscall supplies the actual bytes. The provider’s C
calls are trusted observation and fixture implementation boundaries.
The provider’s pipe counter counts calls through this one helper.
The ready poll and callback interleave via atomics and the native
result channel. Timeouts bound a failed or stuck run. There is no
measurement of OS-wide I/O, device traffic, resident memory or latency.

The [c1 C benchmark](RT-26-NATIVE-READ-ADMISSION-AND-RESOURCE-SYNTHESIS-2026-11-25.md)
reaches an actual OS `pread` with research quota arithmetic and pthreads.
The [cancellation model](RT-26-CANCELLATION-ACCOUNTING.md) isolates the
unsafe early-refund sequence. The [Linux read study](RT-26-LINUX-READ-CANCELLATION-2026-11-24.md)
isolates acknowledgment and OS completion. The current fixture connects
that cancellation history to an ordinary native movable-task artifact.
Using a prefilled pipe gives deterministic completion on the subject
task while leaving late device completion, delegated quota and cleanup
of parked operations for separate studies. The provider cannot grant
executor or kernel-wide authority. The [authority boundary study](RT-26-RESOURCE-AUTHORITY-BOUNDARY-2026-11-25.md)
describes the separate prerequisites for such enforcement.

## Reproduction

Run from a checkout with the pinned maintained source inputs and existing
prepared server, Boogie, Z3 and .NET paths set in the environment. The
[runner](EXECUTOR-SHARED-READ-BUDGET-01/check.py) verifies the prepared
server digest and checks that its recorded source
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` has identical checked server,
library and Cargo build inputs to the research baseline. It hashes the
helper sources, bodies, tool binaries, linked C archive and actual ELF.
The runner uses publish, author, verify, commit, reimport, install archive
and native build. Linux x86-64 optimization is on. The C archive uses C17
and `-O2`. Per-process execution limit is 15 seconds.

```sh
probe=research/runtime-and-systems/RT-26/EXECUTOR-SHARED-READ-BUDGET-01
PYTHONHASHSEED=37 python3 -B "$probe/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" > /tmp/shared-read-budget-37.json
PYTHONHASHSEED=91 python3 -B "$probe/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" > /tmp/shared-read-budget-91.json
python3 -B "$probe/compare.py" /tmp/shared-read-budget-37.json /tmp/shared-read-budget-91.json
```

Measurement environment was Linux 6.18.64, Python 3.12.14, GCC 14.2.0,
binutils 2.44, Rust 1.85.1, .NET 8.0.419, Boogie 3.5.5.0 and Z3 4.13.3.
Exact executable and source hashes are preserved in the per-run JSON.
Both native executions exited zero with empty standard error. Each
independently matched nine preregistered rows and one named authoring
refusal. The sample contains two deterministic runs, with one actual read
per run. Replay comparison requires the same committed, imported and
built snapshot within each run. Snapshot and ELF hashes differed across
runs and are recorded. Verification reported `ASSUMPTIONS_RECORDED`
and reimport reported `unchecked`. The retained scratch samples were
10,383,180 and 10,383,190 bytes. The event table and sequence diagram
communicate the result directly. No performance chart or timing
estimate follows from this sample.

## Results and decision boundary

| Claim | Evidence class | Applicability and falsifier |
| --- | --- | --- |
| R26-E1 · Cancellation acknowledgment and byte settlement are separable on the maintained task lifecycle. | Bounded executable observation | One active poll, one matching result and one research provider on Linux x86-64. Reordering the cancellation or admitting B while A holds three bytes would falsify the observed sequence. |
| R26-E2 · A provider-owned ledger can preserve the exact five-byte invariant across that history. | Independent finite oracle and executable observation | The event oracle computes sums from preregistered deltas independently of the C code. Double settlement, a missing acknowledgement, or an incorrect available balance would falsify it. The scope covers the fixed case and its two refusal controls. |
| R26-E3 · The selected movable executor entry offers no budget parameter or associated enforcement hook on this baseline. | Named authoring refusal and source inspection | Applies to the recorded declaration, arity validator and movable queue entry. An observed maintained quota-aware route for the same case would change the criterion’s disposition. |

A maintained quota adapter with exact task, scope and completion
identities is the missing observation for c2. The comparison to
[PLAN §5.2.1](../../../PLAN.md#521-hierarchical-resource-accounting-and-limits-rt-26)
and ADR-056 supports reporting this composed fixture and retaining the
open criterion. Stage 5 c1’s model and native research provider evidence
remain relevant. Worker, migration, delegation and metric coverage
belong to c3 and were outside this experiment.

## Quality-gate review

| Gate | Scoped assessment |
| --- | --- |
| Q1 · Traceability | Pass for this artifact. The preregistration names the plan criterion, pins the baseline and defines each falsifier. |
| Q2 · Inspectable method | Pass for the scoped fixture. Three canonical body templates, a C provider, archived JSON and replay commands expose both accounting and execution paths. |
| Q3 · Evidence classification | Pass for the scoped claims. The independent Python oracle and provider use the same fixed inputs. The oracle computes cumulative deltas and compares actual rows without calling provider logic. |
| Q4 · Falsifiers | Pass for the fixed history. Both refusals, incorrect completion, duplicate settlement, second native take and unsupported quota argument were exercised. Production quota integration, stale provider identity, resource failures, concurrent variants, migration, delegated attribution, sanitizer checks and other platforms were not run. |
| Q5 · Decision boundary | Pass for a partial disposition. The maintained quota authority gap remains explicit. Separate reviewer and rendered Mermaid review are pending. |
