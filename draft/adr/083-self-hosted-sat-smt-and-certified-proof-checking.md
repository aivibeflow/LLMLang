# ADR-083 — Self-hosted SAT/SMT solver and certified proof checking

- **Status** — Accepted
- **Accepted** — 2026-12-18
- **Date** — 2026-12-18
- **Scope** — Self-hosted solver and proof checker, trust, interfaces and migration
- **Related decisions** — [ADR-082](082-native-verification-ir-and-vcg.md), [ADR-018](018-formal-verification-backends.md), [ADR-039](039-unified-compilation-and-contract-verification.md), [ADR-069](069-package-verification-run-history.md)
- **Tracking** — [#1093](https://github.com/aivibeflow/LLMLang/issues/1093)

## Context

A native VCG still needs engines to discharge verification conditions.
A full replacement of mature SMT engines has high implementation and
certification cost. Independent proof checking can reduce solver trust
earlier, and a native solver is useful as a substantial verified
self-hosting workload. Existing typed relational queries and scoped CPC/Lean
evidence in RT-07/32/33 are foundations, not evidence that a general native
solver exists. External solver support and the existing ADR-082 migration
gate remain intact.

## Decision

The strategic target is an LLMLang-authored SAT/SMT solver **and** independently
certified proof checker, integrated with the canonical typed query IR and native VCG.
This extends, rather than supersedes, the native-VCG ownership decision. The
solver is not the authority for source semantics; existing direct Z3/cvc5
routes remain legitimate, including specialized theories, bootstrap and
differential evaluation. Do not require a native solver before shipping the
native VCG under its existing migration gates.

| ID | Requirement |
| --- | --- |
| SMT-ARCH-001 | The strategic target is a self-hosted LLMLang SAT/SMT solver and proof checker, authored in LLMLang and justified against its formal semantics. |
| SMT-ARCH-002 | Separate proof search from proof checking; the checker MUST NOT depend on the correctness of the search algorithm or share unverified inference shortcuts. |
| SMT-ARCH-003 | Independently establish checker soundness, including parsing and formula binding, using a machine-checked proof with an audited root of trust (initially Lean). |
| SMT-ARCH-004 | The native solver MUST produce checkable UNSAT certificates and SAT models for admitted profiles, or report the result as unresolved when the required evidence cannot be produced. |
| SMT-ARCH-005 | Implement theory solvers as modules with typed, formally specified interfaces and explicit capabilities, including assumptions and unsupported cases. |
| SMT-ARCH-006 | Formally justify each admitted theory module and supported combination, including theory lemmas, equality exchange, model construction and compatibility conditions. |
| SMT-ARCH-007 | Support incremental solving with scoped assertions, assumptions, push/pop, cancellation and sound reuse; stale or cross-context lemmas must not be admitted. |
| SMT-ARCH-008 | Integrate with the verification cache using exact query, theory, version, policy and dependency identities; cached evidence requires the same admission checks as fresh evidence. |
| SMT-ARCH-009 | Provide a direct typed, solver-independent API over the canonical query IR; serializing to SMT-LIB text must not be required for the native path. |
| SMT-ARCH-010 | Provide SMT-LIB import/export for declared supported profiles, with verified or independently validated correspondence; reject unsupported commands or features rather than approximate silently. |
| SMT-ARCH-011 | Z3, cvc5 and other eligible external solvers MAY remain alternative, specialized, initial bootstrap and differential routes. No mandatory replacement or blanket ban. |
| SMT-ARCH-012 | SAT, UNSAT, UNKNOWN, unsupported, timeout, resource exhaustion, cancellation, invalid evidence and execution failure MUST remain distinct in evidence and diagnostics; never promote unresolved results. |
| SMT-ARCH-013 | Self-verification alone MUST NOT establish trust in the solver or checker. Close obligations using independent evidence and explicitly preserve open assumptions. |
| SMT-ARCH-014 | Claims about executable solver/checker correctness MUST establish correspondence to the exact built artifact, including compiler, runtime, ABI and foreign dependencies or their explicit trust assumptions. |
| SMT-ARCH-015 | Promote native routes per admitted semantic and evidence profile only after independent review, coverage and non-regression gates; preserve legacy/external checking until replacement is accepted. |
| SMT-ARCH-016 | Optimizations, rewrites, bit blasting, preprocessing, learned clauses and caching MUST preserve the specified satisfiability/model or proof correspondence for their scope. |

### Proof and trust boundaries

For a well-formed query F in admitted profile P and declared assumptions A,
the target theorems have the following distinct scopes:

```text
CheckUnsat(P, A, F, certificate) = Accept => no model satisfies A and F
CheckModel(P, A, F, model) = Accept => model satisfies A and F
Solve(P, A, F) = UNSAT with admitted proof => no model satisfies A and F
Solve(P, A, F) = SAT with admitted model => model satisfies A and F
```

Prove soundness of the checker and solver against the formal definition,
including formula/assumption binding, parser, type checking, rule semantics,
and proof-model encoding. A separate completeness/termination theorem may
be claimed only for a precisely specified decidable fragment and a complete
algorithm without cutoff (or with assumptions sufficient for termination).
There is no general decidability claim. Resource limits and unsupported
constructs are unresolved, not UNSAT. A satisfiable negated VC is a candidate
source counterexample and needs source correspondence and replay; UNSAT of
that negation supports validity only under the admitted assumptions and the
native VCG correspondence. A trusted-solver policy may still admit its
explicitly weaker evidence, never as independent proof. Reject trust steps,
holes and unknown rules under strict policy. A certificate can be checked
without trusting the search; theorem and actual implementation/artifact
correspondence remain separate. Use no circular bootstrap argument.

### Interface, composition and cache

A direct typed invocation receives a resolved well-formed canonical query,
profile, typed declarations, assertions, polarity, scoped assumptions,
requested evidence, fixed limits, and cancellation context. It returns
a disposition, exact query/context identity, model or proof where available,
unresolved reason and provenance. These are logical interface requirements,
not new package schema or status enumerations. Use the existing typed
query/obligation, backend capability and run-history contracts. External
formats (SMT-LIB, LRAT, CPC, Alethe or others) are transport and checking
formats and not the canonical query representation. Treat parser input as
untrusted; bound memory, recursion and work, reject malformed inputs and
untranslated proof steps. Validate normalization, bit blasting and model
reconstruction against the same formula. Do not assume a combination of
theories is sound or complete merely because each component is.

```mermaid
flowchart TD
    Q[Canonical typed query and assumptions] --> N[Native LLMLang solver]
    Q --> X[External solver adapter]
    N --> S[CDCL SAT core and theory modules]
    S --> E[Model or certificate]
    X --> E
    Q --> K[Independent LLMLang checker]
    E --> K
    E --> R[Policy admission]
    K --> R
    L[Independent kernel and audited semantics] -. checks soundness and correspondence .-> K
    L -. checks soundness and correspondence .-> N
```

Evidence is admitted against the exact query, not by solver consensus.
Bind incremental state to assertion stack, assumptions, theory configuration,
version and scope; discard incompatible learned clauses and results on pop,
semantic changes or cancellation. Cache certificates and model evidence by
canonical query, assumptions, exact profile, solver/checker/encoding versions,
source/provider dependency closure and policy. Persistent internal search
state needs separate restoration/revalidation invariants and is not proof.
Compare incremental results and invalidation against full recomputation.
Keep the search process/resource accounting and diagnostics separate from
checker cost and evidence strength.

### Bootstrap and rollout

Stage 0: use current external solvers and independent Lean proofs; pin trusted
inputs. Stage 1: implement the LLMLang checker for a restricted format and
prove/check its exact semantics and compiled artifact correspondence with an
independent root of trust. Stage 2: implement DPLL then CDCL and produce
checkable certificates; measure against independent semantic oracles. Stage 3:
extend theory profiles, prove local rules and their supported composition,
and validate source/model/query correspondence. Stage 4: qualify a native
solver/checker for particular profiles with exact artifact, compiler and
runtime dependencies, non-regression and independent review. Retain optional
alternative solvers and required external routes for uncovered capabilities;
no proof policy is weakened during transition. Native self-hosting is not
a proof about the executable, and does not erase the independent trust root.

The checker can be useful before native search exists. Gate promotions on
negative certificate/model mutation, exact-query and scope binding, trusted
premise closure, differential disagreements independently resolved against
source semantics, resource limits, integration and reproducible toolchain
evidence. Use external solvers as comparators, not the sole oracle. This
architectural target does not require replacing mature solvers for all
theories, and establishes no current implementation or benchmark result.

## Alternatives and consequences

- External solvers only: mature coverage and performance; independent
  checking can reduce their trust requirements but leaves a dependency.
- Rewrite a full general SMT solver first: high theory/algorithm costs and
  delays useful checking; copying implementation does not prove correctness.
- Selected checker-first, profile-by-profile native solver: delivers early
  independent evidence, supports incremental specialization and self-hosting,
  but requires formal models, checker/parser and compiler correspondence,
  careful resource handling and sustained benchmarking.

Use the [implementation plan](../../plan-smt.md) and
[research and benchmark protocol](../../research/formal-verification/RT-33/SELF-HOSTED-SMT-RESEARCH.md)
to track uncompleted work. Preserve the current verification and publication
gates and ADR-082's dependency-removal conditions. No new persistent schema,
current capability, or completed theorem is adopted by this decision.
