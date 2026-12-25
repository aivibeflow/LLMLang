# Verification plan for LLMLang

**Proposed implementation sequence for [G3–G5 and G7–G9](goals.md).** The first deliverable is a theorem about the decision reached by the ordinary server for a small language fragment. Extend the same argument to larger profiles, then compose it with separate system and machine-code proofs.

This plan connects [native verification](PLAN.md#27-native-verification-ir-and-certified-vcg), [solver checking](plan-smt.md), [independent toolchain review](plan-trusted-toolchain.md) and [binary verification](plan-lean.md). The V labels below identify work in this document. Existing research criteria and release gates retain their status.

## 1. State the guarantee before choosing the implementation

Let P be an exact source revision, C its reviewed contract, K the language version, supported profile, bindings, assumptions and strict policy, and E the submitted evidence. Let s be an initial state. Define execution and contract meaning independently of the generator. The proposed source theorem has this shape in Lean notation.

```lean
theorem verifier_sound (K : Context) (P : Source) (C : Contract) (E : Evidence)
    (accepted : verifyStrict K P C E = .accepted) :
    Admitted K P C ∧
    ∀ s, AssumptionsHold K s → Pre K C s →
      Safe K P s ∧
      (∀ o, Executes K P s o → Allowed K C s o)
```

This is a theorem target. The identifiers are illustrative. Admission must establish that the subject is well formed, supported and bound to the checked claim. Safety excludes forbidden faults and stuck states. Modeled errors are observable outcomes. Allowed outcomes include required state changes and frame conditions on untouched state. The quantified statement is partial correctness. Total correctness also requires termination for every admitted execution. State explicit fairness premises for progress claims.

Keep contract adequacy separate. Review precondition satisfiability, requirements coverage and observable effects under the [contract quality plan](plan-contract-quality.md). A proof under an impossible precondition would give a user no usable guarantee.

## 2. Start from the checked fragment

At revision `153976c6`, [VCG-09](PLAN.md#27-native-verification-ir-and-certified-vcg) covers an initial scalar fragment. [Closure.lean](research/formal-verification/RT-33/VCG-COMPLETE-ARTIFACT-01/Closure.lean) proves `artifact_sound`. Given successful decoding and exact equality to the generated symbolic paths, any postcondition holds on all selected paths exactly when it holds on the modeled source observation.

The [artifact study](research/formal-verification/RT-33/RT-33-VCG-COMPLETE-ARTIFACT.md) checks eight paths for three stored bodies. The grammar admits one I64 argument, a return or checked addition by a literal, and an optional signed comparison. The theorem quantifies over model states. The archived JSON reader, production parser and server admission still need correspondence arguments. The [production matrix](research/formal-verification/RT-33/RT-33-PRODUCTION-CORRESPONDENCE-MATRIX.md) identifies the gap between research checks and the ordinary route.

**First proof task** — derive both premises of `artifact_sound` from a successful check of the actual input and emitted paths. Then establish that the checked certificates imply the postcondition on every selected path. An implementation that accepts only an empty set of programs would satisfy the implication vacuously, so require a successful ordinary submission too.

## 3. Compose the proofs

```mermaid
flowchart TD
    S[Exact source and contract] --> G[Resolved typed SPG]
    G --> I[Verification IR]
    I --> O[Complete set of obligations]
    O --> Q[Canonical queries]
    Q --> F[Proof search]
    Q --> C[Independent certificate check]
    F --> C
    S --> A[Check identities and full coverage]
    O --> A
    C --> A
    A --> V[Source soundness theorem]
    G --> B[Build linked image]
    B --> T[Checked translation and loading]
    V --> M[Machine behavior theorem]
    T --> M
```

For the first implementation, independently validate each emitted artifact against a small Lean model. This lets the generator evolve while the validator checks the exact output. It costs replay time and requires a checked reader. A verified implementation can later replace replay for a covered step if its executable correspondence is established.

| Work | Required argument | Exit evidence and failure control |
|---|---|---|
| V1. Source and contract | Prove that accepted decoding and resolution preserve the meaning of P and C under K. Check canonical bytes, types, bindings and observation boundaries. | Replay the supported grammar through the real parser and independent decoder. Reject a substituted contract, wrong binding and unsupported syntax. |
| V2. Lowering | Show every admitted source behavior is represented in the typed verification IR (VIR), including faults, effects and final state. | Prove the simulation by syntax cases. Detect a changed signed comparison and a lost error tag. |
| V3. Generation | Prove `vcg_sound` by induction on the supported constructs. Validity of all generated conditions must imply safety and the required postcondition. | Derive path coverage from semantics and check the entire emitted list. Delete the overflow path, invert a guard and change a final cell. |
| V4. Encoding | Show that unsatisfiability of the exact query for premises and negated conclusion implies the required condition. Preserve sorts, scopes and arithmetic. | Replay typed queries. Reject an extra premise, a polarity swap and an altered integer width. |
| V5. Certificates | Prove `checker_sound` for accepted proof rules and their composition. Cover parsing, side conditions, resource limits and the actual checker implementation. | Bind the certificate to the exact query. Reject unknown rules, malformed proofs and unrelated certificates. Replay counterexamples against source semantics. |
| V6. Admission | Prove the server checks every required obligation and all transitive assumptions for the same subject. Derive V1–V5 premises from the actual acceptance decision. | Reject missing, duplicated-in-place-of-missing, stale and wrong-subject evidence. Verify that failed publication leaves the active package unchanged. |
| V7. Composition | Derive `verifier_sound` in Lean for the named profile. Check the implementation or independently validate the complete evidence consumed by the release decision. | Replay from a clean checkout, audit axioms and tie the exact executable or independent validator to the theorem. Demonstrate both acceptance and refusal. |

V1–V3 and V4–V5 can proceed in parallel against a fixed typed query interface. V6 joins their results. V7 depends on the whole chain. Any unproved bridge remains visible as a premise or an open item.

## 4. First end-to-end acceptance test

Use a checked I64 function that returns x + 1 below the maximum and reports overflow at the maximum. Include the maximum in the input domain. Store the body in its SPG record. Freeze the requirement independently of the candidate implementation. Exercise both verification and publication through the ordinary server.

| Change | Required outcome under strict policy |
|---|---|
| Correct body with complete checked proof | Accept the exact revision. Record the success and overflow paths. |
| Replace x + 1 by x + 2 | Reproduce a source counterexample at x = 0. |
| Remove the overflow path | Refuse incomplete evidence even if every remaining formula is valid. |
| Weaken the contract to allow any successful value | Require new requirements review. A body proof alone cannot authorize this change. |
| Reuse a proof after changing its query or assumptions | Reject the stale binding and recompute affected obligations. |
| Timeout, unsupported rule or uncheckable certificate | Preserve the distinct diagnostic. Keep the previous package active. |

For each case record the exact inputs, generated obligations, query, evidence, tool versions, expected and observed decisions and package state before and after. Use an independent execution oracle. These cases check integration. The Lean theorem supplies the universal claim within its scope.

## 5. Expand scope without weakening acceptance

- **V8 — Modular verification and reuse.** Prove caller preconditions, provider conformance, public refinement and frame rules. Prove `reuse_sound` from preservation of all consumed premises and completeness of dependency tracking. Compare incremental decisions with clean replay after compatible provider swaps, dependency changes and checker upgrades. Keep reuse disabled for unqualified cases.
- **V9 — Language coverage.** Extend one profile at a time to loops, recursion, memory, resources, foreign effects and concurrency. Give each construct operational semantics, generation rules, a proof case and a negative control. Separate invariants from termination measures, and safety from liveness. Track open VCG-04 and VCG-08 work in the [native VCG programme](research/formal-verification/RT-33/NATIVE-VCG-RESEARCH.md).
- **V10 — Independent migration.** Preserve legacy gates until VCG-10 review. Reproduce build, install, verify and publish in clean CI without mandatory .NET, JVM, Boogie or Why3 dependencies on the new core route. Compare coverage and evidence strength. Keep external solver adapters available under [ADR-082](draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md). Native solver development can proceed independently.
- **V11 — Executable correspondence.** Follow [LEAN-03–05](plan-lean.md). Prove or independently validate that each admitted machine execution maps to an allowed source execution. Bind the exact linked and loaded bytes, relocation, ABI, runtime, external calls, boot relation and machine model. Reject a changed instruction. Compose with V7 only when the source and assumptions match.
- **V12 — System refinement.** Define a relation between concrete and abstract states and observations. Prove initialization and step simulation for all reachable operations. For the [proposed seL4 pilot](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-END-TO-END.md), start with single-core PC99 x86-64, non-MCS, without fast path or virtualization. Pin upstream theorems and prove the new implementation relation. Check confidentiality over related runs separately. Extend to SMP, virtualization and DMA only with matching composition proofs.

V11 and V12 can start on small examples before V7. A source theorem, a translation theorem and a system theorem must cover the same program and observation model before they support a system-level binary claim.

## 6. Review and release evidence

For each claim publish a reproducible manifest with the statement, admitted grammar, language and target versions, exact source, contract, providers, assumptions, generated artifacts, proof objects, tool identities, replay commands and remaining exclusions. List the trusted computing base, including any unchecked reader, kernel, axioms, implementation bridge, loader or hardware premise used by the claim.

Audit Lean dependencies with `#print axioms`. Reject proof gaps and unapproved axioms. Keep solver reports, bounded tests, conditional theorems, independently checked proofs and unresolved cases distinct. Strict acceptance requires all mandatory evidence. Record time and memory for generation, checking and replay separately.

Use the [research registry](research/research-management/registry/README.md) for study protocols and results. Independent review should reproduce the decision and try to falsify it with changed inputs before extending a supported profile.
