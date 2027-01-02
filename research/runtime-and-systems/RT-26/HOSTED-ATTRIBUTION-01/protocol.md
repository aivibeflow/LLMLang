# RT-26 · Attribution across migration, a queued start and live revocation

Prospective HOSTED-ATTRIBUTION-01 for
[runtime-budget-settlement/c3](../../../research-management/registry/stage-5.json).

## Amendment 3 · Main ancestry before measurement

This amendment supersedes only the ancestry and PIN selection below.
Use the published commit adding this section as PIN. Its direct parent
must be the replayed protocol, with the replayed implementation and
main as successive parents. Require coordinator approval of PIN and
verify its reachability from shared research staging before measuring.

| Step | Original commit | Replay commit | Identical Git tree |
| --- | --- | --- | --- |
| Base | `b307498fc398b81221df6a74e252b648e6c8c312` | `a059d732f4d629e09a2e4cf010a732895e943311` | `0200659cf91461857f56fea887d37d481648044a` |
| Implementation | `f933efecf20067e529f784ced5f4009a4bc7d195` | `a160c4aa2a3b3b8f7373b8caf5b57888bb03031b` | `7ae013e3349cd7329538266321464f21700ae556` |
| Frozen protocol | `b1e3379042171402407faecd8485e152e7791fab` | `70dc84c32956c30d5b35d0691510d5449b83a4b5` | `647fcae9291edbd2675dfe7f8ba562754e210d46` |

Each pair must resolve to the listed tree. Only this file may differ
between the replayed protocol and PIN. This preserves every measured
input, test, checker, arm, budget and decision rule. Record PIN and its
own tree in new receipts. No measurement preceded this amendment.

## Amendment 2 · Original registration

Amendment 2, before measurement. Preserve the original roster and gates
from `b307498fc398b81221df6a74e252b648e6c8c312`. The implementation
parent is `f933efecf20067e529f784ced5f4009a4bc7d195`. Use the published
amendment commit as PIN, including its exact client, probe and scripts.
Require coordinator approval of that SHA and shared-branch verification
before the first run. An isolated publication alone does not authorize it.

> Trace worker intervals and delegated effects to stable task identities. Separate logical, resident, virtual and transport measures and record coverage, live authority checks and overshoot bounds for each provider.

The [earlier CPU brackets](../RT-26-MANAGED-QUOTA-CPU-BRACKETS.md)
left actual task intervals outside their coverage. The
[shared delivery trial](../HOSTED-SHARED-DELIVERY-01/REPORT.md)
tested logical settlement. Here three movable tasks use one
[host executor](../../../../draft/build/read-executor/README.md)
and two blocking workers. Can we account for every active interval
through cleanup, including delegated work, while a queued provider
loses its start right? Follow
[ADR-056](../../../../draft/adr/056-resource-accounting-and-attribution.md)
and [ADR-057](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/057-resource-limits-and-policy.md).
No language change or general deployment claim.

## Frozen experiment

The [plan](plan.json) specifies two opposite orders of eight arms
crossed with two clients. Each of the 32 fresh Linux processes runs
three invocations. One offline release library from the published
commit serves both builds of the [external consumer](client.rs).
Plain uses the public trace API. Probed also links a local
[forwarding observer](observe.c). Both use the same inputs.
The parent [runner](run.py) creates three anonymous Unix stream
pairs and keeps independent descriptors. It supplies nonoverlapping
slices of the pinned read_executor.rs at byte offsets 0, 1600 and
2600 with lengths 1553, 911 and 1063. It preloads only B and
samples all three queues with FIONREAD at both barriers and exit.

~~~mermaid
sequenceDiagram
    participant H as Owner
    participant P as Socket parent
    participant W as Two provider workers
    H->>W: Start A and C on empty streams
    H->>W: Queue B with data waiting
    H->>H: Check pending B and apply arm
    H->>P: Barrier C
    P->>W: Supply C only
    W->>W: Finish C and check B on freed worker
    W->>H: C result and B result or denial
    H->>P: Barrier A with A still held
    P->>W: Supply A
    W->>H: A result
    H->>H: Claim or discard and inspect balances
~~~

