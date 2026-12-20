# Implementation plan for a self-hosted SAT/SMT solver

**Status:** The initial research criteria are complete for the declared profiles. Architecture is accepted in [ADR-083](draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md). The subsequent implementation, integration and qualification work remains open.
**Dependencies:** [native VCG](PLAN.md#27-native-verification-ir-and-certified-vcg),
[Lean](plan-lean.md), [bootstrap](plan-bootstrap.md), [trusted Toolchain](plan-trusted-toolchain.md),
RT-07/32/33/36. See the [research and benchmark protocol](research/formal-verification/RT-33/SELF-HOSTED-SMT-RESEARCH.md).
The plan is not a claim of existing solver, supported SMT-LIB logics, proof or benchmark results.

## A. Research and formalization

The [independent exit review](research/formal-verification/RT-33/RT-33-SMT-INITIAL-EXIT-REVIEW.md) confirms all six written criteria for the declared initial research profiles. The benchmark protocol is specified; measurement, production admission and bootstrap execution have their own later criteria.

| ID | Task and exit evidence |
| --- | --- |
| SMT-01 | Inventory Z3/cvc5/veriT and verified SAT/SMT research, pin versions, licenses, algorithm and proof boundaries; document reuse versus independent implementation. |
| SMT-02 | Formalize Boolean, numeric, bit-vector and initial theory semantics, sorted terms, total/partial operations and mathematical versus machine arithmetic; audit unsupported cases. [Checked four-bit semantics](research/formal-verification/RT-33/RT-33-TINY-BV-CHECKED-BOUNDARY.md). |
| SMT-03 | Specify typed query interfaces from canonical VCs, formula polarity, declaration and context identity; reuse the relational query IR instead of introducing an unrelated canonical model. [Frozen evidence cohort](research/formal-verification/RT-33/RT-33-SMT-EXACT-COHORT.md). |
| SMT-04 | Compare LRAT, DRAT, CPC, Alethe, LFSC and internal proof rules for supported scope, parser requirements, elaboration, trust steps and replay; select a narrow initial format. |
| SMT-05 | Map the TCB, checkers, parsers, axioms, compiler/runtime, external solvers, and exact artifact dependencies; identify independent root and open assumptions. [Frozen evidence cohort](research/formal-verification/RT-33/RT-33-SMT-EXACT-COHORT.md). |
| SMT-06 | Freeze independently labelled SAT/UNSAT and adversarial fixtures, SMT-LIB profiles and native VCG obligations with limits, oracle methods, reproducibility and measurement protocol. [Frozen evidence cohort](research/formal-verification/RT-33/RT-33-SMT-EXACT-COHORT.md). |

## B. Independently certified checker

| ID | Open task and exit evidence |
| --- | --- |
| SMT-07 | Implement a small LLMLang SAT certificate checker (candidate LRAT); reject invalid references, malformed clauses and empty/missing proof endings. |
| SMT-08 | Machine-check checker soundness in Lean and bind the actual implementation to its formal definition; audit every axiom and proof dependency. |
| SMT-09 | Extend the checker to initial SMT theory certificates, explicit rule/premise validation and supported external format adapters. Reject unjustified steps in strict mode. [Bound rational combination evidence](research/formal-verification/RT-33/RT-33-LINEAR-CERTIFICATE-BINDING.md). |
| SMT-10 | Prove or independently validate parsing, decoding and resource-safe rejection of malformed/adversarial certificates against exact input semantics. [Bounded DIMACS text evidence](research/formal-verification/RT-33/RT-33-LLMLANG-LRAT-DIMACS.md). |
| SMT-11 | Bind certificates/models to canonical query, polarity, declarations, assumptions, scope and source VC correspondence; test swapped formula and stale context. [Bounded DIMACS text evidence](research/formal-verification/RT-33/RT-33-LLMLANG-LRAT-DIMACS.md). |
| SMT-12 | Integrate the checker with supported external solver certificate/model routes; exercise verified versus solver-only and conditional evidence policy. [Bound rational combination evidence](research/formal-verification/RT-33/RT-33-LINEAR-CERTIFICATE-BINDING.md). |

## C. SAT core

| ID | Open task and exit evidence |
| --- | --- |
| SMT-13 | Implement reference DPLL over typed propositional formulas/CNF; state search invariants and deterministic fixtures. |
| SMT-14 | Prove DPLL soundness, completeness and termination within its finite profile without cutoff; validate actual implementation and limited-run dispositions. |
| SMT-15 | Implement CDCL with propagation, conflict analysis, backtracking, restart policy and resource limits. |
| SMT-16 | Prove learned clause entailment, conflict handling and backjumping invariants; test false lemmas and lost assumptions. |
| SMT-17 | Prove equivalence of watched literals, simplification, clause deletion and other optimizations to the specified transition/search semantics; measure cost separately. |
| SMT-18 | Produce checkable UNSAT certificates and complete SAT models; independently validate every result under the selected policy. |
| SMT-19 | Implement incremental SAT assumptions and scoped contexts, test push/pop, interruption, learned-clause scope and fresh versus reused solving. |

## D. Theory modules and combination

Each task must define exact semantics and capability profile, prove or
independently check its procedure and proof rules, validate model production
and refusal of unsupported cases, and add positive, negative, adversarial and
differential fixtures. The logic names are candidate coverage targets, not
claims of exhaustive support or mutually exclusive profiles.

| ID | Open task / candidate profile |
| --- | --- |
| SMT-20 | Propositional Boolean reasoning and CNF correspondence (core Boolean fragment, DIMACS and SMT-LIB Boolean formulas). |
| SMT-21 | Fixed-width bit vectors (QF_BV): bit blasting, signed/unsigned, shifts, overflow encodings, model reconstruction. [Checked four-bit semantics](research/formal-verification/RT-33/RT-33-TINY-BV-CHECKED-BOUNDARY.md). |
| SMT-22 | Equality and uninterpreted functions (QF_UF): congruence closure, explanations, model congruence. |
| SMT-23 | Linear real/rational arithmetic (QF_LRA): exact arithmetic and validated simplex or Farkas certificates. [Bound rational combination evidence](research/formal-verification/RT-33/RT-33-LINEAR-CERTIFICATE-BINDING.md). |
| SMT-24 | Linear integer arithmetic (QF_LIA): integrality, branching/cuts, proof/model validity rather than rational relaxation alone. |
| SMT-25 | Extensional arrays (QF_AX, then supported combined logics): select/store, extensional witnesses, index/value sorts. |
| SMT-26 | Floating point (QF_FP and supported combinations): rounding, NaN, infinities, signed zero, subnormals and exact lowering. |
| SMT-27 | Algebraic datatypes (QF_DT): constructors, selectors, discriminators, acyclicity and admitted inductive semantics. |
| SMT-28 | Strings and sequences (QF_S/QF_SLIA where applicable): alphabet/encoding, lengths, operations, profile-specific undecided cases. |
| SMT-29 | Nonlinear arithmetic (QF_NIA/QF_NRA): investigate supported fragments and explicit incomplete/unknown outcomes; no general integer completeness claim. |
| SMT-30 | Quantifier handling: scoped instantiation, substitution, triggers, proof/model semantics and incomplete results; no unrestricted first-order decision procedure claim. |
| SMT-31 | Theory combinations: check hypotheses of combination methods, shared equality/constraints, consistency of composed models and explanation/proof rules for admitted combinations. |

## E. Integration, independence and certification

| ID | Open task and exit evidence |
| --- | --- |
| SMT-32 | Direct typed LLMLang API with capability and evidence negotiation, query identity, limits, and cancellation. |
| SMT-33 | SMT-LIB input/output with exact profile validation and round-trip correspondence, including commands and assumptions; reject unsupported inputs. |
| SMT-34 | Incremental SMT push/pop, assumptions, theory-state reset and model/proof scope across query sequences; compare fresh replay. |
| SMT-35 | Integrate proof/model and optional solver-state caching with exact query/semantic/algorithm/checker/policy keys; challenge stale entries and compare full recomputation. |
| SMT-36 | Parallel independent obligations with isolated or correctly scoped contexts, deterministic evidence binding, resource budgets and cancellation; check race and cross-context isolation. |
| SMT-37 | Differential evaluation against pinned Z3/cvc5 and independent ground truth; record coverage, disagreements, false admissions, limits, cost and evidence levels. |
| SMT-38 | Bind soundness theorems and source to exact solver/checker binaries and build profiles, with independent compiler correspondence or per-artifact validation and explicit trusted inputs. |
| SMT-39 | Promote native routes per profile only after independent review, complete mandatory scope and equivalent/stronger evidence, unchanged required CI/publication gates; preserve uncovered external routes. |
| SMT-40 | Qualify the self-hosted bootstrap chain using an independently justified seed/root, replayed evidence and clean builds; audit TCB, proof dependencies and rollback, never circular self-certification. |

## Maturity and dependencies

| Milestone | Required evidence |
| --- | --- |
| Independent Verification | Native VIR/VCG and external solvers with independently justified checking for supported certificates; separate VCG gates remain applicable. |
| Self-hosted Verification | LLMLang-authored checker and solver for declared profiles, independently checked proofs/models and non-regression. |
| Certified Self-hosted Toolchain | Machine-checked soundness, implementation and artifact correspondence, explicit TCB and independently justified bootstrap for the declared profiles. |

```mermaid
flowchart LR
    A[Semantics and trust inventory] --> B[Certified checker]
    B --> C[External evidence integration]
    B --> D[SAT search and certificates]
    D --> T[Theory modules and combinations]
    T --> I[Incremental integration and comparison]
    C --> I
    I --> G[Exact artifact and profile gate]
    G --> H[Independently justified self-hosted bootstrap]
```

A checker can be adopted before the native search; independent work may run
in parallel. ADR-082's native VCG gate does not require SMT-40. Keep existing
solver routes operational; no obligation, checker policy or required CI may
be disabled to pass a migration. Scope every proof and result, report limits
and dependencies, preserve pinning and historical experimental evidence.
