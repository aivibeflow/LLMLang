# RT-33 two-Boolean reference DPLL replay

The first SAT search criterion in the [research registry](../../research-management/registry/stage-2.json) covers reference DPLL and conflict-driven search. Its [SAT plan](../../../plan-smt.md#c-sat-core) separates the reference implementation and its correctness from CDCL, certificate production and incrementality. This report records a conventional DPLL experiment confined to two named Boolean variables. A complete truth table agreed with all 520 unbounded verdicts and independently validated each returned model. Resource tests verified 954 exact exhaustion results. The result contributes a bounded reference baseline for SMT-13–14.

## Profile and comparison

The [preregistered scope](DPLL-TWO-BOOLEAN-01/scope.md) fixes two typed variables, P and Q, and a conjunctive normal form (CNF). A CNF is a conjunction of clauses, each a disjunction of literals. A literal is either a variable or its negation. The canonical cohort contains all nine clauses formed by omitting each variable or including it in one polarity. It exercises all 512 distinct subsets, including the empty conjunction and the empty clause. Four other tests use the exact at-most-two-variable formulas published by the [bounded LRAT checker study](RT-33-LRAT-CHECKER-BASELINE.md). They are opposing units, a refutation with all four binary clauses, its satisfiable three-clause neighbor and a repeated positive unit. Four explicit controls exercise a tautology, a tautology with a unit, a tautology with an opposing pair and a repeated literal.

The reference drops clauses satisfied by an assigned literal and removes its false opposite from remaining clauses. It propagates the first unit clause when present. Otherwise, it picks the first unbound variable and visits false before true. An empty residual conjunction yields a complete assignment by choosing false for any variable still unbound. A residual empty clause refutes the current branch. An explicit work cap counts visits, including terminal visits. Exhaustion stops the entire run and carries no model. The reference accepts the fixture's in-memory types and has no general CNF input or production adapter. A separate oracle works directly from signed fixture literals and uses bitwise union and intersection across all four valuations. It has no variable selection, propagation or branching.

~~~mermaid
flowchart LR
    F["Two-Boolean CNF fixture"] --> A["Typed in-memory DPLL"]
    F --> O["Independent complete truth table"]
    A --> B["Unlimited disposition and complete model if SAT"]
    A --> C["Visit limits and explicit exhaustion"]
    B --> D["Compare verdict and evaluate model"]
    O --> D
    B --> E["Replay every budget through one above threshold"]
    C --> E
~~~

The two paths consume the same fixture semantics through different representations. The visit-count boundary is a deterministic work check. No elapsed time or memory estimate follows from it. Full-table enumeration alone suffices for the selected profile, while DPLL exposes the propagation, split and cutoff decisions needed for a reference comparison. The LRAT checker answers a separate question by validating furnished evidence. This replay never passes its unverified search results to admission.

## Observations

| Cohort | Formulas | SAT | UNSAT |
| --- | ---: | ---: | ---: |
| All canonical conjunctions | 512 | 95 | 417 |
| Pinned LRAT inputs | 4 | 2 | 2 |
| Explicit tautology and duplicate controls | 4 | 3 | 1 |
| Total | 520 | 100 | 420 |

The canonical cohort took 1, 2, 3, 4 or 5 visits on 257, 99, 152, 1 and 3 formulas respectively. For each formula requiring `k` unbounded visits, the replay exercised all budgets from zero through `k + 1`. All 954 budgets below their formula's threshold returned exhaustion without a model. The 1,040 at-or-above runs reproduced the unbounded verdict, model and visit count. The empty conjunction and empty clause contrast immediate SAT and UNSAT. Both exhaust at a limit of zero. The exact [machine-readable receipt](DPLL-TWO-BOOLEAN-01/evidence.json) preserves each formula identity, complete truth-table mask, verdict, model and visit threshold. The tables show the categorical outcomes without a separate chart.

## Checked local semantics and remaining scope

The [Lean proofs](DPLL-TWO-BOOLEAN-01/Reduction.lean) use a two-element variable type and independently defined clause and formula valuation. The kernel checks that clause restriction preserves evaluation under an already-fixed literal and lifts that result to conjunctions. It checks that satisfying assignments obey a unit literal, that the two branch values exhaust all models, and that binding one of the remaining variables decreases their count. The [axiom output](DPLL-TWO-BOOLEAN-01/lean-evidence.txt) records `propext` and `Quot.sound` for four lemmas. The exhaustive-split lemma uses no axioms. Together the lemmas justify the reference recurrence on this finite profile when combined with the terminal meanings of an empty clause and an empty conjunction. Two bindings at most occur per branch. The complete executable replay confirms the finite cohort with CPython. A machine-checked theorem linking the whole Python procedure and its execution to the Lean recurrence remains open.

The work preserves the search and admission separation in [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) and the canonical query and evidence boundary in [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md). The narrow reference does not implement conflict-driven search, prove CDCL transitions, generate an admitted refutation, establish canonical VIR correspondence or exercise incremental scopes. The full registry criterion and SMT-13–19 therefore remain open.

## Reproduction

Use the source baseline `6c97c836349369c51a6630618b54a42a5ad1ba09`, CPython 3.12.14, and cached Linux x86-64 Lean 4.36.0 at source commit `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`. The Lean executable SHA-256 is `db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00`. The [replay](DPLL-TWO-BOOLEAN-01/check.py) records the source digest of the pinned LRAT fixture archive. Run from the [fixture directory](DPLL-TWO-BOOLEAN-01/) with `LEAN` pointing to that executable.

~~~sh
PYTHONHASHSEED=37 python3 -B check.py > /tmp/llmlang-dpll-37.json
PYTHONHASHSEED=91 python3 -B check.py > /tmp/llmlang-dpll-91.json
cmp evidence.json /tmp/llmlang-dpll-37.json
cmp evidence.json /tmp/llmlang-dpll-91.json
"$LEAN" Reduction.lean > /tmp/llmlang-dpll-lean.txt
cmp lean-evidence.txt /tmp/llmlang-dpll-lean.txt
~~~

Both Python runs and both Lean runs reproduced their archived outputs byte for byte. The routing diagram was checked against the implementation locally. GitHub rendering was outside the replay.
