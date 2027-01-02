# ADR-082 — Own the Verification IR and verification condition generator

- **Status** — Accepted
- **Accepted** — 2026-12-18
- **Date** — 2026-12-18
- **Scope** — Core verification architecture, evidence boundaries and migration
- **Amends** — [ADR-018](018-formal-verification-backends.md) (backend priority and VC generation only)
- **Tracking** — [#1091](https://github.com/aivibeflow/LLMLang/issues/1091)

## Context

ADR-018 selected Boogie + Z3 as the initial scalar route. The draft server's
`boogie_lower.rs`, `boogie_verify.rs` and `boogie_process.rs` currently
implement that route, including a managed .NET dependency. RT-07 already
investigates a canonical typed relational query IR and source correspondence;
RT-32 investigates SPG-to-Lean correspondence; RT-33 compares Why3/Boogie
and caches evidence. These are foundations, not a general certified VCG.
Owning the semantics and generation makes it possible to certify the
pipeline, control incremental invalidation and avoid managed runtime
dependencies. The implementation language of an external verifier is not
itself evidence of unsoundness.

## Decision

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

### Semantic and proof boundary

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

### Common typed grammar for byte traversal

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

### Evidence and caching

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

### Self-hosted solver extension

[ADR-083](083-self-hosted-sat-smt-and-certified-proof-checking.md) adds the strategic native SAT/SMT solver and independently certified LLMLang checker. It does not change the solver-independent canonical query or native VCG migration gate: direct external SMT remains eligible, and native solver promotion proceeds within independently justified profiles without circular trust or reduced evidence policy.

## Migration and acceptance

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

The research and rollout gates are in [PLAN §2.7](../../PLAN.md#27-native-verification-ir-and-certified-vcg)
and the [native VCG research protocol](../../research/formal-verification/RT-33/NATIVE-VCG-RESEARCH.md).
No implementation, proof or performance result is asserted by this ADR.

## Alternatives and consequences

Keeping Boogie mandatory would retain mature VC generation and diagnostics but
retain dependency and translation trust boundaries. Replacing it with Why3
would change runtime dependencies but not ownership of core VCG. A Lean-only
path would favor uniform checking but require proof automation for routine
contracts. The selected mixed approach preserves direct SMT throughput and
independent proof routes at the cost of implementing and maintaining a
native VCG, semantics and checker integration; solver heuristics,
counterexample diagnostics and scaling require measured comparisons.
