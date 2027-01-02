# RT-26 cancelled delegated receive and delivery accounting

- **Registry study** `runtime-budget-settlement`, c2 and c3.
- **Experiment** RT26-CANCELLED-OFFLOAD-DELIVERY-01.
- **Baseline** `cb892961ffb18600f0ce3cfc7f08d733d96b3e1b`.
- **Evidence** Ordinary hosted Toolchain and native task, provider and process observations.
- **Decision status** Exploratory under [ADR-056](../../../draft/adr/056-resource-accounting-and-attribution.md), [ADR-057](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/057-resource-limits-and-policy.md) and [ADR-070](../../../draft/adr/070-scheduling-effect-contracts.md).

## Question and scope

The [shared read-budget replay](RT-26-EXECUTOR-SHARED-READ-BUDGET.md)
keeps a three-byte hold after cancellation acknowledgment. Its active
task can still return a two-byte read result. The
[migrating delegated metric replay](RT-26-NATIVE-DELEGATED-METRIC-SETTLEMENT.md)
adds a blocking-worker receive and separates copied bytes from queue
bytes consumed. It uses an uncancelled movable pair. The maintained
[executor test](../../../draft/src/server/native_local_tasks.rs)
`cancelled_offload_waits_for_worker_settlement` checks a cancellation
and cleanup boundary in Rust. It supplies neither actual data quantities
nor the ordinary Toolchain source-to-build boundary studied here.

This experiment uses an ordinary local `task_run_cancellable_pair_i64`.
The first task owns a noncopyable witness and awaits
`task_offload_i64`. The peer observes its maintained
`TaskCompletion` while the worker is stopped at a gate. The
research provider reserves three of five bytes for that invocation.
Both tasks run on the same local executor thread. The receive is
delegated to a distinct pool thread. The peer attempts two separate
three-byte reservations through the provider before the gate opens.
The four cases independently vary cancellation and datagram size
according to the [preregistered protocol](CANCELLED-OFFLOAD-DELIVERY-01/protocol.json).

Here **dequeued** means bytes removed from the private socket queue,
**copied** means bytes placed in the worker's private three-byte
buffer, and **delivered** means the logical payload and count that
the awaiting source actually obtains from a successful receipt.
The exact payload is carried as byte fields in the I64 receipt. The
provider records a separate observation when the awaiting task sees
that receipt. Its own copy and transport observations precede the
ordinary task's terminal outcome.

```mermaid
sequenceDiagram
    participant A as Local awaited task
    participant B as Local peer and completion observer
    participant W as Blocking worker and research provider
    A->>W: Start offload with a three-byte hold
    W-->>B: Entered; wait for release gate
    B->>W: Competing three-byte request refused
    B->>A: Request cancellation in the selected cases
    B->>B: Observe pending TaskCompletion
    B->>W: Competing request still refused
    B->>W: Release gate
    W->>W: Receive one datagram; record copy and dequeue
    alt Uncancelled execution
        W-->>A: Resume with exact packed receipt
        A->>W: Record delivered payload and count
    else Cancelled execution
        W-->>A: Worker finishes; awaiting body does not resume
    end
    A->>A: Destroy owned witness
    A-->>B: Terminal readiness after cleanup
```

The normal and cancelled cases share the actual provider receive.
Their task-visible terminal receipts and permissible accounting
updates differ. The diagram describes the observed local profile,
with the provider-owned ledger separate from native scheduling.

## Results

| Datagram bytes | Cancellation acknowledged | Queue bytes removed | Bytes copied | Logical bytes delivered | Held / charged / available after attempts |
| ---: | --- | ---: | ---: | ---: | --- |
| 2 | No | 2 | 2 | 2 | 0 / 2 / 3 |
| 7 | No | 7 | 3 | 3 | 0 / 3 / 2 |
| 2 | Yes | 2 | 2 | 0 | 3 / 0 / 2 |
| 7 | Yes | 7 | 3 | 0 | 3 / 0 / 2 |

![Dequeued, copied and delivered byte counts across the four ordinary task cases](CANCELLED-OFFLOAD-DELIVERY-01/bytes.svg)

