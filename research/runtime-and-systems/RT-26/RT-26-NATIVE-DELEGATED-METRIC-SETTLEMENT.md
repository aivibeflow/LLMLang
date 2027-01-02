# RT-26 native task migration and delegated metric settlement

- **Registry study ID** `runtime-budget-settlement`
- **Criterion** `c3` · `RT-26-NATIVE-DELEGATED-METRIC-SETTLEMENT-01`
- **Status** Completed for the serial fixture. Broader c3 and the maintained c2 quota route remain open.
- **Outcome** Supported within a normal fixed-pair executor and a scoped research provider
- **Decision status** Existing [ADR-056](../../../draft/adr/056-resource-accounting-and-attribution.md), [ADR-057](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/057-resource-limits-and-policy.md) and [ADR-070](../../../draft/adr/070-scheduling-effect-contracts.md) boundaries
- **Baseline** LLMLang `a2bdd53425e67d6108182174f5cc1df7461d1a8b`, prepared Toolchain source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`
- **Evidence type** Native executable, raw provider observations and bounded structural comparison
- **Updated** 2026-12-19
- **Normative boundary** Research-only evidence for the observed executor and providers

## Problem and hypotheses

An operation can execute on a different worker from the task that requested it. After a task migrates, comparing its old and new worker clocks would combine unrelated clock origins. A short receive can also remove more data from a transport queue than it delivers. This study asks whether one ordinary migrated LLMLang task can preserve a fixture-scoped task and invocation identity through a real blocking offload, and whether those quantities and their accounting boundaries can be checked individually.

The [preregistered protocol](NATIVE-DELEGATED-METRIC-SETTLEMENT-01/protocol.json) defines a two-byte receive and a seven-byte datagram truncated into a three-byte buffer. Both complete through the maintained native executor. A separate wrong-invocation request, mismatched terminal value, repeated settlement and attempted restart after retirement must leave native effect count and budget state consistent.

## Completion criteria and evidence

| Criterion ID and observable test | Expected outcome or falsifier | Observed result and scope | Evidence and independent check | Remaining work and next test |
| --- | --- | --- | --- | --- |
| owner · Trace paired observations across migration and delegation | The two executing workers and the delegate are distinguishable. Own and delegated CPU must compose once per fixture owner. | Both cases observe origin, destination, distinct blocking worker and resumed destination under the same fixture task and invocation. | [Raw measurements](NATIVE-DELEGATED-METRIC-SETTLEMENT-01/raw-37.json) and [runner](NATIVE-DELEGATED-METRIC-SETTLEMENT-01/run.py). Python reconstructs each delta from the two same-thread observations and checks distinct worker roles and one inclusive sum. | Add maintained runtime-owned task/scope and dispatch-boundary observations, including cleanup and multiple active tasks. |
| quantities · Separate logical, resident, virtual and transport accounting | A capacity or metric conflation falsifies the scoped experiment. | The two cases deliver 2 and 3 bytes while dequeuing 2 and 7 bytes. Each maps 12,288 virtual bytes and samples one resident 4,096-byte page after one touch. | [Machine receipt](NATIVE-DELEGATED-METRIC-SETTLEMENT-01/evidence.json). The reference derives logical delivery from payload/capacity and independently checks the page-size and sample boundary. | Inspect additional providers and separate process, physical and wire metrics with explicit coverage. |
| settlement · Require a live matching fixture grant and exact completion | An incorrect invocation or result must consume no read or budget. Settling matched delivery moves the hold to confirmed spend exactly once. | Wrong invocation leaves the datagram queued. The wrong terminal value leaves the three-byte hold. Matching outcomes spend 2 or 3 logical bytes once. Both a repeated settlement and another exact-key offload after retirement are refused. | [Raw events and normalized results](NATIVE-DELEGATED-METRIC-SETTLEMENT-01/evidence.json), checked against a separately derived six-row ledger per case. | The research provider owns this serial quota. Exercise maintained authority, independent children, cancellation and stale cross-generation receipts before broader acceptance. |

## Prior art and alternatives

The [task-switch study](RT-26-TASK-SWITCH-ACCOUNTING-2026-11-25.md) compares logical events and OS context switches. The [migrating CPU study](RT-26-MIGRATING-TASK-CPU-2026-11-24.md) observes attributed work in a pthread harness. The [mapping study](RT-26-LINUX-MAPPING-RESIDENCY-2026-11-24.md) separates virtual mappings and sampled resident pages. The [socket study](RT-26-LINUX-SOCKET-BYTE-SETTLEMENT-2026-11-24.md) distinguishes copy from dequeue. This fixture combines the observations across one ordinary LLMLang migration and blocking receipt. The [shared read budget replay](RT-26-EXECUTOR-SHARED-READ-BUDGET.md) already covers a cancellation acknowledgment and a provider-ledger quota. This study adds offload and cross-provider observations while leaving that criterion's executor-owned grant requirement open.

A C-only helper could replay the metrics with handcrafted worker changes. This study uses the native task handoff and blocking pool. A test-controlled scope still supplies the task and invocation labels. The prepared runtime associates the blocking result with its internal task and invocation; the public receipt here exposes value and errno. It does not export an internal task generation that the fixture can independently inspect.

## Formal model and assumptions

The research provider holds three bytes from a ceiling of five. It admits its single effect only when the task and invocation match the live fixture grant. It uses a private Unix datagram socketpair and a three-byte receive buffer. Linux `recvmsg(MSG_TRUNC)` reports the whole dequeued message length. The caller's logical receipt is the number of bytes actually copied. The provider consumes the reservation once and charges the copied count, so `available = 5 − reserved − charged`.

A private three-page mapping is created during the same delegated C call. The first `mincore` sample is taken before a write, and the second after touching one page. `munmap` confirms release. This describes one descriptor and one mapping created in the fixture. Task, descriptor and invocation labels are test-controlled values with distinct generations for the scope control and positive cases.

```mermaid
sequenceDiagram
  participant O as Origin worker
  participant D as Destination worker
  participant P as Maintained blocking pool
  participant L as Research provider
  O->>O: Measure a same-thread bracket for task T
  O->>D: Native task handoff
  D->>D: Measure destination bracket for T
  D->>P: Submit offload with fixture invocation I
  P->>L: Admit matching live grant and receive one datagram
  P->>L: Sample mapping then unmap
  P-->>D: Deliver native receipt with logical byte count
  D->>D: Measure resumed bracket for T
  D->>L: Settle matched receipt once
