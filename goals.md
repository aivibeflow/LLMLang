# LLMLang project goals

LLMLang aims to let people specify what software must do, let agents propose changes, and give reviewers independent evidence about what those changes actually do. A reviewer should be able to follow a requirement to a contract, an implementation, and ultimately the exact executable that will run.

This is a proposed summary of project goals. The [architecture RFC](draft/RFC.md) records accepted decisions. The [development plan](PLAN.md) tracks research and open work. The [verification plan](plan-verification.md) explains how to establish the guarantees below.

## A change from request to release

```mermaid
flowchart TD
    R[Human-approved requirement] --> C[Reviewed contract and design]
    C --> P[Agent proposes a graph change]
    P --> V[Independent verification]
    C --> V
    V -->|Counterexample| P
    V -->|Unresolved| H[Report the gap for review]
    P --> B[Build exact artifact]
    V -->|Checked source claim| T[Check translation and assumptions]
    B --> T
    T -->|Checked binary claim| D[Human release decision]
```

This diagram shows the target workflow for a release that claims binary correctness. A source-only result remains useful when its boundary is explicit.

## What success means

### G1. Make software changes understandable to people and agents

Give agents the relevant requirements, design decisions, affected callers and previous evidence for a task. Let them search for existing functions, propose structured edits and repair failures using reproducible counterexamples. People decide ambiguous requirements and approve changes.

**Measure** successful changes on held-out maintenance tasks, review time, context cost, retries and regressions against a comparable workflow. Include failed attempts. See the [adoption plan](plan-adoption.md).

### G2. Keep one meaning across tools

Resolve source bodies, types, contracts, effects and exact dependencies in a versioned Semantic Program Graph (SPG). Compilation, verification and review should agree on the same revision, including errors and target-specific bindings.

**Demonstrate** that changing a provider or language version identifies every affected claim. A stale concurrent edit cannot silently replace an approved revision. See [ADR-039](draft/adr/039-unified-compilation-and-contract-verification.md).

### G3. Check that contracts express the intended behavior

Trace success, errors, permissions and allowed state changes to independently reviewed requirements. Preserve the distinction between a proposal from an agent and a requirement approved by a person.

**Demonstrate** that review catches a weakened contract even when its implementation satisfies it. For example, rejecting a stale commit must also leave the published package unchanged. See the [contract quality plan](plan-contract-quality.md).

### G4. Prove that verification decisions are sound

For each supported language fragment, prove that strict acceptance implies the program satisfies the stated contract under the recorded assumptions. Keep the model, proof search and candidate implementation subject to independent checks. Publish the trusted components and limits of each result.

**Demonstrate** a machine-checked theorem covering the actual admission path. An omitted overflow case, a certificate for another query or a timeout must never yield strict acceptance. See the [verification plan](plan-verification.md).

### G5. Make verification modular and incremental

Verify callers against public contracts, check providers separately and reuse proofs only while their premises remain valid. Explain the reason for each invalidation.

**Demonstrate** that a compatible replacement preserves eligible caller proofs while a changed dependency invalidates affected evidence. Compare with a clean verification run and report both saved work and missed invalidations.

### G6. Build practical native software

Support native applications and systems code with explicit arithmetic, memory, resources, concurrency, I/O and foreign interfaces. Make platform assumptions inspectable.

**Measure** behavior, execution time, memory use and build cost on reproducible workloads. Exercise failures and ABI boundaries on each claimed target. Start with the [native examples](draft/examples/README.md), [I/O](plan-stdlib-io.md) and [threads](plan-threads.md).

### G7. Make the toolchain self-hosting and independently checkable

Develop the compiler, server, verification tools and SAT/SMT solver in LLMLang. Keep an independent way to check the artifacts and certificates they produce. A candidate must never be its own sole authority for release.

**Demonstrate** reproducible bootstrap, independent replay, rejection of deliberately faulty builds and recovery to a trusted version. Track [bootstrap](plan-bootstrap.md), [solver](plan-smt.md) and [toolchain qualification](plan-trusted-toolchain.md) separately.

### G8. Carry guarantees to the executable

Connect source behavior to exact linked and loaded machine code. Record the target, ABI, runtime, loader, external calls and hardware assumptions that limit the result.

**Demonstrate** a checked translation for a named artifact and reject a behavior-changing instruction mutation. Extend from the [source-to-binary pilot](plan-lean.md) one supported profile at a time.

### G9. Establish system-wide guarantees

Show how local contracts compose into a global specification. Prove integrity, confidentiality, availability under the specified access policy, and progress separately where claimed.

**Research target** — use the [seL4 x86-64 programme](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-END-TO-END.md) to test the approach. Start with a single-core profile. Require new refinement proofs for an LLMLang implementation and separate evidence for SMP, virtualization and DMA. [ADR-084](draft/adr/084-sel4-x64-end-to-end-verification.md) remains proposed.

## First joint milestone

Take one checked I64 increment through the ordinary server. Accept a correct implementation with checked evidence, reproduce a counterexample for a wrong result, refuse an incomplete proof and invalidate a stale one. Show the reviewer exactly which requirement, source and assumptions were checked. This milestone exercises G1–G5. G6–G9 require further evidence.
