# RT-01 — Fresh reference qualification of the three formal pilot paths

[PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption) requires replay, nonvacuity, stale-evidence controls and independent correspondence checks before expanding the formal pilot tasks. The [first reference qualification](RT-01-FORMAL-PILOT-QUALIFICATION.md) supplied initial evidence for T33, T42 and T51. This recheck runs six pinned experiments again and checks the later native correspondence receipts for the three specific reference paths. It uses the actual Toolchain, solver and execution interfaces instead of attributing support from a declared capability alone.

~~~mermaid
flowchart LR
    D["Six fresh executions with exact declared inputs"] --> R["Compare semantic outcomes and record replay differences"]
    P["Pinned correspondence, premise and counterexample evidence"] --> Q["Check nonvacuity and subject applicability"]
    R --> C["Record scoped qualifications and unsupported claims"]
    Q --> C
~~~

The recheck reads both the original publications and the new captured outputs. A field can differ across runs when its scope is known and explicitly recorded. The verifier and checker outcomes, traced witnesses, complete reachable graph where applicable, and exact subjects are required to agree. Differences are admitted only for the enumerated fields shown below.

## Qualification matrix

| Path | Fresh replay and nonvacuity | Failure or stale-evidence discriminator | Qualified scope and open claim |
| --- | --- | --- | --- |
| T33 scheduler | TLC and a separate enumerator agree on 10,152 states and 24,836 state-changing edges. Fresh builds of the exact typed step match all 1,543,104 requests at each optimization. Completed and cancelled polls are both observed. | Dropping dispatch fairness gives the same stuttering witness. The missing-wake model passes the safety property while disagreeing on 2,112 edges. The exact compiled mutants disagree on lost wakes and early publication. | The finite reference and compiled step are eligible for the stated observation checks. The [cooperative handoff](RT-01-T33-COOPERATIVE-HANDOFF.md) and [cancellation histories](RT-01-T33-CANCELLATION-HISTORIES.md) check the indicated native slices. A general translation or scheduler-wide linearization and fairness proof remains open. |
| T42 range copy | Fresh Lean checks the two exact bodies against the forward trace interpretation. The empty and nonempty terms both check. The fresh native reference matches 90 cases per optimization and its guard-page process succeeds. | The shifted store fails the reference frame even when final values agree, and the guarded native control terminates with SIGSEGV. Five stale subject controls reject changes to body, signature, contract, profile or operation order. | The scoped mathematical source trace applies to the pinned typed bodies under the recorded memory premises. The production unsafe-memory assumption and compiler-to-machine access equivalence remain open. |
| T51 ledger | Fresh Toolchain calls reproduce the decision implementation and actual publication sequence. The joint replay still matches all 32,256 edges of the finite TLC graph and the checker recomputes all 288 packed decision rows. The pinned overlap fixture checks 4,608 histories under the same decision subject. | The stale workspace commit returns `StaleRevision` and preserves candidate revision one. The fresh imported balances are `(0,1) → (1,0) → (0,1)`. A stale decision disagrees with serial publication even while conserving the sum. Removing X's publish fairness exposes a stuttering cycle. | The evidence qualifies the finite joint observation and the actual stale Toolchain gate. More database schedules, crash durability and a general joint source refinement remain open. |

The independent comparison recomputes each finite T51 decision from the two adjusted balances and the refusal order, relates the T33 applied responses to the complete reference edges, and checks T42's exact implementation and observed-content identity before accepting a relevant proof receipt. The negative controls check distinct possible failures of the reference routes. Native Toolchain status is part of the applicability evidence. T33's typed step has an empty contract and reports `NO_OBLIGATIONS`. T42 records an assumption about raw memory. T51's exact scalar decision is verified, with SQLite publication modeled and checked separately.

These results complete the bounded reference-qualification investigation for the three pilots. Formal assurance eligibility remains limited to the admitted conditions in the table. Moving to new tasks, dropping the memory premises, attaching proof to unrestricted compiled code or authorizing a new execution environment would require separate evidence. Model and human authoring outcomes remain unmeasured, and no project design decision follows.

## Replay differences

The fresh T33 no-dispatch case reported its already-known counterexample with 15,198 generated states, 6,142 distinct states and 954 pending states, while the archived run reported 25,429 generated, 10,152 distinct and zero pending. The counterexample trace, result disposition and complete safety and fairness graph observations agree. Both runs are retained and the partial exploration counters are not treated as a fixed domain size. Fresh native ELF identities are recorded separately from their result observations. T51's imported snapshot IDs differ across the fresh publication history, while the reported revisions, balance observations, decision subject and stale refusal agree.

| Allowed replay differences | Scope |
| --- | --- |
| Interim `generated`, `distinct` and `pending` | Only T33's deliberately unfair, unsuccessful profile. The error and witness must still agree. |
| Native ELF digests | T33, T42 and the T51 joint replay. Subject digests and executable observations must still agree. |
| Imported snapshot IDs | T51's three fresh package publications. Their observed versions, revisions and result sequence must still agree. |

Any other evidence difference fails the reconciliation. The attached [compressed replay outputs](FORMAL-PILOT-RECHECK-01/fresh-replays.json.gz) retain the original fresh stdout bytes as JSON strings. The [checker](FORMAL-PILOT-RECHECK-01/check.py) reads the historical sources at `eec34e695f5723b2f34fe593889e51beb55d8131`, checks these fresh outputs and derives the [qualification receipt](FORMAL-PILOT-RECHECK-01/evidence.json). Python hash seeds 37 and 91 produce identical reconciliations from the archive. The diagram was inspected against the workflow. Hosted rendering was not tested. The tables contain evidence classes and exact observation counts only.

## Reproduce

Use CPython 3.12.14, Lean 4.36.0, OpenJDK 21.0.13, the pinned TLA+ 1.7.4 release and Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the solver environment documented by the source reports. Use the same GCC 14.2.0 for the T42 runner.

~~~sh
r=research/language-design/RT-01
fixture="$r/FORMAL-PILOT-RECHECK-01"
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" > qualification.json
cmp "$fixture/evidence.json" qualification.json

out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$r/T33-SCHEDULER-QUALIFICATION-01/run.py" "$TLC_JAR" > "$out/t33.json"
PYTHONHASHSEED=37 python3 -B "$r/T33-NATIVE-TRANSITIONS-01/run.py" "$LLMLANG_SERVER" > "$out/t33-native.json"
PYTHONHASHSEED=37 python3 -B "$r/T42-OPERATIONAL-COPY-01/run.py" "$LEAN" > "$out/t42.json"
PYTHONHASHSEED=37 python3 -B "$r/T42-TYPED-COPY-REPLAY-01/run.py" "$LLMLANG_SERVER" "$LEAN" "$(command -v gcc)" > "$out/t42-native.json"
PYTHONHASHSEED=37 python3 -B "$r/T51-PUBLICATION-QUALIFICATION-01/run.py" "$LLMLANG_SERVER" "$LEAN" > "$out/t51-publication.json"
PYTHONHASHSEED=37 python3 -B "$r/T51-JOINT-LEDGER-01/run.py" "$LLMLANG_SERVER" "$LEAN" "$TLC_JAR" > "$out/t51-joint.json"
PYTHONHASHSEED=37 python3 -B "$fixture/check.py" --replay-directory "$out" > qualification-new.json
~~~
