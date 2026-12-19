# RT-33 bounded LRAT checker baseline

The [SMT checker plan](../../../PLAN.md) asks whether LLMLang can qualify external evidence independently of solver search. This study exercises one candidate route for propositional unsatisfiability. CaDiCaL supplies a certificate and the Lean standard library checks it against the exact formula. The fixtures use explicitly defined clauses over at most three Boolean variables. They establish a baseline for strict admission and wrong-formula controls before a future study binds a certificate to a typed LLMLang obligation.

## Formula and certificate boundary

The runner writes a DIMACS file and builds a Lean `CNF Nat` value from the same declared clauses. Signed DIMACS literal `k` becomes the zero-indexed variable `abs(k) - 1` and polarity `k > 0`. A CNF formula is a conjunction of clauses, each of which is a disjunction of literals. The selected text LRAT proof format supplies ordered hints for checking a derived clause. Reverse unit propagation (RUP) checks that assuming the negation of a proposed clause leads to contradictory assignments using earlier clauses. Deriving the empty clause certifies unsatisfiability.

```mermaid
flowchart LR
  Fixture[Declared Boolean clauses] --> Dimacs[Exact DIMACS bytes]
  Fixture --> LeanCNF[Lean CNF value]
  Dimacs --> Solver[CaDiCaL]
  Solver --> Text[Text LRAT certificate]
  Text --> Decoder[Standard LRAT parser]
  Text --> Independent[Independent fixture decoder]
  Decoder --> Compare{Actions agree}
  Independent --> Compare
  Compare --> Profile[Bounded RUP action profile]
  Profile --> Checker[Standard LRAT checker]
  LeanCNF --> Checker
  LeanCNF --> Cases[Independent kernel truth table]
  Checker --> Soundness[Conditional kernel soundness theorem]
```

The diagram shows the experimental route. The action comparison applies to the three successful fixtures. The conditional theorem applies to any mathematical Lean formula and action array for which the wrapped checker returns true. Separate kernel proofs check each selected formula by Boolean case splitting. These proofs require neither the standard parser nor the solver output.

The text wrapper admits up to 4,096 bytes of printable ASCII and line feeds with an initial digit from `1` through `9`. The action wrapper admits up to 64 actions, consecutive addition identifiers, positive hints referring to live clauses, and deletions of distinct live identifiers. The last action must add the only empty clause. The profile accepts RUP and deletion actions. Larger proofs, full RAT checking and binary transport require separate qualification. Using the full standard checker directly would support more proof producers but would leave the research transport policy and clause-lifetime checks implicit. Independently rederiving UNSAT scales to these fixtures because their Boolean spaces have at most eight assignments. Replaying a certificate provides a route for studying larger instances later.

## Observations and proof scope

| Fixture | Assignments enumerated | Satisfying assignments | CaDiCaL outcome | Runtime checker |
| --- | ---: | ---: | --- | --- |
| Opposing unit clauses | 2 | 0 | UNSAT with certificate | Checked |
| Four clauses excluding all two-variable assignments | 4 | 0 | UNSAT with certificate | Checked |
| Three-variable implication chain | 8 | 0 | UNSAT with certificate and deletions | Checked |
| Three of the four exclusions | 4 | 1 | SAT with no certificate | No proof submitted |
| Repeated positive unit used for wrong-formula replay | 2 | 1 | Outside solver run | Certificate refused |

The exact negative controls distinguish two checker refusals (swapped formula and invalid propagation hints), five action policy refusals (out-of-scope hint, skipped addition identifier, missing final empty clause, trailing action, and deleted hint), one parser failure (truncated terminator), and one text policy refusal (oversize input). The experiment enumerates the entire Boolean space of each fixture. It is a fixed cohort with no sampling, performance measurement or extrapolation to other proofs.

The [wrapper theorem](LRAT-CHECKER-BASELINE-01/Strict.lean) uses `LRAT.check_sound` to establish `formula.Unsat` from successful checking of an action array. Lean reports `propext`, `Classical.choice` and `Quot.sound` for the theorem and all three truth-table proofs. The separate runtime comparison of decoded action arrays is bounded observational evidence. General parser correctness, runtime-to-kernel correspondence, and correctness of translating typed VIR obligations into propositional clauses remain open. This route qualifies a Lean-hosted checker experiment under the existing research policy. The LLMLang-hosted checker and admission policy remain open. The [Alethe experiment](RT-33-ALETHE-CERTIFICATE-SCOPE.md) covers a separate SMT evidence format.

The [matched DRAT follow-up](RT-33-DRAT-MATCHED-SCOPE.md) checks different transport and reference-checker closure on the same three DIMACS formulas.

The [LLMLang-hosted finite entailment pilot](RT-33-LLMLANG-LRAT-MASK.md) checks the same bounded certificates using an independently tested native scalar rule and isolates one difference between semantic entailment and ordered LRAT propagation.

## Reproduction

From the repository root, run the detached fixture with the Linux x86-64 Lean 4.36.0 archive (`611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`), its bundled CaDiCaL 2.1.2, and CPython 3.12.14. The runner invokes `cadical --lrat --no-binary` with one exact DIMACS file and an output path per solver input. Working files live in a temporary directory. No nondefault solver seed is passed. Both Python hash seeds below produced byte-identical receipts.

```sh
study=research/formal-verification/RT-33/LRAT-CHECKER-BASELINE-01
lean_bin=/path/to/lean-4.36.0-linux/bin
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$lean_bin/lean" "$lean_bin/cadical" > "/tmp/llmlang-lrat-$seed.json"
  cmp "$study/evidence.json" "/tmp/llmlang-lrat-$seed.json" || exit 1
done
```

The [receipt](LRAT-CHECKER-BASELINE-01/evidence.json) preserves the source base revision, tool versions and hashes, standard checker source hashes, exact fixture and generated Lean source, control hashes and outcomes. The [runner](LRAT-CHECKER-BASELINE-01/check.py) reproduces all controls. The diagram describes these routes and carries no measurement. GitHub rendering was outside the local validation.
