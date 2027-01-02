# RT-33 — Self-hosted SAT/SMT solver and certified proof checking

**Status:** Planned; [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) establishes the strategic architecture.
**Tracking:** [plan-smt.md](../../../plan-smt.md), [#1093](https://github.com/aivibeflow/LLMLang/issues/1093) (documentation only).
**Related:** RT-07/32/33/36; [native VCG](NATIVE-VCG-RESEARCH.md), [proof obligations](PROOF-OBLIGATION-BENCHMARK.md).

## Objective and evidence boundary

Evaluate a solver and proof checker authored in LLMLang, differentiated by
scope and trust strength. A SAT solver handles propositional satisfiability;
SMT combines Boolean search with reasoning over specified mathematical
theories. A checker verifies a claimed model or refutation of the exact
query. Proof search may be large and heuristic; a small independently
justified checker can admit a valid certificate without trusting search.
A theorem about a model or source program alone does not establish binary
correctness. No general solver implementation or experiment is reported here.

The existing [canonical typed relational query](../RT-07/RESEARCH-SCENARIO-32-CANONICAL-TYPED-RELATIONAL-QUERY-IR.md),
[source correspondence](../RT-07/RESEARCH-SCENARIO-34-SOURCE-TO-QUERY-SEMANTIC-CORRESPONDENCE.md),
[backend selection](RT-33-PROOF-BACKEND-SELECTION-AND-ORCHESTRATION.md) and
[cache study](VERIFICATION-BACKEND-INTEGRATION-AND-ARTIFACT-CACHE.md) are
the basis for integration. Preserve all previously scoped findings and
existing VCG/legacy verification gates. The following prior art motivates
research choices; pin tool versions and licenses during SMT-01:

- [Z3](https://github.com/Z3Prover/z3), [cvc5](https://github.com/cvc5/cvc5), [veriT](https://www.verit-solver.org/): comparison engines, architectures and evidence support.
- [SMTCoq](https://github.com/smtcoq/smtcoq/blob/53608432daeae58cf1b7e8dfb17c14671b3e47b9/README.md) describes certified checking of external proof witnesses in its supported fragments.
- Pinned cvc5 documentation covers proof production, CPC, Alethe and incomplete or trusted steps. A strict evidence policy requires a supported rule for each step. [Proof production](https://github.com/cvc5/cvc5/blob/282d5e0c84baf49c780704c532f87ba66d8b513d/docs/proofs/proofs.rst) · [CPC](https://github.com/cvc5/cvc5/blob/282d5e0c84baf49c780704c532f87ba66d8b513d/docs/proofs/output_cpc.rst) · [Alethe](https://github.com/cvc5/cvc5/blob/282d5e0c84baf49c780704c532f87ba66d8b513d/docs/proofs/output_alethe.rst)
- [Ethos](https://github.com/cvc5/ethos), [Carcara](https://github.com/ufmg-smite/carcara): checker/elaboration comparisons, not proof that LLMLang has equivalent guarantees.
- The AFP entry describes the executable incremental Simplex formalization and its total correctness proof. The original bibliographic references remain listed. [AFP Simplex](https://github.com/isabelle-prover/mirror-afp-devel/blob/b64022d80e2e60ef05a33db53988790d1a48fbd1/metadata/entries/Simplex.toml) · [CeTA](https://cl-informatik.uibk.ac.at/software/ceta/) · [Verifying an Incremental Theory Solver for Linear Arithmetic in Isabelle/HOL](https://doi.org/10.1007/978-3-030-29007-8_13)
- [SMT-LIB](https://smt-lib.org/): standard logics and benchmarks; pin versions, licenses and corpus splits. Standard conformance must be checked per declared profile.

## Research approach

```mermaid
flowchart TD
    Q[Exact typed query and context] --> D[DPLL reference]
    D --> C[CDCL search]
    C <--> T[Theory propagation and conflict explanations]
    C --> E[Certificate or model]
    E --> K[Independent checker]
    Q --> K
    Q --> Z[Optional Z3 or cvc5]
    Z --> K
    K --> P[Policy admission]
    O[Independent semantic oracle and checked theorems] --> R[Compare and challenge]
    P --> R
    O -. soundness and artifact correspondence .-> K
```

The initial bounded propositional profile supports exact reference
enumeration for small formulas; prove CNF transformation and model
projection, including auxiliary variables. Compare DPLL and CDCL;
formalize propagation, conflict analysis, learned-clause entailment,
backjump/restart/forgetting invariants, and the correctness of optimizations.
Avoid making the reference checker depend on the search's unverified logic.

Theory interfaces should expose capabilities, exact sorted constraints,
model fragments and independently checkable conflict/propagation lemmas,
with scoped contexts. Compare equality and bit-vector encodings before
extending arithmetic and other theories. Candidate algorithms: congruence
closure for equality; sound bit blasting for finite bit vectors; exact
simplex and Farkas certificates for linear rational arithmetic, plus
integrality-aware procedures for integer arithmetic. Check composition
hypotheses and combined model consistency, not just individual theories.
For quantifiers, nonlinear arithmetic and other difficult profiles,
research constrained subsets and incomplete statuses; no universal
decision procedure is claimed.

Investigate LRAT/DRAT for SAT certificates and CPC/Alethe/LFSC for SMT
evidence. Compare the checker cost and expressiveness, verify parser and
elaboration boundaries, exact rule/assumption binding and reference integrity,
and preserve unsupported/trust steps as unresolved under strict policy.
For SAT check the complete model against exact declarations, assertions,
theory semantics and scoped assumptions. For UNSAT check a closed refutation
of the exact query; separately prove its relation to the source obligation.
The solver may have a proof of soundness independently of checking each
individual certificate. Completeness and termination require a precisely
stated decidable profile and no unsupported cutoff. Even a correctly
checked proof of the query cannot bypass the VCG/source correspondence.

The [Alethe closure cohort](RT-33-ALETHE-CERTIFICATE-SCOPE.md) checks 48 external exports from twelve independently rederived scalar queries and identifies unresolved holes and rewrite rules.
The [bounded LRAT checker baseline](RT-33-LRAT-CHECKER-BASELINE.md) compares three exact certificate action streams against a verified Lean checker and independent kernel truth-table proofs.
The [matched CPC study](RT-33-CPC-SCALAR-CLOSURE.md) checks two external exports per frozen scalar query under exact ordered assumption binding and records the separate upstream native-computation trust boundary.
The [solver and proof-format inventory](RT-33-SMT-PROOF-INVENTORY.md) checks pinned source, licenses and exact binary interfaces and compares LRAT, DRAT, CPC, Alethe and LFSC evidence boundaries for the selected cohort.
The [array frame baseline](RT-33-SMT-ARRAY-FRAME.md) compares eight QF_AX cases with separate Lean update proofs and keeps final-array equality distinct from transient access observations.
The [array interval combination study](RT-33-SMT-ARRAY-INTERVALS.md) checks the shared index binding between arithmetic interval separation and an extensional array frame.

## Required solver and checker benchmark cohort

The [frozen exact evidence cohort](RT-33-SMT-EXACT-COHORT.md) records 297 queries in five explicitly bounded fragments and their exact source, model or refutation and trust roles.

Derive oracle labels independently: exhaustive finite enumeration for
small Boolean/bit-vector cases, explicit models/refutations, separately
checked Lean theorems or independent proof validation for other fragments.
External solver agreement is differential evidence, not ground truth.
Publish independent review records and resolve disagreements or mark unknown.

| Family | Required positive and negative cases |
| --- | --- |
| Boolean search | Empty conjunction, empty clause, contradictory assumptions, satisfiable tautologies, nontrivial refutation, CNF auxiliary model projection, malformed or deleted antecedents; compare DPLL/CDCL transitions. |
| Checkers | Valid proof/model, truncated certificate, unknown rule/trust step, out-of-range reference, mutated conclusion, changed assumptions, wrong query polarity, model with missing values, parser syntax/encoding/resource abuse. |
| Bit vectors and arithmetic | Signed/unsigned, widths, overflow, shift/division boundaries, exact arithmetic, rational feasible but integer infeasible, inconsistent linear constraints, model/lemma mutation. |
| Equality, arrays, data | Congruence explanation, wrong equality premise, extensional witness, select/store, constructor disjointness/injectivity, invalid model reconstruction. |
| FP/strings/quantifiers | NaN and signed zero, rounding/subnormal case, string length/alphabet restrictions, quantified substitution capture, unsupported or incomplete nonlinear/quantified case. |
| Theory composition | Compatible and inconsistent shared models/equalities, invalid combination premise, no cross-profile certificate promotion. |
| Incremental state | Push/pop and assumption changes, stale learned clauses, changed profile, cancellation/restart, persistent-state corruption, invalid cache and cold replay. |
| Concurrency and resources | Independent parallel queries, isolation/race controls, timeout, memory budget, crash and malformed output; evidence never confused across workers. |
| Source and deployment | Existing supported VCG obligations, wrong/omitted query, stale source/provider, strict versus solver-trust policy, exact compiled checker/solver and artifact substitution. |

Pin exact query/VC/source identities and include formula polarity,
theory/profile, assumptions, expected disposition and evidence strength,
limits, versions, solver/checker and encoding identities, oracle/reviewer,
seed, host and run commands. Use applicable standard SMT-LIB benchmark
subsets with license and pinned split plus synthetic mutations and actual
LLMLang VCs. Do not conflate bounded enumeration with proof of unrestricted
validity. Report support, coverage, unknown, timeout, errors, invalid and
false admissions/rejections separately; no silent exclusions or aggregate
score that masks unsupported cases. Report SAT model replay, UNSAT
certificate validation success, checker version and admitted axioms.
Record generation/preprocessing, solving, model/certificate production,
encoding/decoding, checking and end-to-end wall time separately; measure
peak memory, query/receipt size, incremental versus cold cost, scope
invalidation, cache hits and proof/checker overhead. Pin hardware, configs,
warmups and sample counts; publish raw JSON/CSV and analysis scripts when
measurements exist. Do not fabricate performance estimates.

The [ordinary state proof polarity study](RT-33-SMT-STATE-POLARITY.md) checks the original generated certificate and both changed-source model routes at their exact query keys. The deployed strict-policy test remains open.

## Open decisions and migration gates

Compare checker-first, external-only and full rewrite; checker-first avoids
requiring every theory before independent evidence is useful. The strategic
native solver adds implementation, optimization and proof cost. Investigate
API representation, proof format and parser strategy, search heuristics,
proof overhead, exact arithmetic libraries, supported theory scope,
composition method, model replay and cache persistence.
Require audited source/IR/query correspondence and exact checker/solver
implementation/artifact identity, including compiler/runtime and external
assumptions. Each profile may be promoted only after mandatory coverage
and equivalent/stronger evidence, independent review, reproducible
positive/negative CI and rollback path. No mandatory dependency on native
solver completion for ADR-082, no removal of external solvers as eligible
alternatives. See [SMT-01–40](../../../plan-smt.md).
