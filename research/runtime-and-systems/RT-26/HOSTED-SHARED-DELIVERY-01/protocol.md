# RT-26 · Shared read settlement through the hosted movable executor

Prospective HOSTED-SHARED-DELIVERY-01, base
`1971804039d9f3e81dbcfeb78aa61e2a79f63a50`.
[Stage 5 runtime-budget-settlement/c2](../../../research-management/registry/stage-5.json)
remains open. The accepted [scheduler](../../../../draft/adr/053-threads-coroutines-and-local-storage.md)
and [resource policy](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/057-resource-limits-and-policy.md)
decisions govern the host profile. No normative change.

> Run the five-byte shared-budget case through the executor. Refuse the competing three-byte request, retain credit on cancellation acknowledgment and settle the matching two-byte result only once.

## Question and execution route

Can the [hosted executor](../../../../draft/build/read-executor/README.md)
preserve the original grant from admission through cancellation and
logical delivery after actual worker migration and offload?
The [prior route census](../EXECUTOR-PRODUCTION-QUOTA-REACHABILITY-01/REPORT.md)
found a fixture boundary and no blocking context in the ordinary dynamic
scope. The [earlier executor trial](../RT-26-EXECUTOR-SHARED-READ-BUDGET.md)
supplied quota arithmetic outside the executor. This trial uses a
separately built release library with no fixture or test configuration.
The [client](client.rs) calls the public Rust host API only. The
[entry](../../../../draft/src/server/read_executor.rs) owns the root
and shared accounts, reserves before publishing the movable child and
enables a lazy blocking pool on the [dynamic scheduler](../../../../draft/src/server/native_local_tasks.rs).
The [queued read](../../../../draft/src/server/mediated_read.rs)
consumes the [ledger](../../../../draft/src/server/read_quota.rs)
start right on the provider thread. Only a task-bound channel can
return the waiter, completion handle and exact receipt to the owner.
No caller-supplied byte count can settle a receipt.

~~~mermaid
sequenceDiagram
    participant H as Scope owner
    participant E as Movable executor
    participant W as Blocking read provider
    participant P as External pipe controller
    H->>E: Submit A with maximum three
    E->>W: Transfer task and start bounded read
    H->>E: Attempt B then request cancellation in cancel arms
    E-->>H: Refuse B, acknowledge task cancellation
    H->>E: Attempt B again
    E-->>H: Still held
    P->>W: Supply two bytes only after second refusal
    W-->>H: Opaque completion via owner channel
    H->>E: Observe terminal task, retry B and try stale receipt
    E-->>H: Still held
    H->>E: Take exact result or discard
    H->>E: Submit fresh B and take it once
~~~

The diagram describes the cancellation arms. Task termination and read
disposition are different events. The host that submitted A retains
the right to claim the provider result even if the child is cancelled.
The normal control omits cancellation. The discard control drops the
child after observing the provider receipt. No branch interrupts the
kernel read. This test concerns strict logical admission for this
specific mediated host API. It makes no claim about unchanged SPG
stdlib reads, other native code, all-provider authority, device bytes,
CPU time, memory, hard cancellation or c3.

## Frozen roster and observations

Use the exact [plan](plan.json) and [runner](run.py). Each of two
counterbalanced rounds executes three arms (cancel and claim, normal
claim, cancel and discard) with plain and observed clients. One process
per case, 12 total, one shared release library. Both clients are ordinary
optimized external consumers. Only the observed client links
[read-call counters](observe.c) with GNU ld --wrap=read. The observer
identifies both pipe inodes across descriptor clones, forwards the
unchanged call to libc and records entry count, requested length,
Linux worker tid, return count and actual length. In a development
environment ptrace was unavailable. No process tracing is required.

For each case the Python parent retains the read ends of two fresh
anonymous pipes without reading them. It prefills B with BCD. A is
empty through the second sibling refusal. At each line the child
waits for parent acknowledgment. The parent obtains FIONREAD for both
pipes before acknowledging. It writes OK only at the release barrier.
At the first barrier A must have switched worker, started its provider
and parked the scheduler slot with a pending offload. The observed
client also waits for read-call entry before proceeding. This is
entry into the linked read boundary, not a kernel scheduling instant.
The independent pipe samples witness consumption separately from
logical delivery. The uninstrumented client tests whether the same
ledger history holds without the observer.