```

The positive route is `task_run_movable_pair_i64` with an inert peer and one resource-changing task. It creates its blocking pool on the destination worker. The ordinary dynamic scope route refuses the offload after the same handoff, while leaving the private datagram queued and the provider hold intact. Source review identifies the absent blocking pool at the dynamic scope boundary. [Pinned runtime implementation](https://github.com/aivibeflow/LLMLang/blob/a2bdd53425e67d6108182174f5cc1df7461d1a8b/draft/src/server/native_local_tasks.rs#L5348)

## Experiments and method

- **Fixture:** [Ordinary bodies](NATIVE-DELEGATED-METRIC-SETTLEMENT-01/bodies.json), [C archive](NATIVE-DELEGATED-METRIC-SETTLEMENT-01/provider.c), pinned MCP helpers and cached server.
- **Tool versions:** CPython 3.12.14, GCC 14.2.0, Rust 1.85.1, Boogie 3.5.5 and Z3 4.13.3 on Linux x86-64. Exact source and tool hashes are in the receipt.
- **Expected output:** Exit 0 with one native dynamic-scope refusal and two fixed-pair cases. The provider's observed effect count is one per admitted case.

Authoring, verification, publication and native build use the ordinary MCP tools. The same published snapshot supplies the built artifact. The workspace verifier reports `ASSUMPTIONS_RECORDED` with exact provider imports and the native build reports `unchecked`. The native executable prints the exact delivered prefix, raw interval endpoints, worker IDs, queue lengths and transaction states. A separate Python reference computes the copied data from the payload, determines each accepted ledger transition, and adds same-thread deltas independently of the C aggregation. CPU clock values vary across runs and neither run has a performance acceptance threshold.

Use the pinned `LLMLANG_SOURCE_CHECKOUT` and `LLMLANG_SERVER_RESEARCH`. Set `BOOGIE`, `Z3`, `DOTNET_ROOT` and the matching Rust and .NET `PATH` entries.

```sh
study=research/runtime-and-systems/RT-26/NATIVE-DELEGATED-METRIC-SETTLEMENT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" \
    "$LLMLANG_SOURCE_CHECKOUT" "$LLMLANG_SERVER_RESEARCH" "$out" > "$out/raw-$seed.json"
