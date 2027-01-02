# ADR-084 — End-to-end seL4 x86-64 verification research

- **Status** — Proposed
- **Date** — 2026-12-18
- **Scope** — RT-38 research target, profile and proof admission; not a language or implementation release
- **Tracking** — [#1095](https://github.com/aivibeflow/LLMLang/issues/1095), [RT-38 #441](https://github.com/aivibeflow/LLMLang/issues/441)
- **Related** — [ADR-037](037-scalar-contract-language.md#unified-compilation-and-verification), [ADR-076](076-target-profile-capability-bitset.md), [ADR-081](081-size-aware-llvm-optimization.md), [ADR-018](018-formal-verification-backends.md#native-verification-ir-and-condition-generation), [ADR-018](018-formal-verification-backends.md#self-hosted-solver-and-certified-checker)

## Context

RT-38 investigates bounded RV64 microkernel examples and reuse of seL4 Isabelle/HOL proofs. The original X64 PC99 verified configuration establishes functional correctness at the C level without fast path or VT-x; binary and security correctness are not listed for X64. See [upstream verified configurations](https://docs.sel4.systems/projects/sel4/verified-configurations.html), [proofs](https://sel4.systems/Verification/proofs) and the [research audit](../../research/runtime-and-systems/RT-38/RT-38-SEL4-X64-END-TO-END.md). The original proofs are tied to specific C semantics, configurations and assumptions; an LLMLang port does not inherit them by source substitution.

## Proposed decision

Keep RT-38 as owner and add an explicit proof-preservation, proof-extension and end-to-end binary research objective. A first target is pinned PC99 x86-64, single core, non-MCS, without virtualization or fast path. Expand only through independently reviewed profile-specific gates. The target requirements are:

| ID | Requirement |
|---|---|
| KX-01 | Pin upstream specification/theorems, source/SPG, contracts, providers, language and target profile, policy, compiler/linker options, machine model and exact linked/loaded artifact. |
| KX-02 | Check refinement from LLMLang to the upstream abstract specification under explicit state/observation relations, covering reachable operations, errors, invariants and claimed progress. Existing proof replay is a reference, not a substitute for the new proof. |
| KX-03 | Own semantics, native VIR and VCG; independently check source and translation evidence including generation completeness and actual implementation correspondence. Isabelle/HOL/l4v may be explicitly selected for research and reference replay; do not add mandatory external frameworks or alter the core migration gates. |
| KX-04 | Prove or independently validate translation to exact linked/loaded bytes, including ABI, decoding, assembly, stubs, reachable code, relocations, loader and initialization relation. A per-artifact validator with a checked soundness theorem is an alternative to a verified compiler. |
| KX-05 | Model the admitted privileged ISA, MMU/TLB, interrupts, faults, context and effects; prove initialization or declare the exact boot premise. Scope every hardware assumption and TCB member. |
| KX-06 | Provide separate integrity, access-control availability and confidentiality theorems under declared policy, observations and premises; show preservation at machine level (including relational security properties). Distinguish fairness/liveness, real-time and side-channel claims. |
| KX-07 | Extend to SMP under x86-TSO with concurrent refinement, locks, atomics, APIC/IPI, per-core state and remote translation invalidation. Extend separately to VT-x/EPT and VT-d/IOMMU including DMA quiescence. Combined profiles require composition proofs; AMD virtualization and additional features require separate profiles. |
| KX-08 | Bind all evidence to exact statements, artifacts, assumptions, checker and dependency identities; reject unsupported, stale, missing or inconclusive required evidence. Do not equate testing, solver verdict, conditional theorem and independently checked proof. |
| KX-09 | Require independent reference models, positive/alternative implementations where applicable, mutations/witnesses, coverage and reproducibility. Measure proof/replay effort and runtime separately; keep bounded evidence and physical observations distinct from universal theorems. |

```mermaid
flowchart LR
  S[LLMLang SPG] --> R[Checked refinement]
  A[seL4 abstract specification] --> R
  S --> B[Exact linked image]
  S --> T[Checked translation]
  B --> T
  H[Machine model and premises] --> T
  R --> P[Binary property theorem]
  T --> P
```

The target theorem states that every admitted concrete execution is matched by an allowed abstract trace through a proved state and observation relation. For total correctness, include required termination/progress obligations. For confidentiality and other hyperproperties, separately prove preservation over pairs or sets of related executions under the declared policy. No theorem implies correctness of unmodeled hardware.

## Alternatives and consequences

Retain a scoped kernel-inspired RV64 pilot for early feasibility; do not conflate it with full seL4 compatibility. Compare verified compiler, restricted emitter and independently checked per-artifact translation; the latter offers an incremental path but must cover the final linked artifact. Reuse l4v directly or prove a conservative bridge to native evidence; optional external replay does not adopt another canonical IR. The goal is ambitious and may expose missing language, backend or model capabilities. No schema changes, implementation support or relaxed admission are adopted here. Existing ADRs and required CI remain in force.

## Completion

Use the open X64-M0–M7 criteria and SEL4-X64-B01–B12 benchmark families in the [RT-38 research roadmap](../../research/runtime-and-systems/RT-38/RT-38-SEL4-X64-END-TO-END.md). Each phase requires independent checks, exact configuration, positive/negative evidence, reviewed proof scope and remaining TCB. No phase is completed by this ADR. Keep proof gaps open if a candidate cannot satisfy its gate.