Use process case, stream generation, invocation and scheduler slot.
A, C, B receive slots 0, 1, 2 and invocations 1, 2, 3. Grant 1
covers all except C in the rate arm, which uses separate grant 2
so C can occupy the other worker. Each task first runs on source,
migrates to destination and parks on an actual blocking job.
A and C hold 32768 and 16384 bytes. B has 24576 bytes of logical
credit with no provider start yet. The shared scope therefore holds
73728 at the first barrier. Only the trusted host issues grants.
No handle used for measurement can cause a policy action.

| Arm | Change from cancel and claim | B outcome |
| --- | --- | --- |
| normal | Omit A cancellation | Grant |
| cancel | Acknowledge A cancellation once and refuse duplicate | Grant |
| discard | Drop A after terminal receipt | Grant |
| memory | Limit staging to 49152 | Staging refusal |
| transport | Limit dequeue to 49152 | Transport refusal |
| revoke | Revoke once and reject duplicate before C release | Revoked |
| expiry | Set lifetime to 5 s and wait 5.2 s while B is queued | Expired |
| rate | Require 60 s between starts on grant 1 | Rate refusal |

Default staging and transport ceilings are each 73728 bytes,
lifetime 90 s, spacing zero. All non-normal arms cancel A. The
first two grants to start have no input until the parent supplies
it. After C finishes, 32768 bytes remain reserved for A on grant 1.
B would bring staging to 57344 and committed plus reserved transport
to 58255 in the single-grant arms. Require simultaneous peak 57344
on success, 49152 on shared denials, or 32768 and 16384 separately
for rate. Do not add unrelated peaks. A denial must leave all 1063
bytes queued and return PermissionDenied with zero delivered bytes.
It still counts as one operation when claimed. Acknowledgment,
revocation and expiry cannot release A early.

## Attribution, authority and limits

The [scheduler](../../../../draft/src/server/native_local_tasks.rs)
keeps one private observer on the actual frame. Each dispatch starts
after context installation and stops before restoration, including
the terminal dispatch through frame destruction and local cleanup.
The [adapter](../../../../draft/src/server/read_meter.rs) brackets
the delegated closure separately on its own thread. Include the
start check even on denial. Sum same-thread CPU deltas in ns per
task. Add its one delegated interval once for an inclusive total.
The sum across the three children is a covered subtotal. Exclude
owner work, queue waits, dispatcher work outside the brackets,
native job setup, worker teardown and unrelated OS work. Clock
and probe overhead within brackets remains included. No subtraction
across distinct thread clocks.

| Provider and unit | Authority and enforcement point | Maximum excess for declared domain |
| --- | --- | --- |
| Logical delivered bytes | Root and child ledger reserve before publication, recheck before delegation and settle matching receipt once | 0 bytes |
| Unix stream bytes dequeued | Under the grant mutex reserve maximum plus outstanding and spent before provider start, charge exact returned length | 0 bytes |
| Live staging bytes | Same start lock, require room for all outstanding maxima through release of initialized buffer | 0 logical staging bytes |
| Duration, spacing, revocation | Check monotonic age, prior start and live grant at serialized provider admission | 0 disallowed admissions after cut, no completion deadline |
| Worker and delegated CPU ns | Internal observer only, no CPU grant or stop action | Unknown, no finite bound |
| Addressable buffer span in bytes | Observe live Vec capacity while provider owns it | No virtual memory limit |
| Resident bytes | Sample full aligned interior pages via mincore after read | No residency limit or continuous coverage |

For the three strict byte rows the invariant is spent plus held
at most ceiling, with spent zero for live staging. A permitted
start adds at most remaining room. Returning at most the reservation
can only maintain or reduce this sum. No read exceeds the supplied
slice. Closing a grant leaves at most its already active reservations
in flight. This is an admission guarantee. It does not bound time to
completion, wire bytes, process RSS, mappings outside the vector,
address space overhead, payload copies, scheduler memory or allocator
retention. Virtual span means the contiguous addressable byte range
of the live staging allocation, without rounding it to process VMAs.
The sampled span excludes partial boundary pages. The observer can
sample at a slightly earlier instant. Require both samples within
the same full-page span, without assuming they are equal. No CPU,
residency or virtual memory limit can be requested through this API.
Only the owner can revoke. There is no asynchronous handler that
may raise limits. Raw file access and unchanged SPG stdlib routes
remain outside all three strict guarantees.

## Additional grant coverage gate