The stale receipt comes from a completed zero-byte read on /dev/null
in an earlier scope. It deliberately has the same numeric slot and
invocation as A. It must fail even when those labels match. The fresh
sibling later receives A's receipt before its own. No ownership
capability is manufactured in the checker.

## Required trajectory and falsifiers

| Barrier | Held | Spent | Available | Delivered operations |
| --- | ---: | ---: | ---: | ---: |
| Begin | 0 | 0 | 5 | 0 |
| A entered, B refused, acknowledgment and second refusal | 3 | 0 | 2 | 0 |
| A terminal, third refusal, stale receipt | 3 | 0 | 2 | 0 |
| A claimed and replayed | 0 | 2 | 3 | 1 |
| A discarded instead | 0 | 0 | 5 | 0 |
| Fresh B ready, A receipt rejected | 3 | 2 or 0 | 0 or 2 | 1 or 0 |
| B claimed and replayed | 0 | 5 or 3 | 0 or 2 | 2 or 1 |

In the last two rows the first value applies to both delivery arms,
the second to discard. Require capacity refusals on three fresh attempts,
one successful task cancellation acknowledgment then a refused duplicate
in each cancel arm, a cancelled task disposition only in those arms,
and an outstanding hold until the host actually takes or discards.
Require exactly one two-byte A read and one three-byte B read in each
observed case. Require B's three bytes still present before its final
admission in all cases. Require the two different receipt mismatches
to preserve the hold, successful claims to expose exact bytes and
repeated takes to fail without changing totals. The claims, replay and
discard steps derive from the actual result tokens. Fresh B uses slot 1
and invocation 5 after the three refused attempts.

[Audit](audit.py) reconstructs amounts and operations independently
from the roster and actual transitions. Require exact process, build,
input hash, case, event and byte agreement. Check that both worker
placements and the provider thread are distinct. Check paired signatures
across rounds and modes. Reject all 16 mutations changing omission,
duplication, event order, arm, observer evidence, early refund,
capacity verdict, stale claim, terminal disposition, peer claim,
double spend, discard, extra read, pipe depth, supplied bytes or
migration. Any contradictory measured result falsifies that prediction.
Failed prerequisite, missing record, timeout or accepted mutation is
inconclusive. Never exclude cases or substitute a replay. Retain all
errors. Report per-arm denominators, setup, subprocess times and total
cost including failed attempts. This is one workload with repeated
controls, with no speedup or independent-population estimate.

## Budget and reproduction

Wait for coordinator confirmation of the exact protocol commit on the
shared branch. Verify ref, commit and tree before measurement. Use
a clean detached checkout, an absolute fresh output path outside it,
Linux x86-64, Python 3.12, Rust and Cargo 1.85.1, GCC and GNU binutils.
Use available tools read-only with a private Cargo home. No external
crates, paid runners, network calls or installed services. Use exactly
one runner invocation with a 900 s outer limit. Setup uses three Git
checks up to 10 s each, five version calls up to 15 s each, one
locked offline release build up to 180 s, one observer compile up to
30 s and two client links up to 90 s each. Each process has a 30 s
alarm with 10 s internal waits. One independent audit up to 120 s.
No retries. Capture outer elapsed time, stdout, stderr and exit even
if the runner fails before producing raw.json. Stop on failure.
Publish any amendment before new collection.

~~~sh
set -eu
d=research/runtime-and-systems/RT-26/HOSTED-SHARED-DELIVERY-01
test "$(git rev-parse HEAD)" = "$PIN"
test -z "$(git status --porcelain)"
timeout 900 python3 -B "$d/run.py" "$PIN" "$OUT"
timeout 120 python3 -B "$d/audit.py" "$PIN" "$OUT/raw.json" > "$OUT/audit.json"
~~~

The [development tests](../../../../draft/build/read-executor/tests/host.rs)
use unrelated byte ceilings, channels, EOF and error controls. The
[example](../../../../draft/build/read-executor/examples/read_once.rs)
supports one real file read. Neither is a registered observation.
