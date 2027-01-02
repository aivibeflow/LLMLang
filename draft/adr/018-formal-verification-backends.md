# ADR-018 — Verification IR, verification conditions and proof backends

- **Status** — Accepted design
- **Source decisions** — [ADR-018](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/018-formal-verification-backends.md) · [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) · [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
- **Scope** — Verification IR, generation of obligations, solver routing, and independent evidence admission.

## Decision

Keep the meaning of contracts and typed obligations independent of the backend. Select a backend per obligation using its versioned capabilities and the evidence required by policy.

| Obligation | Backend | Initial scope |
|---|---|---|
| Preconditions, postconditions, arithmetic and overflow | **Native VCG + direct SMT** | Sequential scalar code with an explicit numeric model. Boogie + Z3 is the legacy transition and optional comparison route. |
| Loop invariants, read/write frames and termination | **Native VCG + direct SMT** | Add after scalar contracts. Require declared invariants and frames where relevant. Generate termination obligations for an explicit bounded-below, strictly decreasing measure. |
| Modular calls | **Native VCG + direct SMT**, **Lean** | Check the caller under the callee contract and check the exact provider separately. Use Lean when a kernel-checked composition proof is required. |
| Semantic equivalence, translation and ordered effects | **Lean** | Check proofs against the reference semantics for one supported fragment. |
| Ownership, cleanup, recursive termination and resource bounds | **Lean** | Expand as the relevant semantic and cost models become available. |
| Arithmetic or relational claims requiring a checked certificate | **cvc5 + Logos** | Use a separate route for supported formulas and bind each checked certificate to the exact query. |
| Concurrent protocols and progress | **TLA+** (candidate) | Evaluate with explicit model bounds and scheduling assumptions. |

```mermaid
flowchart LR
    S["Contract and exact source revision"] --> O["Typed proof obligation"]
    O --> P["Select backend by capability and evidence policy"]
    P --> B["Translate to backend input"]
    B --> T["Check translation correspondence"]
    B --> E["Obtain backend verdict, certificate, or proof"]
    T --> A["Admit evidence and check dependencies"]
    E --> A
    A --> R["Report result for the source obligation"]
```

The diagram shows the selected workflow. A backend result supports a source claim only when the translation correspondence and evidence meet policy. Record the exact subject revision, numeric or execution profile, assumptions, provider and dependency identities, backend and translator versions, and evidence artifact.

Report a claim as proved once its mandatory obligations and assumptions are discharged. Report open premises as conditional when the implication has been established. Confirm a counterexample against source semantics before reporting a source violation. Use `UNKNOWN` for inconclusive runs, including exhausted solver limits, `UNSUPPORTED` when no eligible route exists, and `ERROR` for tool or pipeline failures. Report finite-model results with their bounds.

## Native verification IR and condition generation

### Decision

The following requirements are normative for the target architecture.

| ID | Requirement |
| --- | --- |
| VER-ARCH-001 | LLMLang MUST own a versioned typed Verification IR (VIR) with explicit formal semantics, derived from the same resolved SPG used for compilation. |
| VER-ARCH-002 | LLMLang MUST own generation of verification conditions (VCG), including complete obligation enumeration and source attribution. No external verification framework may be necessary to generate required core obligations. |
| VER-ARCH-003 | Boogie, Why3, Viper, Dafny and similar verification frameworks MUST NOT be mandatory core dependencies or define the authoritative meaning of a claim. |
| VER-ARCH-004 | Solvers MUST be accessed through versioned capability/evidence adapters; solver-specific ASTs, text and scripts are transport artifacts, not canonical VIR or VCs. Direct Z3/cvc5 routes are initial candidates, not exclusive requirements. |
| VER-ARCH-005 | Compilation and verification MUST use identical resolved language semantics and exact provider/call/target identities; the VIR is a derived view, not a second source language or replacement for the SPG. |
| VER-ARCH-006 | The architecture MUST support independent proof checking; a strict policy requiring it MUST reject a naked solver verdict or unsupported certificate. |
| VER-ARCH-007 | Record TCB, assumptions, dependency closure, source/IR/query correspondence and evidence strength per claim. A conditional proof does not discharge its premises. |
| VER-ARCH-008 | Native generation and evidence admission MUST support incremental recomputation with sound invalidation and full recomputation as a reference. |
| VER-ARCH-009 | External frameworks MAY be explicitly selected as optional research, differential, legacy-replay or specialized routes under the same evidence policy. Agreement is not proof. |
| VER-ARCH-010 | The long-term objective is a machine-checked soundness theorem for the native VCG and its correspondence chain, initially in Lean. |
| VER-ARCH-011 | Distinguish solver-reported validity, independently checked evidence, conditional results, replayed counterexamples, bounded observations and unresolved results; never silently upgrade evidence. |
| VER-ARCH-012 | Building, installing and running the core verification path and its required CI tests MUST NOT require .NET, JVM, Boogie or Why3, directly or transitively, after the migration gate. Optional tools may use them; emitted program target runtimes are a separate decision. |

Here "core" means the default required Toolchain path from resolved SPG to
verification and publication decisions for admitted capabilities, including
obligation generation, direct solver adapters and evidence admission.
Optional specialized temporal/theorem-proving routes remain possible;
availability never waives a required obligation. In particular a TLA+
experiment on the JVM does not become a core prerequisite.

#### Semantic and proof boundary

```mermaid
flowchart TD
    S[Resolved versioned SPG and contracts] --> V[LLMLang-owned typed VIR]
    V --> G[LLMLang-owned VCG]
    G --> C[Canonical typed VCs and dependency manifest]
    C --> A[Versioned solver or proof adapter]
    A --> E[Verdict or certificate or witness]
    C --> K[Independent checker]
    E --> K
    E --> P[Evidence admission and claim report]
    K --> P
    S --> M[Compilation using same resolved semantics]
    V -. optional translation .-> X[External framework or differential oracle]
    X -. scoped evidence only .-> P
```

The canonical sequence binds each claim to its exact semantic revision.
Reuse the Contract IR and the typed relational-query work where applicable;
whether the internal VIR has multiple sub-IRs, SSA or a relational projection
is a research choice, not a new persistent package schema. Each obligation
must have a stable identity, source origin, exact typed formula, claim kind,
numeric/memory/effect/target profile, assumptions and dependency identities.
The VCG must account for all reachable behaviors, including errors, frames,
call admissibility, provider conformance and refinement, non-vacuity and
unsupported constructs. For loops distinguish initialization, preservation
and exit from termination (well-founded decrease). Model external effects
only under explicit assumptions; do not silently import native axioms.
Do not generate a weaker formula if the semantics are unsupported.

Let (S) be a well-formed resolved source subject in an admitted profile,
(C) a contract property, (A) explicit admissible assumptions, and
(L(S)) its VIR lowering. The target theorem is:

```text
well_formed(S, C, profile) and admitted(S, profile)
and source_to_VIR_correspondence(S, L(S), profile)
and generation_complete(L(S), C, A, VCs)
and (for every vc in VCs: valid_under(A, vc))
=> semantics(S, profile) satisfies C under A
```

Prove VCG soundness for the stated fragment (including extraction and
enumeration, or separately prove those stages); prove or independently
validate source-to-VIR and VIR-to-query correspondence. The implemented
generator must be connected to the formal definition by verified
implementation or checked per-artifact translation validation; a theorem
about a model alone is insufficient. For total correctness include
termination/progress hypotheses and obligations; for partial correctness
do not imply termination. Check assumptions for consistency and meaningful
admissible inputs. Do not infer machine-code correctness from a source
proof; source-to-binary preservation remains a separate obligation.

#### Common typed grammar for byte traversal

Extend the common Verification IR term grammar. Each encoded query must
carry an explicit new grammar version distinct from the existing
`llmlang.qf_lia.relational-query/2`. Bind that version to the canonical subject,
query and evidence identities. Keep the old Bool/Int version 2 decoder
and its accepted language unchanged. Each consumer must recognize the
version and support every construct used or reject the input. Reject
unknown versions, malformed arities, unbound references, sort mismatches
and noncanonical encodings. Never reinterpret new terms as old ones or
silently drop unsupported claims. There is no separate `traversal/v1`
language.

The common extension has these typed operations. The notation specifies
semantics independently of a solver or transport encoding.

| Form | Meaning |
| --- | --- |
| `BV8` | An eight-bit pattern. Byte equality compares all bits. Require equal scalar sorts with no implicit conversions. |
| `Array(T)` | A total logical function from mathematical integers to elements of sort Bool, Int or BV8. Exclude array equality from this fragment. |
| `select(a, i)` | Given an array of T and integer i, return its element of sort T at i. |
| `store(a, i, v)` | Given an array of T, integer i and value v of sort T, return an array of the same sort with only element i replaced by v. |
| `prefix(n, j ↦ p)` | Evaluate integer n outside the binder. Require Boolean p for every integer j with 0 ≤ j < n. The bound identity is local to p. An empty range is true. Reject capture, escaping references and nesting in this fragment. Do not substitute a sampled prefix for the symbolic bound. |

For the maintained `first_byte` case, model the immutable input as bytes
and the observation history as integer indices. Constrain the length to
[0, 2⁶⁴ − 1]. Source reads require
0 ≤ i < length. Prove every checked USize index computation lies in
[0, 2⁶⁴ − 1] on its path. Total logical arrays do not authorize a source
access. At ghost count k, record the actual read index i with
`store(indices, k, i)`, then increment k. Keep count and cursor distinct.
For a prefix of length n, require the single shared binder in
`prefix(n, j ↦ select(indices, j) = j ∧ select(bytes, j) ≠ needle)`.
At loop entry n is the observation count. Success requires a matching byte at the returned
position. Exhaustion excludes matches through the entire input.

Derive these obligations from typed operations and resolved identities.
Preserve ordered premises, path guards, error and progress obligations,
claim roles and polarity through lowering. Grammar support establishes
neither source correspondence nor independent checking. Existing trust,
migration and admission gates remain in force.

[Traversal alternatives](https://github.com/aivibeflow/LLMLang/blob/7f001d6f47fc04a74c65f679d228cfac305d2e91/research/formal-verification/RT-33/FIRST-BYTE-TYPED-PROFILE-PROPOSAL.md) record the design discussion.

#### Evidence and caching

For validity encoded as an unsatisfiable negation, independently check the
certificate against the exact formula, polarity, declarations, assumptions
and query bytes, including correspondence back to the source claim.
Lean kernel or a qualified checker (e.g. Logos for supported CPC evidence)
may serve this role; document the checker TCB, parser and accepted axioms.
Solver-only results may be admitted only under an explicit trusted-solver
policy, clearly distinguished from independently checked proof. Replaying
a candidate model against source semantics precedes a source violation.
Preserve existing report/status and run-history semantics: unknown, timeout,
unsupported, missing, malformed or failed required evidence blocks the
applicable publication gate; no new wire status or schema is adopted here.
A checked implication with outstanding premises remains conditional.

Cache keys and admissions must include exact subject/contract and provider
closure, profile, assumptions, VIR and VCG versions, canonical obligation
identity, adapter/query identity, solver/checker versions and proof policy.
Reject stale, substituted or incomplete results. Compare incremental results
and invalidation with full regeneration/rechecking; do not treat a cache hit
as additional proof.

### Migration and acceptance

This decision changes the target, not the implementation overnight. Preserve
the existing Boogie/Z3 route and required CI as an explicitly identified
legacy transition until all existing supported mandatory obligations have a
native route with equivalent or stronger evidence admission. Do not disable
checks, lower proof policy, or silently accept unsupported semantics to
remove a dependency. Freeze and replay the existing positive and negative
corpus, define the typed native slice, then run matched native/direct-SMT and
legacy routes in parallel. Review discrepancies against independent source
semantics, not majority voting. Validate checked certificates and mutations,
and check exact-provider, cache, failure and publication behavior. Before
switching defaults, require independent review and a clean build/install/
verification/required-CI run for the admitted profile without .NET, JVM,
Boogie or Why3. Move legacy tooling to opt-in jobs once the gate passes.
Thereafter unsupported capability requests fail closed; no automatic
managed-runtime fallback. Preserve pinned historical results with the
original tool and policy identities.

The research and rollout gates are in [PLAN §2.7](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/PLAN.md#27-native-verification-ir-and-certified-vcg)
and the [native VCG research protocol](../../research/formal-verification/RT-33/NATIVE-VCG-RESEARCH.md).
No implementation, proof or performance result is asserted by this ADR.

### Alternatives and consequences

Keeping Boogie mandatory would retain mature VC generation and diagnostics but
retain dependency and translation trust boundaries. Replacing it with Why3
would change runtime dependencies but not ownership of core VCG. A Lean-only
path would favor uniform checking but require proof automation for routine
contracts. The selected mixed approach preserves direct SMT throughput and
independent proof routes at the cost of implementing and maintaining a
native VCG, semantics and checker integration; solver heuristics,
counterexample diagnostics and scaling require measured comparisons.

## Self-hosted solver and certified checker

### Decision

The strategic target is an LLMLang-authored SAT/SMT solver **and** independently
certified proof checker, integrated with the canonical typed query IR and native VCG.
The solver is not the authority for source semantics; existing direct Z3/cvc5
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

#### Proof and trust boundaries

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

#### Interface, composition and cache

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

#### Bootstrap and rollout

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

## References

- [LLMLang verification coverage and backend matrix](../../research/formal-verification/VERIFICATION-COVERAGE.ru.md)
- [RT-07 modular proof closure comparison and replay](../../research/formal-verification/RT-07/RT-07-DAFNY-MODULAR-PROOF-CLOSURE-2026-11-25.md)
- [RT-33 backend selection and orchestration](../../research/formal-verification/RT-33/RT-33-PROOF-BACKEND-SELECTION-AND-ORCHESTRATION.md)
- [LL-028 backend-independent proof selection](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/PLAN.md#ll-028--define-backend-independent-proof-selection-and-evidence-orchestration)
