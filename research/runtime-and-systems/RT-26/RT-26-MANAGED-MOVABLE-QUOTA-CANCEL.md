# Managed read credits across movable delivery and cancellation refusal

- **Registry study** `runtime-budget-settlement/c2,c3`
- **Experiment** `MANAGED-MOVABLE-QUOTA-CANCEL-01`
- **Status** Three maintained test-host routes exercised; full criterion remains open
- **Outcome** Supported within scope
- **Baseline** `ad8b3581c1f4bf499921d878af320ab6bb0d26ca`
- **Updated** 2026-12-20
- **Evidence type** Ordinary published stdlib with maintained scheduler, quota ledger and hosted adapter
- **Decision status** Bounded research under [ADR-056](../../../draft/adr/056-resource-accounting-and-attribution.md) and [ADR-057](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/057-resource-limits-and-policy.md)

## Question

Can a maintained host associate exact movable task identities with an actual two-byte partial read under a five-byte shared ceiling, and keep the pending three-byte reservation after a cancellation acknowledgement? Which executor entries support the combination of movement, delegation, and cancellation?

The [shared read-budget replay](RT-26-EXECUTOR-SHARED-READ-BUDGET.md) derives that schedule using a research provider. The [ordinary admission-credit replay](EXECUTOR-ADMISSION-CREDIT-01/REPORT.md) separately shows that native task admission is not a byte-quota check. Here the Rust harness uses the maintained [native task executor](../../../draft/src/server/native_local_tasks.rs), [read quota ledger](../../../draft/src/server/read_quota.rs), and [managed test-host adapter](../../../draft/src/server/mediated_read.rs). The adapter is gated by `cfg(all(test, llmlang_managed_read_fixture))`. It binds its private provider grant to an actual executor-owned task identity. The underlying read is the normal compiled stdlib `read_exact` export over private regular files. The experiment uses no replacement executor, custom quota ledger or production change.

The host adapter and callbacks already have maintained integration tests in [the mediated read fixture](../../../draft/build/server/tests/fixtures/mediated_sync_read.rs). Those cover a pinned cancellation with a reserved partition, and a movable fixed pair whose owner eventually consumes the receipt. This experiment matches a shared five-byte ceiling with a paired cancellation observation and checks the different failure on the real dynamically admitted movable scope. In particular, the [frozen protocol](MANAGED-MOVABLE-QUOTA-CANCEL-01/protocol.json) was amended before measuring to account for source applicability. The normal dynamic movable scope passes no blocking pool to either worker, while the movable fixed pair enables destination offload and has no ordinary cancellation owner handle.

## Method and falsifiers

The first holder requests three bytes. The delegated worker reads from an exact two-byte file. It signals that the read reservation has started and blocks until the sibling obtains its refusal or the scoped controller records cancellation. The independently admitted sibling first requests three bytes. There is only space for two while the original reservation is held, so the provider admission must refuse and issue no callback. The pinned arm tests this both before and after cancellation acknowledgement. A declined invocation remains denied. After terminal settlement a fresh sibling invocation returns three bytes from a separate exact file.

The movable pair migrates the holder before delegated work. The test uses its stable task identity to bind permissions and rejects a sibling's attempt to bind that identity. The pinned pair cancels a pending delegated read. The worker still physically supplies a two-byte prefix under `UnexpectedEof`, but the owning task cannot consume it. The dynamic movable scope admits and migrates a child, then observes that requesting offload creates no worker or lasting reservation. After its initial `OffloadUnavailable`, the identical invocation returns `NeverStarted` from the actual quota ledger.

```mermaid
flowchart LR
    R["Same published read_exact and five-byte shared ceiling"] --> M["Movable fixed pair: migrate, delegate, deliver"]
    R --> P["Pinned cancellable pair: delegate, acknowledge, discard"]
    R --> S["Dynamic movable scope: migrate but refuse offload"]
    M --> B["Sibling refused with three reserved; fresh request after settlement"]
    P --> B
    S --> N["No provider call and same invocation recorded NeverStarted"]
```

