# RT-33 array frame and extensionality baseline

[SMT-25](../../../plan-smt.md#d-theory-modules-and-combination) asks whether an external array theory can check a precise memory update and its frame. This study compares eight small QF_AX questions with separate Lean derivations in a functional-array model. QF_AX is quantifier-free logic over extensional arrays. Extensional equality means equal values at every address. The study abstracts addresses and values into separate sorts. It covers isolated reads and writes without pointer validity, ownership, physical layout or concurrent effects. The [T42 loop rule](RT-33-NATIVE-VCG-LOOP.md) covers a separate access-trace obligation.

## Questions and evidence routes

An update changes one cell and preserves the earlier value everywhere else. The wrapper emits fixed SMT-LIB strings over one array and two address/value variables, with no representation of machine addresses. For each positive property it asks both solvers whether a counterexample exists. The Lean model separately proves these properties of total functions or supplies explicit natural-number-indexed counterexamples. Its equations were authored apart from the SMT output. It uses function extensionality for claims about the entire final array. The SMT tests check distinctness explicitly before assuming two writes commute.

```mermaid
flowchart LR
  Rules[Read, write and extensional equality questions] --> Wire[Exact QF_AX fixtures]
  Wire --> Solvers[Z3 and cvc5 reports]
  Rules --> Lean[Lean proofs and explicit witnesses]
  Lean --> Compare[Compare bounded classifications]
  Solvers --> Compare
  Rules --> Trace[Keep access ordering as a separate claim]
```

The diagram separates exact wire observations from the independent function model. The complete set of syntactic cases is fixed. Proving the mapping of arbitrary typed memory effects into SMT-LIB would entail an additional correspondence theorem. An alternative that only compared final whole arrays could establish which values are present after an update, while omitting transient stores seen by an effect-aware contract.

## Results

| Case | Expected solver result | Independent Lean result |
| --- | --- | --- |
| Read the just-written cell | UNSAT for any disagreement | The selected value equals the written value |
| Read outside the write frame | UNSAT for a changed value at a different address | The outside cell is unchanged |
| Write the same value | UNSAT for unequal final arrays | Extensional equality holds |
| Reorder two distinct writes | UNSAT for unequal final arrays given distinct addresses | The two final arrays agree |
| Restore the saved value | UNSAT for unequal final arrays | The whole original array is restored |
| Read after an aliased write | SAT for a changed value | Address zero changes from zero to one |
| Reorder two aliased writes | SAT for unequal final arrays | At address zero the last value differs |
| Equal final array with an intermediate change | SAT | A write changes the cell, followed by an exact restore |

Z3 and cvc5 both return these eight dispositions. Each refuses the two changed SMT-LIB sort controls, one for substituting a value where an address is required and one for substituting an address where a value is required. The runner preserves complete nonzero-exit diagnostics and separately checks the expected syntax of the result. The eight Lean theorem reports use only the recorded standard axiom basis. A SAT reply in this study is compared with an explicit Lean witness. The procedure does not parse or qualify full models returned by a solver. The five UNSAT replies remain external solver observations alongside the independent model proofs. An actual compiler and proof admission path still has to bind a stateful source claim to the exact array assertion or ordered trace.

The [independent claim audit](../../research-management/RT-00/RT-00-SMT-X64-CLAIM-AUDIT.md) checked that Z3 prints a trailing `sat` after the error in each wrong-sort control. Both executions exit with status 1. This is concrete evidence for preserving transport and process status alongside the result text.

The [array model follow-up](RT-33-SMT-ARRAY-MODELS.md) replays all six exact solver-returned finite models for the three SAT cases and checks malformed and inapplicable witness controls.

## Reproduction

Use CPython 3.12.14, Lean 4.36.0, Z3 4.13.3-1 and cvc5 1.4.2. The [runner](SMT-ARRAY-FRAME-01/check.py) checks the [Lean model](SMT-ARRAY-FRAME-01/Frames.lean) and runs the frozen query strings in the two engines. The [receipt](SMT-ARRAY-FRAME-01/evidence.json) preserves tool and source identities, complete SMT-LIB input, result bytes and axiom reports. Both hash seeds produced byte-identical receipts. The diagram was compared with the two evidence paths. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/SMT-ARRAY-FRAME-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LEAN" "$Z3" "$CVC5" \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```
