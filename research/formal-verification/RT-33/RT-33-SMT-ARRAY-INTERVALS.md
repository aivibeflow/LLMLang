# RT-33 shared index binding for arithmetic array frames

[SMT-31](../../../plan-smt.md#d-theory-modules-and-combination) asks which shared constraints are needed to compose theory-specific checks. This study tests a single read and a single write, using integer intervals and mathematical arrays. A source-style frame permits the write only within a destination interval and promises to preserve a selected source byte. The problem is that arithmetic separation can hold on one set of symbols while an array witness refers to different symbols. The study builds on the [extensional array baseline](RT-33-SMT-ARRAY-FRAME.md) and treats exact shared-index binding as one premise of the frame conclusion.

## Model

Let `src` and `dst` be integer interval bases and let `n` be the common length. The selected offsets lie in `[0, n)`, and `src + n <= dst` separates the half-open ranges. The read and write array indices `r` and `w` must equal `src + readOffset` and `dst + writeOffset`, respectively. A mathematical array is a total function from integers to integer values. A single `store` changes the value only at the designated address. Under the index bindings, the inequality between arithmetic addresses can be used in the array frame proposition.

```mermaid
flowchart LR
  Intervals[Half-open source and destination intervals] --> Distinct[Prove distinct selected addresses]
  Distinct --> Bind[Bind arithmetic addresses to the array indices]
  Array[Select and store semantics] --> Frame[Conclude read-side preservation]
  Bind --> Frame
  Bind --> Control[Drop a binding or admit an inclusive endpoint]
  Control --> Witness[Construct a changed-read witness]
```

Keeping only the individual arithmetic and array satisfiability checks cannot establish compatibility of the shared indices. The runner compares those separate queries with the joined query and two mutated premises. Lean checks the arithmetic distinction, composes it with the earlier array frame proof, and independently exhibits the two changed-read witnesses. The combined model uses mathematical `Int` without pointer or machine-width wrap semantics.

## Observations

| Case | Z3 and cvc5 outcome | Evidence scope |
| --- | --- | --- |
| Arithmetic only | SAT | Separate disjoint ranges and bound indices are consistent |
| Array change only | SAT | A write can change the observed cell at an aliased index |
| Full joined constraints and changed read | UNSAT | The Lean theorem proves preservation with both exact bindings |
| Omit the write-index binding | SAT | The actual write can target the read index despite the arithmetic separation |
| Allow the read at its inclusive end | SAT | The read aliases the adjacent destination at its lower endpoint |

Eight solver-returned scalar projections are independently replayed. For the SAT cases involving arrays, the query explicitly fixes the entire input array to zero and writes one. This supplies a complete array interpretation for the replay without reading arbitrary solver model syntax. The selected cvc5 binary admits the constant array with `--arrays-exp`. Its default configuration refuses the same `STORE_ALL` term in the array-only control. The exact configuration therefore belongs to the evidence boundary. Four Lean theorem reports record the arithmetic lemma, the joined theorem and the two counterexample proofs with their standard axiom dependencies.

This example establishes one composition rule and its discriminating controls. It leaves general theory combination, fixed-width and pointer semantics, binding to an actual VIR obligation, full model replay for unbounded arrays, and production evidence policy open. No running time or resource metric is reported.

## Reproduction

Use CPython 3.12.14, Lean 4.36.0, Z3 4.13.3-1 and cvc5 1.4.2. The [runner](SMT-ARRAY-INTERVALS-01/check.py) checks the [model](SMT-ARRAY-INTERVALS-01/Combined.lean) against the pinned array frame lemma and records the exact queries, scalar witnesses, cvc5 option and default refusal in the [receipt](SMT-ARRAY-INTERVALS-01/evidence.json). Both hash seeds produced byte-identical receipts. The diagram was compared with the two component obligations and binding checks. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/SMT-ARRAY-INTERVALS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LEAN" "$Z3" "$CVC5" \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```
