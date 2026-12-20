# Implementation plan for a self-hosted SAT/SMT solver

**Status:** The initial research criteria are complete for the declared profiles. Architecture is accepted in [ADR-083](draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md). The subsequent implementation, integration and qualification work remains open.
**Dependencies:** [native VCG](PLAN.md#27-native-verification-ir-and-certified-vcg),
[Lean](plan-lean.md), [bootstrap](plan-bootstrap.md), [trusted Toolchain](plan-trusted-toolchain.md),
RT-07/32/33/36. See the [research and benchmark protocol](research/formal-verification/RT-33/SELF-HOSTED-SMT-RESEARCH.md).
The plan is not a claim of existing solver, supported SMT-LIB logics, proof or benchmark results.

## Task register

| ID | Status | Depends on | ADRs | Edition / profile | Acceptance | Negative control | Evidence | Remaining |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| SMT-01 | done | - | 083 | Declared solver and evidence profile | Inventory Z3/cvc5/veriT and verified SAT/SMT research, pin versions, licenses, algorithm and proof boundaries; document reuse versus independent implementation. | Detect an unpinned tool or undocumented transfer of trust. | [Initial research exit review](research/formal-verification/RT-33/RT-33-SMT-INITIAL-EXIT-REVIEW.md) | - |
| SMT-02 | done | - | 083 | Declared solver and evidence profile | Formalize Boolean, numeric, bit-vector and initial theory semantics, sorted terms, total/partial operations and mathematical versus machine arithmetic; audit unsupported cases. | Distinguish overflow from mathematical arithmetic and reject unsupported terms. | [Initial research exit review](research/formal-verification/RT-33/RT-33-SMT-INITIAL-EXIT-REVIEW.md) · [Checked four-bit semantics](research/formal-verification/RT-33/RT-33-TINY-BV-CHECKED-BOUNDARY.md) | - |
| SMT-03 | done | - | 083 | Declared solver and evidence profile | Specify typed query interfaces from canonical VCs, formula polarity, declaration and context identity; reuse the relational query IR instead of introducing an unrelated canonical model. | Reject a query with reversed polarity or stale declarations. | [Initial research exit review](research/formal-verification/RT-33/RT-33-SMT-INITIAL-EXIT-REVIEW.md) · [Frozen evidence cohort](research/formal-verification/RT-33/RT-33-SMT-EXACT-COHORT.md) | - |
| SMT-04 | done | - | 083 | Declared solver and evidence profile | Compare LRAT, DRAT, CPC, Alethe, LFSC and internal proof rules for supported scope, parser requirements, elaboration, trust steps and replay; select a narrow initial format. | Reject an unsupported proof step under strict policy. | [Initial research exit review](research/formal-verification/RT-33/RT-33-SMT-INITIAL-EXIT-REVIEW.md) | - |
| SMT-05 | done | - | 083 | Declared solver and evidence profile | Map the TCB, checkers, parsers, axioms, compiler/runtime, external solvers, and exact artifact dependencies; identify independent root and open assumptions. | Expose an unrecorded axiom or checker dependency. | [Initial research exit review](research/formal-verification/RT-33/RT-33-SMT-INITIAL-EXIT-REVIEW.md) · [Frozen evidence cohort](research/formal-verification/RT-33/RT-33-SMT-EXACT-COHORT.md) | - |
| SMT-06 | done | - | 083 | Declared solver and evidence profile | Freeze independently labelled SAT/UNSAT and adversarial fixtures, SMT-LIB profiles and native VCG obligations with limits, oracle methods, reproducibility and measurement protocol. | Reject circular labels derived from the solver being evaluated. | [Initial research exit review](research/formal-verification/RT-33/RT-33-SMT-INITIAL-EXIT-REVIEW.md) · [Frozen evidence cohort](research/formal-verification/RT-33/RT-33-SMT-EXACT-COHORT.md) | - |
| SMT-07 | planned | SMT-04 | 083 | Declared solver and evidence profile | Implement a small LLMLang SAT certificate checker (candidate LRAT); reject invalid references, malformed clauses and empty/missing proof endings. | Reject a missing conclusion or an invalid clause reference. | - | Implement a SAT certificate checker. |
| SMT-08 | planned | SMT-07 | 083 | Declared solver and evidence profile | Machine-check checker soundness in Lean and bind the actual implementation to its formal definition; audit every axiom and proof dependency. | Reject a proof that does not correspond to the implementation. | - | Prove checker soundness. |
| SMT-09 | planned | SMT-04, SMT-07 | 083 | Declared solver and evidence profile | Extend the checker to initial SMT theory certificates, explicit rule/premise validation and supported external format adapters. Reject unjustified steps in strict mode. | Reject a rule with a missing or false theory premise. | [Bound rational combination evidence](research/formal-verification/RT-33/RT-33-LINEAR-CERTIFICATE-BINDING.md) | Check initial theory certificates. |
| SMT-10 | planned | SMT-07 | 083 | Declared solver and evidence profile | Prove or independently validate parsing, decoding and resource-safe rejection of malformed/adversarial certificates against exact input semantics. | Reject truncated, ambiguous or oversized input. | [Bounded DIMACS text evidence](research/formal-verification/RT-33/RT-33-LLMLANG-LRAT-DIMACS.md) | Validate certificate decoding. |
| SMT-11 | planned | SMT-03, SMT-07 | 083 | Declared solver and evidence profile | Bind certificates/models to canonical query, polarity, declarations, assumptions, scope and source VC correspondence; test swapped formula and stale context. | Reject a swapped formula or stale assumption context. | [Bounded DIMACS text evidence](research/formal-verification/RT-33/RT-33-LLMLANG-LRAT-DIMACS.md) | Bind evidence to the exact query. |
| SMT-12 | planned | SMT-09, SMT-11 | 083 | Declared solver and evidence profile | Integrate the checker with supported external solver certificate/model routes; exercise verified versus solver-only and conditional evidence policy. | Distinguish a solver-only verdict from a checked certificate. | [Bound rational combination evidence](research/formal-verification/RT-33/RT-33-LINEAR-CERTIFICATE-BINDING.md) | Integrate external evidence. |
| SMT-13 | planned | - | 083 | Initial SAT fragment | Implement reference DPLL over typed propositional formulas/CNF; state search invariants and deterministic fixtures. | Check empty clauses and contradictory assumptions independently. | - | Implement reference DPLL. |
| SMT-14 | planned | SMT-13 | 083 | Initial SAT fragment | Prove DPLL soundness, completeness and termination within its finite profile without cutoff; validate actual implementation and limited-run dispositions. | Report a bounded cutoff as unresolved. | - | Prove the DPLL profile. |
| SMT-15 | planned | - | 083 | Initial SAT fragment | Implement CDCL with propagation, conflict analysis, backtracking, restart policy and resource limits. | Exercise a conflict that requires nonchronological backtracking. | - | Implement CDCL. |
| SMT-16 | planned | SMT-15 | 083 | Initial SAT fragment | Prove learned clause entailment, conflict handling and backjumping invariants; test false lemmas and lost assumptions. | Reject a learned clause that does not follow from active assumptions. | - | Prove conflict-analysis invariants. |
| SMT-17 | planned | SMT-16 | 083 | Initial SAT fragment | Prove equivalence of watched literals, simplification, clause deletion and other optimizations to the specified transition/search semantics; measure cost separately. | Detect a changed result when deleting a clause or moving a watch. | - | Validate search optimizations. |
| SMT-18 | planned | SMT-15 | 083 | Initial SAT fragment | Produce checkable UNSAT certificates and complete SAT models; independently validate every result under the selected policy. | Reject an incomplete model or a mutated refutation. | - | Produce independently checked evidence. |
| SMT-19 | planned | SMT-15 | 083 | Initial SAT fragment | Implement incremental SAT assumptions and scoped contexts, test push/pop, interruption, learned-clause scope and fresh versus reused solving. | Reject a reused lemma after popping its assumptions. | - | Check incremental SAT. |
| SMT-20 | planned | - | 083 | Initial SAT fragment | Propositional Boolean reasoning and CNF correspondence (core Boolean fragment, DIMACS and SMT-LIB Boolean formulas). | Check an invalid projection of auxiliary CNF variables. | - | Check propositional reasoning. |
| SMT-21 | planned | - | 083 | Candidate theory profile | Fixed-width bit vectors (QF_BV): bit blasting, signed/unsigned, shifts, overflow encodings, model reconstruction. | Distinguish signed and unsigned comparisons at width boundaries. | [Checked four-bit semantics](research/formal-verification/RT-33/RT-33-TINY-BV-CHECKED-BOUNDARY.md) | Check bit-vector reasoning. |
| SMT-22 | planned | - | 083 | Candidate theory profile | Equality and uninterpreted functions (QF_UF): congruence closure, explanations, model congruence. | Reject a congruence explanation with an absent equality. | - | Check uninterpreted functions. |
| SMT-23 | planned | - | 083 | Candidate theory profile | Linear real/rational arithmetic (QF_LRA): exact arithmetic and validated simplex or Farkas certificates. | Reject a certificate with an invalid multiplier. | [Bound rational combination evidence](research/formal-verification/RT-33/RT-33-LINEAR-CERTIFICATE-BINDING.md) | Check linear rational arithmetic. |
| SMT-24 | planned | - | 083 | Candidate theory profile | Linear integer arithmetic (QF_LIA): integrality, branching/cuts, proof/model validity rather than rational relaxation alone. | Distinguish a rational solution from a valid integer model. | - | Check linear integer arithmetic. |
| SMT-25 | planned | - | 083 | Candidate theory profile | Extensional arrays (QF_AX, then supported combined logics): select/store, extensional witnesses, index/value sorts. | Reject an extensional witness with the wrong index sort. | - | Check extensional arrays. |
| SMT-26 | planned | - | 083 | Candidate theory profile | Floating point (QF_FP and supported combinations): rounding, NaN, infinities, signed zero, subnormals and exact lowering. | Exercise NaN, signed zero and rounding boundaries. | - | Check floating point. |
| SMT-27 | planned | - | 083 | Candidate theory profile | Algebraic datatypes (QF_DT): constructors, selectors, discriminators, acyclicity and admitted inductive semantics. | Reject a model that identifies disjoint constructors. | - | Check algebraic datatypes. |
| SMT-28 | planned | - | 083 | Candidate theory profile | Strings and sequences (QF_S/QF_SLIA where applicable): alphabet/encoding, lengths, operations, profile-specific undecided cases. | Reject a sequence model with a wrong length or alphabet. | - | Check strings and sequences. |
| SMT-29 | planned | - | 083 | Candidate theory profile | Nonlinear arithmetic (QF_NIA/QF_NRA): investigate supported fragments and explicit incomplete/unknown outcomes; no general integer completeness claim. | Report an unsupported nonlinear case as unresolved. | - | Investigate nonlinear arithmetic. |
| SMT-30 | planned | - | 083 | Candidate theory profile | Quantifier handling: scoped instantiation, substitution, triggers, proof/model semantics and incomplete results; no unrestricted first-order decision procedure claim. | Reject an instantiation that captures a free variable. | - | Check quantified reasoning. |
| SMT-31 | planned | SMT-22 | 083 | Candidate theory profile | Theory combinations: check hypotheses of combination methods, shared equality/constraints, consistency of composed models and explanation/proof rules for admitted combinations. | Reject an inconsistent cross-theory model. | - | Validate theory combinations. |
| SMT-32 | planned | SMT-03 | 083 | Declared solver and evidence profile | Direct typed LLMLang API with capability and evidence negotiation, query identity, limits, and cancellation. | Reject an unsupported capability or mismatched query identity. | - | Expose a direct typed solver API. |
| SMT-33 | planned | SMT-03 | 083 | Declared solver and evidence profile | SMT-LIB input/output with exact profile validation and round-trip correspondence, including commands and assumptions; reject unsupported inputs. | Reject unsupported commands or a changed round-trip query. | - | Validate SMT-LIB I/O. |
| SMT-34 | planned | SMT-32 | 083 | Declared solver and evidence profile | Incremental SMT push/pop, assumptions, theory-state reset and model/proof scope across query sequences; compare fresh replay. | Reject a theory lemma from a popped context. | - | Check incremental SMT. |
| SMT-35 | planned | SMT-11, SMT-32 | 083 | Declared solver and evidence profile | Integrate proof/model and optional solver-state caching with exact query/semantic/algorithm/checker/policy keys; challenge stale entries and compare full recomputation. | Reject a stale cache entry after a query, checker or policy change. | - | Check exact evidence caching. |
| SMT-36 | planned | SMT-32 | 083 | Declared solver and evidence profile | Parallel independent obligations with isolated or correctly scoped contexts, deterministic evidence binding, resource budgets and cancellation; check race and cross-context isolation. | Reject a certificate from a different parallel request. | - | Check parallel obligation isolation. |
| SMT-37 | planned | SMT-06 | 083 | Declared solver and evidence profile | Differential evaluation against pinned Z3/cvc5 and independent ground truth; record coverage, disagreements, false admissions, limits, cost and evidence levels. | Keep disagreements unresolved in the absence of independent evidence. | - | Run differential evaluation. |
| SMT-38 | planned | SMT-05, SMT-08 | 083 | Declared solver and evidence profile | Bind soundness theorems and source to exact solver/checker binaries and build profiles, with independent compiler correspondence or per-artifact validation and explicit trusted inputs. | Reject evidence for a different binary or build profile. | - | Bind proofs to executable artifacts. |
| SMT-39 | planned | SMT-37, SMT-38 | 083 | Declared solver and evidence profile | Promote native routes per profile only after independent review, complete mandatory scope and equivalent/stronger evidence, unchanged required CI/publication gates; preserve uncovered external routes. | Keep the old route if candidate evidence is weaker. | - | Qualify native routes. |
| SMT-40 | planned | SMT-39 | 083 | Declared solver and evidence profile | Qualify the self-hosted bootstrap chain using an independently justified seed/root, replayed evidence and clean builds; audit TCB, proof dependencies and rollback, never circular self-certification. | Reject a bootstrap chain that relies on circular self-certification. | - | Qualify the self-hosted bootstrap chain. |

## A. Research and formalization

The [independent exit review](research/formal-verification/RT-33/RT-33-SMT-INITIAL-EXIT-REVIEW.md) confirms all six written criteria for the declared initial research profiles. The benchmark protocol is specified; measurement, production admission and bootstrap execution have their own later criteria.

### SMT-01. Inventory prior implementations and research

Inventory Z3/cvc5/veriT and verified SAT/SMT research, pin versions, licenses, algorithm and proof boundaries; document reuse versus independent implementation.

### SMT-02. Formalize term and theory semantics

Formalize Boolean, numeric, bit-vector and initial theory semantics, sorted terms, total/partial operations and mathematical versus machine arithmetic; audit unsupported cases.

### SMT-03. Specify the canonical query interface

Specify typed query interfaces from canonical VCs, formula polarity, declaration and context identity; reuse the relational query IR instead of introducing an unrelated canonical model.

### SMT-04. Compare proof formats

Compare LRAT, DRAT, CPC, Alethe, LFSC and internal proof rules for supported scope, parser requirements, elaboration, trust steps and replay; select a narrow initial format.

### SMT-05. Map the trust boundary

Map the TCB, checkers, parsers, axioms, compiler/runtime, external solvers, and exact artifact dependencies; identify independent root and open assumptions.

### SMT-06. Freeze independent benchmarks

Freeze independently labelled SAT/UNSAT and adversarial fixtures, SMT-LIB profiles and native VCG obligations with limits, oracle methods, reproducibility and measurement protocol.


## B. Independently certified checker

### SMT-07. Implement a SAT certificate checker

Implement a small LLMLang SAT certificate checker (candidate LRAT); reject invalid references, malformed clauses and empty/missing proof endings.

### SMT-08. Prove checker soundness

Machine-check checker soundness in Lean and bind the actual implementation to its formal definition; audit every axiom and proof dependency.

### SMT-09. Check initial theory certificates

Extend the checker to initial SMT theory certificates, explicit rule/premise validation and supported external format adapters. Reject unjustified steps in strict mode.

### SMT-10. Validate certificate decoding

Prove or independently validate parsing, decoding and resource-safe rejection of malformed/adversarial certificates against exact input semantics.

### SMT-11. Bind evidence to the exact query

Bind certificates/models to canonical query, polarity, declarations, assumptions, scope and source VC correspondence; test swapped formula and stale context.

### SMT-12. Integrate external evidence

Integrate the checker with supported external solver certificate/model routes; exercise verified versus solver-only and conditional evidence policy.


## C. SAT core

### SMT-13. Implement reference DPLL

Implement reference DPLL over typed propositional formulas/CNF; state search invariants and deterministic fixtures.

### SMT-14. Prove the DPLL profile

Prove DPLL soundness, completeness and termination within its finite profile without cutoff; validate actual implementation and limited-run dispositions.

### SMT-15. Implement CDCL

Implement CDCL with propagation, conflict analysis, backtracking, restart policy and resource limits.

### SMT-16. Prove conflict-analysis invariants

Prove learned clause entailment, conflict handling and backjumping invariants; test false lemmas and lost assumptions.

### SMT-17. Validate search optimizations

Prove equivalence of watched literals, simplification, clause deletion and other optimizations to the specified transition/search semantics; measure cost separately.

### SMT-18. Produce independently checked evidence

Produce checkable UNSAT certificates and complete SAT models; independently validate every result under the selected policy.

### SMT-19. Check incremental SAT

Implement incremental SAT assumptions and scoped contexts, test push/pop, interruption, learned-clause scope and fresh versus reused solving.


## D. Theory modules and combination

Each task must define exact semantics and capability profile, prove or
independently check its procedure and proof rules, validate model production
and refusal of unsupported cases, and add positive, negative, adversarial and
differential fixtures. The logic names are candidate coverage targets, not
claims of exhaustive support or mutually exclusive profiles.

### SMT-20. Check propositional reasoning

Propositional Boolean reasoning and CNF correspondence (core Boolean fragment, DIMACS and SMT-LIB Boolean formulas).

### SMT-21. Check bit-vector reasoning

Fixed-width bit vectors (QF_BV): bit blasting, signed/unsigned, shifts, overflow encodings, model reconstruction.

### SMT-22. Check uninterpreted functions

Equality and uninterpreted functions (QF_UF): congruence closure, explanations, model congruence.

### SMT-23. Check linear rational arithmetic

Linear real/rational arithmetic (QF_LRA): exact arithmetic and validated simplex or Farkas certificates.

### SMT-24. Check linear integer arithmetic

Linear integer arithmetic (QF_LIA): integrality, branching/cuts, proof/model validity rather than rational relaxation alone.

### SMT-25. Check extensional arrays

Extensional arrays (QF_AX, then supported combined logics): select/store, extensional witnesses, index/value sorts.

### SMT-26. Check floating point

Floating point (QF_FP and supported combinations): rounding, NaN, infinities, signed zero, subnormals and exact lowering.

### SMT-27. Check algebraic datatypes

Algebraic datatypes (QF_DT): constructors, selectors, discriminators, acyclicity and admitted inductive semantics.

### SMT-28. Check strings and sequences

Strings and sequences (QF_S/QF_SLIA where applicable): alphabet/encoding, lengths, operations, profile-specific undecided cases.

### SMT-29. Investigate nonlinear arithmetic

Nonlinear arithmetic (QF_NIA/QF_NRA): investigate supported fragments and explicit incomplete/unknown outcomes; no general integer completeness claim.

### SMT-30. Check quantified reasoning

Quantifier handling: scoped instantiation, substitution, triggers, proof/model semantics and incomplete results; no unrestricted first-order decision procedure claim.

### SMT-31. Validate theory combinations

Theory combinations: check hypotheses of combination methods, shared equality/constraints, consistency of composed models and explanation/proof rules for admitted combinations.


## E. Integration, independence and certification

### SMT-32. Expose a direct typed solver API

Direct typed LLMLang API with capability and evidence negotiation, query identity, limits, and cancellation.

### SMT-33. Validate SMT-LIB I/O

SMT-LIB input/output with exact profile validation and round-trip correspondence, including commands and assumptions; reject unsupported inputs.

### SMT-34. Check incremental SMT

Incremental SMT push/pop, assumptions, theory-state reset and model/proof scope across query sequences; compare fresh replay.

### SMT-35. Check exact evidence caching

Integrate proof/model and optional solver-state caching with exact query/semantic/algorithm/checker/policy keys; challenge stale entries and compare full recomputation.

### SMT-36. Check parallel obligation isolation

Parallel independent obligations with isolated or correctly scoped contexts, deterministic evidence binding, resource budgets and cancellation; check race and cross-context isolation.

### SMT-37. Run differential evaluation

Differential evaluation against pinned Z3/cvc5 and independent ground truth; record coverage, disagreements, false admissions, limits, cost and evidence levels.

### SMT-38. Bind proofs to executable artifacts

Bind soundness theorems and source to exact solver/checker binaries and build profiles, with independent compiler correspondence or per-artifact validation and explicit trusted inputs.

### SMT-39. Qualify native routes

Promote native routes per profile only after independent review, complete mandatory scope and equivalent/stronger evidence, unchanged required CI/publication gates; preserve uncovered external routes.

### SMT-40. Qualify the self-hosted bootstrap chain

Qualify the self-hosted bootstrap chain using an independently justified seed/root, replayed evidence and clean builds; audit TCB, proof dependencies and rollback, never circular self-certification.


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
