# Ordinary movable-child admission under the five-byte workload

**Registry study** `runtime-budget-settlement` · criterion c2 · `RT26-EXECUTOR-ADMISSION-CREDIT-01`\
**Baseline** LLMLang `489f4f227125481d5ae194185a82c8ef04a6b109` · prepared source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`\
**Status** Actual ordinary executor admission and settlement observations, with c2 open\
**Updated** 2026-12-20

## Question and exact boundary

The [shared-budget replay](../RT-26-EXECUTOR-SHARED-READ-BUDGET.md) ran a native child under a research-owned five-byte ledger. A reserved three bytes, so the provider refused a second request for three before and after A's cancellation acknowledgment. The provider refused B before task submission. This experiment asks what the maintained movable-child entry actually does when B is submitted as an independent computation in the same ordinary scope while A is still active.

The [protocol](protocol.json) fixes the same three-byte A request, its two-byte `OK` result and the competing three-byte request. The ordinary artifact uses a second prefilled pipe with `XYZ`, a controlled A gate, and no implementing ledger. The five-byte amount is the separate comparison reference. A uses ordinary `task_switch_worker` before waiting at its gate, leaving the Source lane able to run B. The [C observer](probe.c) checks that B actually polls on A's original thread and that A migrated to a different thread. It validates the real POSIX bytes and counts but does not authorize admission. The [canonical package](bodies.json) submits each child through the published native builtin, checks real cancellation and completion handles, and claims A's terminal result through the ordinary one-shot operation.

## Completion criteria and evidence

| c2 distinction | Archived and repeated research-provider reference | Maintained ordinary executor observation |
| --- | --- | --- |
| Competing three-byte request | B is refused both before and after acknowledgment. Available credit is two while the original three are reserved. | B is submitted as a separate real child, is admitted and returns three bytes in each open-scope mode. In the matched closed-scope mode, B is refused and never polls or reads. |
| Cancellation acknowledgment | The independent ledger reconstructs three reserved, zero committed and two available both before and after acknowledgment. | The actual cancellation acknowledgment is observed while A remains live with zero reads and before its gate opens. This call records the cancellation state without exposing byte credit. |
| Matching two-byte result | The provider commits two bytes, releases the three-byte reservation and refuses a mismatched count and a duplicate. Three bytes become available. | A observes cancellation, issues one read that returns two actual bytes and delivers that same native result. Its next take returns the already-joined error in all three modes. |
| Exact budget binding | The quota implementation is fixture-owned. It declines B before calling the executor. | The extended child submission with a third argument `3i64` has the named authoring result `ValidationFailed: task_submit_movable_child_i64: wrong thread argument count`. The maintained route accepts scope and task and gates on open admission and executor abort. |

The table distinguishes the **provider** arithmetic from the observed **executor** lifecycle. A's three-byte request in the ordinary artifact supplies comparison intent. It does not denote a reservation enforced by the admission gate. Both open modes read and deliver five total logical bytes across the two tasks. The observation establishes B's admission while A is held. A realized byte overshoot and a system-wide I/O bound are outside this measurement. The closed-scope control proves that this same real passage can refuse B for the ordinary scope condition.

```mermaid
sequenceDiagram
    participant R as Scope callback
    participant E as Maintained executor
    participant A as A on Destination worker
    participant B as B on Source worker
    R->>E: Submit A
    E->>A: Run and migrate A
    A-->>R: A is active before its read
    Note over R,A: The scope records the accepted cancel request before B or afterward
    alt Admission open
        R->>E: Submit the independent B request
        E->>B: Poll and perform one three-byte read
        B-->>R: B returns three while A stays held
    else Ordinary closure after acknowledgment
        R->>E: Close admission and submit B
        E-->>R: Refuse B before poll
    end
    R->>A: Release A after cancellation acknowledgment
    A-->>R: Return the two-byte read and allow one terminal take
```

The diagram describes the actual order controlled by these fixtures. The diagram's acknowledgment refers to the accepted request on the scope thread. The worker separately observes that request after release and before the read. The [independent audit](audit.py) reconstructs the nine provider events by conservation and the ordinary event histories by gate and read state. It refuses an early credit refund, an early read of A, and a read from the refused child in synthetic copies. The [credit chart generator](chart.py) draws the verified provider checkpoints and does not apply its balances to the executor runs.

## Reproduction and interpretation

The [ordinary runner](check.py) uses the exact prepared server from the earlier study, C17 with optimization, and the normal package publish, author, verify, commit, fresh import and native build route. It verifies that the prepared source has identical maintained server, library and Cargo inputs at the named baseline. The negative authoring check runs before the successful ordinary edit. Authoring verification records `ASSUMPTIONS_RECORDED` for the fixture's external primitive boundary and the fresh import reports `unchecked`; the observed native cases are executable evidence. The input and executable hashes are in the [fresh provider replay](provider-replay.json) and both ordinary runs [37](native-37.json) and [91](native-91.json). The native artifact identity is bound to the same committed, imported and built snapshot within each run. The histories, fixture hashes and prepared tool identities agree across repeats.

```sh
study=research/runtime-and-systems/RT-26/EXECUTOR-ADMISSION-CREDIT-01
archive=research/runtime-and-systems/RT-26/EXECUTOR-SHARED-READ-BUDGET-01
PYTHONHASHSEED=37 python3 -B "$archive/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" > /tmp/provider-replay.json
PYTHONHASHSEED=37 python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" > /tmp/native-37.json
PYTHONHASHSEED=91 python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" > /tmp/native-91.json
python3 -B "$study/audit.py" --provider-replay /tmp/provider-replay.json --native-37 /tmp/native-37.json --native-91 /tmp/native-91.json
python3 -B "$study/chart.py" /tmp/provider-replay.json /tmp/provider-credit.svg
```

Use the archived server, Boogie, Z3, Rust, C and .NET tool identities. The [audit result](evidence.json) includes both distinct refusal dispositions and the one-shot outcome. The compiler, verification and runtime paths here are exercised as research under [ADR-056](../../../../draft/adr/056-resource-accounting-and-attribution.md). The smallest outstanding c2 test needs a maintained authority route carrying scope, reservation and completion identities to admission and terminal accounting. The checked movable-child route gives a concrete negative reachability result for that integration. Other runtime entry points and worker interval, resident-memory or delegated-provider accounting remain separate, and c3 was outside this study.

| Quality gate | Outcome for this slice |
| --- | --- |
| Q1 · Traceability | Pass. Archived fixture, exact maintained entry, canonical body and observed artifact identities are pinned. |
| Q2 · Inspectable method | Pass. Independent arithmetic and gate/read decoding check the raw histories, with both ordinary release positions covered. |
| Q3 · Claim classification | Pass. Provider credit, native task outcomes and source applicability have distinct evidence. |
| Q4 · Falsifiers | Pass. The closed route and named arity control execute; offline changes exercise early refund and read controls. |
| Q5 · Decision boundary | Pass. c2 stays open and this experiment adds no maintained authority or language decision. |
