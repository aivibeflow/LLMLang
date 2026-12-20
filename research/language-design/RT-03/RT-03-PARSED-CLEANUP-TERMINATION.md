# RT-03 — Source-loop budgets on the composed cleanup workload

- **Registry study** `source-paths-and-cleanup/c3`
- **Experiment** `PARSED-CLEANUP-TERMINATION-01`
- **Baseline** `51c6cc70fc15581d8652d68a9459fd76190bd47a`
- **Evidence** Source-derived finite model, independent Lean lemmas and archived ordinary process observations
- **Decision status** Exploratory

The [ordinary process study](RT-03-PARSED-CLEANUP-PROCESS-BUDGET.md) reached a cleanup deadline after cancellation, ownership transfer and controlled work. The [analysis-budget study](RT-03-PARSED-CLEANUP-ANALYSIS-BUDGET.md) found no maintained termination job on this workload. This follow-up asks what a restricted source analysis can establish at small and larger analysis bounds. LLMLang needs to distinguish an analyzer's resource limit, an exhausted authored work counter and an unresolved process deadline.

The [protocol](PARSED-CLEANUP-TERMINATION-01/protocol.json) is published at `7e6b6ab9`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) found no reachable `64b101d6` establishing its timing relative to measurement. The helper parses both selected work-loop forms and the full destructor form, checks hash-pinned authoring templates for the related dispatcher, cancellation, call and unwind functions, and compares exact ordinary stored-body digests for the work, destructor, dispatcher, cancellation and foreign call forwarding bodies. Prior maintained Toolchain replays checked the stored owner-record substitutions and linked observer.

The work loop starts with three pending steps and two or three fuel units. Each step emits 81 and decreases both counters. It emits 82 and returns false when fuel runs out before completion, or emits 83 and returns true after all work. Cleanup emits the owner's tag plus 100. For tag four it repeatedly calls operation 4 until a nonzero response. The exact fixture's [C observer](PARSED-CLEANUP-PROCESS-BUDGET-01/observer.c) returns zero and does not write state on that operation. The source projection assumes that the call returns with that value on each visit and the owner's tag stays fixed.

~~~mermaid
flowchart LR
    B["Exact selected work and cleanup source"] --> V["Extract and visit bounded states"]
    V --> U["Unknown at the visit limit"]
    V --> F["Finite work result"]
    V --> C["Repeated guard under the observer premise"]
    F --> M["Check selected binding and archived native traces"]
    C --> M
    L["Independent Lean recurrence and repeated-state facts"] --> M
~~~

A lasso is a reachable cycle. Here it is the repeated guard under the stable-zero observer premise. The analysis spends one unit per work-loop head. It spends one unit to enter cleanup and two further units to inspect and revisit the guard state. The three bounds measure different quantities: analysis visits, authored work steps and elapsed wall time.

| Scope | Analysis bounds 0 and 2 | Bounds 5, 16 and 32 | Matched ordinary outcome |
| --- | --- | --- | --- |
| Two authored work units | Unknown | Finite false, events 81, 81, 82 | Mode 2 exits 20 after two work steps. |
| Three authored work units | Unknown | Finite true, events 81, 81, 81, 83 | Mode 2 exits zero after three work steps. |
| Tag-four cleanup under stable-zero, either revision | Unknown | Conditional lasso after event 104 | Mode 8 preserves a prefix through 104, records `TIMEOUT` and refuses the candidate. |

The runner checks 20 budget and profile judgments per archived seed, spanning two revisions, five bounds and two model paths. A separate finite formula derives the work events from the minimum of the initial counters. Both archive seeds agree on budget, unwind and cleanup traces. Mode 7 observes cancellation events 70, 71, 102, 202, 72 and later checked-overflow unwinding with cleanup events 101, 201, 109, 209 after marker 61. Mode 8 reaches the same cancellation prefix, selected finite work after an ownership transfer and then tag-four cleanup. These are separate paths of the same composed entry.

The zero-decrement control falls outside the projection. Two-unit evidence is inapplicable to the three-unit binding. With the observer premise absent, tag-four cleanup stays unknown. In a detached control returning one on the second guard call, cleanup returns and emits 204. Ordinary tag-one cleanup emits 101 and 201 without requiring the special call. These controls changed only the detached analysis.

The [Lean model](PARSED-CLEANUP-TERMINATION-01/Cleanup.lean) checks a separately encoded work recurrence, a decreasing work rank and an induction over guard visits. Seven declarations compile without axioms. The Python visitor separately retains the partial event trace. The repeated-state theorem assumes that each abstract observer response is zero. The ordinary timeout remains a bounded execution observation.

| Criterion | Result | Remaining test |
| --- | --- | --- |
| c3 · Preserve both revisions, composed ownership and cleanup, and explicit budget outcomes | The [receipt](PARSED-CLEANUP-TERMINATION-01/evidence.json) distinguishes unknown, finite work and a conditional lasso on exact sources and matched archived paths. | Exercise a maintained source-to-obligation route on this workload and bind the checked primitive assumptions, resource outcomes and required publication policy. |

The [runner](PARSED-CLEANUP-TERMINATION-01/check.py) checks exact Git blobs and the two archived process receipts. Use CPython 3.12.14 and Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`, with executable SHA-256 `db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00`. Two new Python hash seeds produced byte-identical evidence. The [Lean output](PARSED-CLEANUP-TERMINATION-01/lean.txt) preserves the axiom checks. No new native execution or timing was measured. The table and flowchart describe categorical results.

~~~sh
study=research/language-design/RT-03/PARSED-CLEANUP-TERMINATION-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" | cmp - "$study/evidence.json"
done
"$LEAN" "$study/Cleanup.lean" | cmp - "$study/lean.txt"
~~~
