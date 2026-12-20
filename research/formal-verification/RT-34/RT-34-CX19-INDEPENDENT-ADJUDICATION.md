# RT-34 CX-19 independent pointwise budget adjudication

- **Scope** — [PLAN §2.0](../../../PLAN.md#20-automatic-complexity-inference-and-resource-verification-rt-34), CX-19, the 14 pointwise cases of the [provisional inference pilot](RT-34-INFERENCE-VECTORS-2026-11-25.md).
- **Baseline** — `9176a0144c43833b77511af6c1c71bdcea6d6797`, which pins the original analyzer and output.
- **Outcome** — All 14 independent dispositions agree. Two additional controls establish incompleteness of the symbolic route. No production analysis policy is selected.

## Question and method

Do the reported results follow from the cost rules and their scope, and can a verifier distinguish finite agreement, proven budgets, refutations, scoped exclusions and missing evidence? Here a budget means an exact pointwise upper bound on abstract counted events, quantified over the requested domain. One violation refutes a bound even if it leaves the asymptotic class unchanged.

The [adjudication runner](INFERENCE-ADJUDICATION-01/run.py) declares a separate table of labels and least witnesses. The derivations below precede comparison with fresh analyzer output. The runner never uses the analyzer's expected-label field as the scoring oracle. It checks the historical Git blobs, reruns the pilot at Lean 4.36.0 and verifies byte equality before scoring. The derivations and existing Lean goals share the abstract cost rules. Neither extracts them from arbitrary LLMLang source.

```mermaid
flowchart LR
  R["Cost rules, observation scope and domain"] --> O["Independent inequalities and witnesses"]
  R --> A["Three historical analyzer routes"]
  A --> K["Lean checks eligible generated claims"]
  O --> M["Compare dispositions and compute coverage"]
  K --> M
  A --> M
  X["Two additional checked boundary controls"] --> M
```

The three routes are manual bound verification with `omega`, symbolic coefficient dominance plus bounded witness search, and finite observation. The Lean row audits generated claims rather than acting as another inference search. The hand-supplied FIFO potential remains checked evidence of a separate amortized model.

## Independent derivation

In the table, `n` ranges over all natural numbers unless an explicit domain restriction is named. Costs count operations in the recorded abstract examples.

| Cases | Derived disposition and reason |
| --- | --- |
| CXB-001 exact and too-low | Summing `n` unit charges costs `n`. The budget `n` holds by equality. The zero budget first fails at `n = 1`. |
| CXB-008 rectangle and linear claim | Each of `n` outer visits has `n` unit inner visits. The budget `n²` holds exactly. The linear budget agrees at zero and one and first fails at two, where the cost is four. The dependent triangular model in the [loop study](RT-34-NESTED-LOOP-COST-2026-11-25.md) is a separate subject. |
| CXB-016 preserved and expanded | Two linear stages at size `n` cost `2n`. Expanding the intermediate size to `n²` costs `n+n²`, so the `2n` budget first fails at two, with cost six against four. This synthetic composition is not a claim about the full sort/deduplicate pipeline. |
| CXB-022 missing and conditional | There is no budget evidence for the unknown provider. The proof for `2n` is valid only under the stipulated provider summary that supplies that cost. |
| CXB-024 extra work | The fixture adds enough work to produce a rectangular `n²` count. The result claim can remain unchanged. Its linear budget first fails at two. |
| Two CXB-026 domain controls | `0…12` establishes no general all-natural bound. An empty admitted domain makes a universal inequality vacuous. Both are excluded from this unbounded analysis. |
| Two CXB-029 threshold controls | The model adds 128 events exactly when `n>32`. The `n` budget first fails at 33 with cost 161. For the explicitly bounded variant the delayed branch never executes, so the observation gives scoped agreement and the unbounded route is excluded. |
| CXB-030 observation control | No clock correspondence is specified. An exact abstract step count is insufficient to assert a wall-time budget. |

The additional [Lean controls](INFERENCE-ADJUDICATION-01/boundaries.lean) prove `n ≤ n²` for every natural `n` and exhibit `71² > 5000`. In the first control, splitting out zero and multiplying `1 ≤ n` by `n` proves the inequality that coefficient dominance misses. In the second, `70² = 4900` and monotonicity establish 71 as the least violation. Search through 64 cannot find it. The tested analyzer abstains on both. These controls use the original symbolic function with unchanged parameters and do not alter the 14-case historical denominator.

## Results and interpretation

Precision is correct emitted verdicts over all emitted verdicts of that class. An unconditional proof is false for this accounting when the admitted case is refuted, conditional or excluded. Abstentions are unknown results within a route's accounting, distinct from explicit exclusions.

| Route, 14 original cases | Proof precision | Refutation precision | False proofs | Missed violations of 5 | Conditional | Abstentions | Exclusions |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Manual budget | 3/3 | — | 0 | 5 | 1 | 6 | 4 |
| Symbolic inference | 3/3 | 5/5 | 0 | 0 | 1 | 1 | 4 |
| Finite evidence as observed | — | 4/4 | 0 | 1 | 0 | 3 | 0 |
| Unsafe promotion of finite agreement to proof | 3/7 | 4/4 | 4 | 1 | 0 | 3 | 0 |

The finite route reports seven empirical agreements, including the threshold violation outside the sample, the foreign-assumption case and two excluded bounded cases. The unsafe promotion row counts one false proof of a violated inequality and three other unjustified unbounded or unconditional proofs. All nine generated eligible symbolic goals or witnesses passed the separate kernel check, including the conditional goal under the stipulated cost summary. The table records determinate case counts, so a plot would duplicate the exact denominators.

| Claim | Evidence class and confidence | Falsifier or missing correspondence |
| --- | --- | --- |
| RT34-CX19-01 | Bounded experimental comparison. High within the 14 preserved cases because separate derivations and pinned analyzer receipts agree. | A changed cost rule or a different expected observation scope invalidates the comparison. |
| RT34-CX19-02 | Checked proof and witness for the two additional boundary claims. | The current polynomial and domain are exact premises. General LLMLang-to-model correspondence is outside the proof. |
| RT34-CX19-03 | Recommendation. Admit checked exact budget proofs and refutations under explicit cost and provider assumptions. | An independent adapter showing an admitted cost observation mismatch would require revising the supported profile. |

Use finite execution for counterexample discovery and scoped agreement. Use checked symbolic evidence for admitted all-natural budget claims, with explicit provider assumptions and fail-closed evidence handling. Coefficient dominance is a cheap sufficient test for this nonnegative basis. A complete route would need stronger inequalities and witness reasoning. The earlier [nested-loop](RT-34-NESTED-LOOP-COST-2026-11-25.md) and [call-binding](RT-34-CALL-COST-BINDING-2026-11-25.md) studies supply separate bounded source-to-native correspondence for their generated C fixtures. This pilot leaves end-to-end extraction, physical workload costs, automatic potential synthesis, untested advanced domains and large-model candidate generation open. No implication is made about production timing or optimality.

## Reproduce

Run from the repository root with CPython 3.12.14 and Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`. The pilot uses a fixed size window 0–12 and a witness search through 64. The runner pins the historical inputs, fixes `LC_ALL=C` and `PYTHONHASHSEED=1` for the pilot, and records digests, tool versions, outputs and axioms in [the machine-readable receipt](INFERENCE-ADJUDICATION-01/evidence.json).

```sh
fixture=research/formal-verification/RT-34/INFERENCE-ADJUDICATION-01
python3 -B "$fixture/run.py" --lean "$LEAN_436" | cmp "$fixture/evidence.json" -
```

Q1–Q3 pass for the pinned model, execution and classifications. Q4 passes for these separate derivations and two new controls. Q5 passes with the profile and authority boundaries above. No human adjudication or full source-to-model validation is implied. The Mermaid was inspected in source form. This report supports the RT-34 to RT-33 dependency on explicit proof obligation forms and certificate coverage. It proposes no draft or ADR change.