done
python3 -B "$study/compare.py" "$out/raw-37.json" "$out/raw-91.json" > "$out/evidence.json"
jq -S 'del(.raw_run_variants)' "$out/evidence.json" > "$out/new-stable.json"
jq -S 'del(.raw_run_variants)' "$study/evidence.json" > "$out/archived-stable.json"
cmp "$out/new-stable.json" "$out/archived-stable.json"
python3 -B "$study/chart.py" "$out/raw-37.json" "$out/raw-91.json" "$out/cpu-brackets.svg"
```

## Results and evidence classification

| Provider quantity | Coverage and live check | Observed bounds and limits |
| --- | --- | --- |
| Task-side and delegated thread CPU | Three own brackets and one delegated bracket per case. Test-provided ownership labels follow the ordinary task and matching offload. The comparison checks thread identity and reconstructs nonoverlapping local brackets. | Samples cover fixture work inside the brackets. Dispatcher overhead, parked time, refusal-worker CPU and hard limits are outside scope. |
| Logical receive | Private descriptor, live three-byte hold, exact invocation and terminal receipt. The matching count is charged once, with 1 or 0 unused bytes released. | 2 or 3 logical bytes delivered, zero observed overshoot within the three-byte buffer. The grant applies only to this provider call. |
| Transport dequeue | The private AF_UNIX receive reports the full message length. Wrong and retired invocation attempts perform no additional receive. | 2 or 7 bytes removed. The seven-byte case exceeds the logical buffer cap by four dequeued bytes. There is no transport-volume grant in this fixture. |
| Virtual memory | Exact size of the fixture's successful anonymous mapping and positive unmap result. | 12,288 mapped bytes during the delegated call. No cover for process-wide address space, allocations or mapping budgets. |
| Resident memory | Two `mincore` samples for the same private range. | Zero resident pages initially and one resident 4,096-byte page after touch on both runs. No continuous resident bound or process RSS charge is inferred. |

The [seed 37](NATIVE-DELEGATED-METRIC-SETTLEMENT-01/raw-37.json) and [seed 91](NATIVE-DELEGATED-METRIC-SETTLEMENT-01/raw-91.json) samples agree on the derived worker roles, settled credit, exact bytes, read count and memory observations. The receipts retain the changing thread IDs, raw clock values and exact per-run artifact identities. The chart uses measured per-thread deltas over four cases. Its denominators are one execution of each two-byte/seven-byte profile per seed, with three own brackets and one delegated bracket per case.

![Observed own and delegated CPU brackets, in microseconds for the four replay cases](NATIVE-DELEGATED-METRIC-SETTLEMENT-01/cpu-brackets.svg)

### Negative results, rejected options and UNKNOWN

The dynamic scope control migrates to a distinct worker, then its offload returns `None`. The two-byte datagram stays queued, no read occurs, the fixture hold remains at three and recorded spend remains zero. This matches the pinned runtime initialization without the fixed-pair blocking pool. In the two positive cases an unrecognized invocation fails before measurement or I/O. The observed ledger preserves held capacity after the mismatched terminal value, including a wrong count that remains within the three-byte ceiling. A second valid-value settlement fails after the hold is retired. The final attempted restart fails without another read.

## Limitations and threats to validity

These are serial fixture cases using one resource-changing task at a time, an inert peer and an offload provider controlled by the test. CPU samples surround selected application work and a foreign call. They are not maintained dispatch/cleanup boundary observations. A native process build and a returned I/O value cannot establish runtime-wide quota admission, clock fairness or proof of an uninstrumented effect. Wire traffic, process RSS, overlapping reservations, other providers and targets, production authority and overshoot under realistic contention remain open. The dynamic-scope route and maintained quota API remain separate prerequisites.

## Decision boundary and traceability

The experiment gives bounded evidence for the c3 task migration, delegation and metric separation part of the [registry criterion](../../research-management/registry/stage-5.json). It supports distinguishing receipt-accounted logical consumption from wider process or device observations. Before marking c3 complete, verify maintained scope and invocation identities, complete dispatch and cleanup brackets, and live authority and provider bounds under concurrent workload and additional providers. It leaves c2 open for the maintained quota entry.

## Reproduction and quality-gate review

Q1 pass for exact Toolchain, bodies, archive and preregistration identities. Q2 pass for inspectable native callbacks, raw samples and a serial independent comparison. Q3 pass for separating application scope, provider observations, assumed imports and calculated aggregates. Q4 pass for the dynamic-scope and provider refusal controls. Q5 pass for the bounded c3 claim and explicit open gates. Hosted Mermaid rendering and independent reviewer sign-off remain pending.