The trace compares exact worker IDs and quota snapshots. Any early release after acknowledgement, incorrectly admitted sibling callback, duplicate delivery, wrong polling worker relationship or unexpected scoped provider execution would invalidate the claimed result. The independent audit also mutates copies of each trace to confirm rejection of early credit refund, recording a delegated operation on the task-side worker, and double delivery.

## Results

| Maintained test-host route | Provider bytes read | Logical bytes and deliveries | Observable limit |
| --- | ---: | ---: | --- |
| Movable fixed pair | 5 | 5 bytes in 2 deliveries | 3 bytes held excludes the first competing three-byte request; the duplicate delivered invocation has no read |
| Pinned cancellable pair | 5 | 3 bytes in 1 delivery | Hold remains 3 after acknowledgement; both competing attempts fail; the cancelled prefix is discarded |
| Dynamic movable scope | 0 | 0 bytes in 0 deliveries | Migrated child receives `OffloadUnavailable`; same invocation becomes `NeverStarted` |

The movable path spends two bytes for the partial result before the sibling starts and finishes at five. The pinned path releases the three-byte hold once the already-started read has completed, keeps zero spend for its discarded prefix, and finishes at three after the sibling result. The two successful sibling calls each emerge from newly submitted provider invocations. Neither retry on a declined reservation nor the delivered-result retry starts another operation. The person invoking cancellation releases no credit. The exact triggering distinction is whether the originating task consumes the receipt.

The movable pair uses two actual polling threads. Each provider callback runs on a different OS thread from its owning polling worker. The pinned pair runs its task code on one polling thread and its provider callbacks on a distinct thread. The scope compares original and migrated polling threads with the distinct controller and proves no provider callback executed there. The observations account for the two small fixture files at the application read boundary. They do not estimate disk or device traffic, worker CPU admission, or process-wide memory. A table suffices for the three exact outcomes.

| Criterion | Bounded contribution | Remaining condition |
| --- | --- | --- |
| c2 · Five-byte reservation, refusal, cancellation acknowledgement, and one-shot settlement | The maintained test-host adapter and ledger exercise those observations on actual admitted tasks. The compositional movable dynamic entry fails closed and leaves exact `NeverStarted` evidence. | A supported deployment entry that can both own a cancellation handle and run the delegated read after migration is still missing. |
| c3 · Stable task and delegated effects | The managed binding uses actual task identity. Exact native thread relations and provider/read-to-delivery attribution are checked. | Full worker interval accounting, limits, virtual and resident measures on this same route, and broader operator/transport coverage remain open. |

## Reproduction

The prepared server was built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` and is pinned by the [protocol](MANAGED-MOVABLE-QUOTA-CANCEL-01/protocol.json). The compared server, library, and package inputs match the baseline except for the server README. The normal stdlib snapshot is version 0.9.42, ID `eee98608ddb8b3ee84c2617287605ecc103c93b2fb2907688598dc752a1e1b2f`, with its transitive package pins recorded in each receipt. The environment uses Rust 1.85.1, CPython 3.12.14 and Linux x86-64 6.18.64. The [runner](MANAGED-MOVABLE-QUOTA-CANCEL-01/check.py) imports the published package graph through the ordinary Toolchain and links the [research trace harness](MANAGED-MOVABLE-QUOTA-CANCEL-01/fixture.rs) against the exact result. It includes the three runtime source modules unchanged.

Both seeds exercise native O0 and O3, for twelve host runs of the three specified cases. The [seed 37](MANAGED-MOVABLE-QUOTA-CANCEL-01/replay-37.json) and [seed 91](MANAGED-MOVABLE-QUOTA-CANCEL-01/replay-91.json) receipts preserve thread-role IDs, exact artifacts and 30 event rows per optimization. The [independent audit](MANAGED-MOVABLE-QUOTA-CANCEL-01/audit.py) allows changing thread and artifact identities but reconciles all thread relationships, byte totals and ordered transitions.

```sh
study=research/runtime-and-systems/RT-26/MANAGED-MOVABLE-QUOTA-CANCEL-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" > "$out/$seed.json"
done
python3 -B "$study/audit.py" "$out/37.json" "$out/91.json"
```

The diagram was inspected against the checked flow. Hosted rendering was not tested. No runtime guarantee changes, and no general production enforcement claim follows from this test host.