The [host adapter](../../../../draft/build/read-executor/README.md)
now exposes per-grant staging coverage. T08/T10/T13 host integration
can use these counters to distinguish concurrent capacity from cumulative
initialization and page observations. A range check alone could accept
a plausible but incorrect resident count. Before relying on the counters,
require all of the following in addition to the original gates.

* Wait until the actual A and C buffers are registered. Require 49152
  live bytes at the first barrier (32768 and 16384 on separate grants
  for rate), 32768 on the main grant at the second and zero at exit.
  Each generation's peak must match its predicted staging peak here
  because these exact u8 buffers have capacity equal to their maxima.
* Reconstruct initialized, successfully sampled and resident byte
  totals separately from the invocation records for each grant.
  Require no missing sample for these sizes and no contribution from
  a denied B. Count reused pages per read, without inferring process RSS.
* In probed clients forward the provider's own mincore call. Match its
  address and length to the full interior of the preceding read on that
  worker. Independently count the returned low bits in C. Require the
  resulting probe (result marker -2) between read return and provider
  exit, equal to the Rust trace for that exact sample. Keep the earlier
  separate sample as a range check. Both rely on Linux mincore semantics.
  These checks do not verify allocator overhead or kernel correctness.

A mismatch blocks use of the grant summary for this workload. Keep
the underlying events and diagnose the first divergent boundary before
expanding coverage. Success qualifies only this adapter and workload.

## Check and falsification

The [independent checker](audit.py) derives bytes from Git, checks
the tool and build receipts, all cases in order, slot and grant
identities, exact payload hex on claims and duplicate take failures
via the client's exit. Require A and C to use separate workers and
B to use C's freed worker. Both worker threads must differ from
the two dispatch threads. Require one cleanup per task, at least
two earlier dispatches, one service interval, known nondecreasing
clock endpoints, positive totals and no overlap on the same thread.
Match all thread CPU timestamps in probed clients against the link
observer. Each successful socket must have one forwarded read with
the right maximum and return length within the corresponding service
interval. Denials must have none. Require the parent queue depths,
release records, logical balances and provider totals to agree.
Discard reduces logical spend by 1553 relative to cancel without
reducing consumption. No permitted take may settle twice.

Reject all 27 checker alterations covering omission, duplication,
order, arm, queue depth, missing service, grant, owner, worker,
CPU, provider, cleanup, decision, staging, virtual span, residency,
transport, logical charge, response bytes, clock witness, hold and
revocation, peak, sampled coverage, pending capacity, missing-sample
count and a page-aligned but wrong resident witness. Any contradictory observed trajectory falsifies that
prediction. Missing data, failed setup, unavailable required clocks
or samples, timeouts or accepted mutations are inconclusive. Retain
all failures without replay. Compare modes and reversed orders by
arm on exact decisions, delivery and transport. Report per-task
and per-provider subtotals, missing coverage, all denominators,
setup, individual client intervals and total cost. CPU magnitudes
are descriptive. One workload with repeated controls supplies no
population uncertainty estimate or speed comparison.

## Publication and budget

Wait for confirmation of the exact published SHA and verify its
tree in a clean detached checkout. Use Linux x86-64 with 4096-byte
pages, Rust and Cargo 1.85.1, Python 3.12, GCC and GNU ld. Use
a private Cargo home and fresh absolute output path outside the
checkout. No external dependencies, services or network. One runner
under 1500 s, including three 10 s Git calls, five 15 s version
calls, a 180 s build, a 30 s C compile, two 90 s links and 32
processes with 30 s alarms. One audit under 180 s. Preserve outer
commands, elapsed time, stdout, stderr and exits even on failure.
Stop on failure. No retries or exclusions. Publish any amendment
before a new series.

~~~sh
set -eu
d=research/runtime-and-systems/RT-26/HOSTED-ATTRIBUTION-01
test "$(git rev-parse HEAD)" = "$PIN"
test -z "$(git status --porcelain)"
test "$(getconf PAGESIZE)" = 4096
timeout 1500 python3 -B "$d/run.py" "$PIN" "$OUT"
timeout 180 python3 -B "$d/audit.py" "$PIN" "$OUT/raw.json" > "$OUT/audit.json"
~~~

The [development tests](../../../../draft/build/read-executor/tests/streams.rs)
exercise different limits, payloads and topology. They provide no
registered measurements.
