# RT-07 — Checked transfer boundaries for Dafny P02–P05

PLAN §2.6 asks which obligations and proof guidance from the shared Dafny cases transfer to LLMLang. The [official Dafny comparison](RT-07-DAFNY-ACCEPTANCE-CORPUS.md) checks complete P01–P05 methods and paired defects. This follow-up isolates proof boundaries for P02–P05 that matter for a typed SPG design. Lean checks 15 propositions and fault witnesses. A separately implemented C fixture exercises the same four algorithm families at two optimization levels against independent finite oracles. Its role is to corroborate the observations that a future LLMLang translation must preserve.

```mermaid
flowchart LR
    D["Dafny corpus and original obligations"] --> O["Isolate progress, frame, equality and range premises"]
    O --> L["Lean checks parameterized lemmas and fault witnesses"]
    O --> C["C reference and same-source defect switches"]
    C --> R["Independent array, link and tree oracles"]
    L --> B["Record proved facts and source-to-artifact dependencies"]
    R --> B
```

The Lean model uses natural indices, mathematical integer values, whole field observations, and an inductive binary tree. In C, the finite array and node values fit I32, and nonnegative tree counts fit U64. The tree routine tests a smaller supplied cap to exercise the checked error boundary. The Lean conversion theorem uses the explicit bound below 2⁶⁴. Neither route gives a source-to-native correspondence theorem or a machine stack bound. Scope and alias premises must come from the concrete frontend and runtime.

| Case | Checked transfer premise | Native observations per optimization and variant | Fault disagreements per optimization |
| --- | --- | ---: | ---: |
| P02 search | Monotonic reads justify discarding either half. Each valid update shrinks the half-open interval. The one-element faulty branch does not decrease. | 280 | 90 |
| P03 subrange sort | A swap leaves outside indices equal and preserves the two-item multiset. Sortedness alone fails to expose loss of a duplicate. | 1,549 | 287 |
| P04 connect links | Updating distinct endpoints establishes both reciprocal fields and preserves unrelated fields and objects. A unilateral update violates reciprocity. | 24 | 24 |
| P05 count tree | The recursive count equals the flattened entry length. Both children have strictly smaller counts, and an explicit machine bound preserves conversion. The asymmetric tree distinguishes using the wrong child. | 138 | 70 |

All 3,982 reference executions agree with their native oracles across O0 and O2. The same number of fault executions yields 942 disagreements. Every failing native P03 case still has a sorted selected range. The P04 oracle compares the complete arena, including an unrelated pair of nodes with existing links. P05 enumerates every ordered binary-tree shape with at most four nodes and six possible caps, checking the exact result or unchanged output on refusal. P02 limits the reference test steps so nondecrease returns an observable incomplete result. Counts are exhaustive for the finite fixture.

The Lean output reports only standard logical axioms where needed. The arithmetic lemmas, frame predicates and termination ranks supply concrete obligations to carry across a typed lowering. A complete P02 proof also needs the invariant relating the retained interval to all possible matches. A complete P03 proof must preserve multiplicity through the whole loop and prove final ordering. General mutable aliases, cyclic references, native stack limits and a binding from actual LLMLang source and stored verification contexts remain open. P01 continues to use the [copy and frame mapping](../../semantic-representation/RT-05/RT-05-DAFNY-SPG-COPY-FRAME-2026-11-25.md). The study measures no agent or human proof guidance outcomes.

## Reproduce

Use Lean 4.36.0 at commit `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`, GCC 14.2.0, CPython 3.12.14 and Linux x86-64. The [Lean source](DAFNY-TRANSFER-BOUNDARIES-01/Obligations.lean), [C source](DAFNY-TRANSFER-BOUNDARIES-01/reference.c), [runner](DAFNY-TRANSFER-BOUNDARIES-01/run.py) and [ledger](DAFNY-TRANSFER-BOUNDARIES-01/evidence.json) preserve the tool digests, theorem assumption output, exact control counts and first witnesses. Two hash seeds reproduce identical output. The diagram was inspected against both fixtures. GitHub rendering remains unverified.

```sh
fixture=research/formal-verification/RT-07/DAFNY-TRANSFER-BOUNDARIES-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$(command -v lean)" "$(command -v gcc)" > dafny-transfer.json
cmp "$fixture/evidence.json" dafny-transfer.json
```