All eight fresh process cases across two replays record exactly
one receive. The peer's first and second admission requests see
three held, zero charged and zero reads. Both requests fail in
the research provider. In the cancelled cases the second request
follows the acknowledgment and a yield. The real completion view
remains pending and the owned cleanup has not begun. Worker
completion precedes owner cleanup and terminal readiness in all
four cases per replay. The application observes two actual host
thread IDs per process, with receive start and finish on the
delegate and the submitting task, competing peer and cleanup on
the local executor.

Without cancellation the matching receipt settles exactly once
with charge 2 or 3. A wrong invocation, a wrong packed receipt,
and a repeated settlement all refuse. With cancellation the
pair reports `None` for the awaiting task and there is no
delivery marker. The copy and dequeue counts still reflect
the worker's actual successful receive. Passing the worker's
packed receipt alone to the research ledger cannot discharge
the hold. The experiment stops with that credit still held.
The fixture does not model later authoritative disposition,
post-process persistence or a refund protocol. This preserves
the distinction in ADR-057 between copying data internally and
delivering it to the awaiting caller.

The [raw samples](CANCELLED-OFFLOAD-DELIVERY-01/evidence-37.json)
and [second seed](CANCELLED-OFFLOAD-DELIVERY-01/evidence-91.json)
retain both endpoints of one same-thread CPU bracket around
`recvmsg` per execution. Across eight brackets the observed
delegate delta is 4,721–9,242 ns. These samples cover the
observer's receive bracket, excluding its wait gate and executor
or cleanup accounting. The experiment measures no resident,
virtual, system-wide or wire-traffic total. It does separately
identify logical delivery and queue removal, whose difference
ranges from zero to seven bytes over the four admitted cases.

## Applicability and reproduction

Use ordinary Linux x86-64 Toolchain server, the
[prepared runtime environment](RT-26-NATIVE-DELEGATED-METRIC-SETTLEMENT.md#experiments-and-method),
CPython 3.12.14, GCC 14.2.0 and Rust 1.85.1. The
[runner](CANCELLED-OFFLOAD-DELIVERY-01/check.py)
pins source paths and exact binaries, compares the stored
[body records](CANCELLED-OFFLOAD-DELIVERY-01/bodies.json),
and checks ordinary verified, committed, imported and built
package identity for each session. `ASSUMPTIONS_RECORDED`
contains the two imported C provider subjects and the native
build reports `unchecked`. The [archive source](CANCELLED-OFFLOAD-DELIVERY-01/provider.c)
creates only private datagrams and bounded local process data.

```sh
study=research/runtime-and-systems/RT-26/CANCELLED-OFFLOAD-DELIVERY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --checkout "$PWD" \
    --server "$LLMLANG_SERVER_RESEARCH" > "$out/evidence-$seed.json" || exit 1
  python3 -B "$study/audit.py" "$study/evidence-$seed.json" "$out/evidence-$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$out/evidence-37.json" "$out/evidence-91.json" \
  --chart "$out/bytes.svg" > "$out/summary.json"
cmp "$study/bytes.svg" "$out/bytes.svg"
```

The [separate audit](CANCELLED-OFFLOAD-DELIVERY-01/audit.py)
independently rederives the packed receive, ordered phase
checks, grant balances and duration ranges. Exact build
identities, opaque host thread IDs and CPU values vary in the
raw samples. All stable observations agree. The chart uses
bytes, one data point per quantity and case, and the
[summary](CANCELLED-OFFLOAD-DELIVERY-01/summary.json) preserves
the distinct timing data and replays. The chart and workflow
were checked locally. Hosted rendering and human review were
not performed.

Both [registry criteria](../../research-management/registry/stage-5.json)
remain open. The ordinary executor supplies scheduling,
cancellation, cleanup and readiness. An external test provider
supplies the budget, invocation label and charging logic. The
fixture uses no task migration or runtime-wide accounting
identity. A stronger check would bind the delivery disposition
and worker identity to a maintained task/scope and grant receipt,
run the same cancellation and competing admission in that
authority, and observe reconciliation of the retained hold.
