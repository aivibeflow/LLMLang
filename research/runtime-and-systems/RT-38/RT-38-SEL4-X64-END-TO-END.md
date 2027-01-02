# RT-38 — End-to-end seL4 x86-64 verification

**Status:** Proposed research programme; no new proof, implementation or measurement.
**Audit baseline:** LLMLang `055b36502bafbe8f7ebb4721e8c19898fb197cb0`, 2026-12-18.
**Tracking:** [RT-38 #441](https://github.com/aivibeflow/LLMLang/issues/441); roadmap change [#1095](https://github.com/aivibeflow/LLMLang/issues/1095).

## 1. Objective and upstream boundary

Investigate a seL4-compatible LLMLang kernel whose exact linked x86-64 image refines a pinned formal specification, preserves existing upstream guarantees, and extends them to binary correctness, security, SMP and virtualization. A port is not a proof transfer merely because it implements the same API. Compatibility includes observable results, errors, nondeterminism, capability authority, state updates and scheduling behavior.

The upstream [verified configuration list](https://docs.sel4.systems/projects/sel4/verified-configurations.html#intel-x64-x64), [proof statements](https://sel4.systems/Verification/proofs), [platform list](https://github.com/seL4/docs/blob/97021d2f0b9458703d2254a34553a57f1f2ec3a1/Hardware/index.md) and [l4v](https://github.com/seL4/l4v) were consulted on 2026-12-18. Their X64 baseline is PC99, floating-point support, no VT-x, C-level functional correctness excluding the fast path. Binary correctness and the security theorems are not listed for X64. Upstream excludes startup and device address translation from verified configurations; its proof discussion identifies SMP and x64 VT-x as unverified configurations. Hardware support is distinct from verification. Do not infer AMD-V support from the x86-64 name; evaluate it as a separate optional profile. Do not infer an unqualified claim for all releases or all Intel/AMD processors.

| Property / configuration | Upstream X64 baseline | LLMLang target |
|---|---|---|
| C functional correctness | Listed, no fast path | Preserve specification, replace implementation proof |
| Binary correctness | Not listed | Exact linked and loaded code refinement |
| Integrity, access-control availability, confidentiality | Not listed | Separate policy theorems composed to binary |
| FPU | Supported in verified configuration | Exact admitted context and feature set |
| Fast path, startup | Excluded from corresponding proof | Explicit extensions or declared exclusions |
| SMP | Not verified | Concurrent refinement and isolation |
| VT-x, VT-d | Supported platform features, not verified | Separate virtualization and DMA profiles |

Pin the source, l4v revision, tool versions, configuration flags and theorem statements at execution time. Start by attempting the existing RT-38 seL4 17.0.0 pins, then justify any changed baseline and recheck upstream status. Record deviations, proof skips, failures and exclusions; never fabricate a successful replay.

The [upstream X64 baseline](RT-38-SEL4-X64-UPSTREAM-BASELINE.md) checks the exact 17.0.0 source and session inputs and records current replay readiness. The [proof input replay](RT-38-SEL4-X64-PROOF-INPUT-READY.md) reconstructs the upstream regression and session selections and generates the 72 X64 design inputs without an Isabelle session run. The [official-job log recovery](RT-38-SEL4-X64-OFFICIAL-JOB-LOGS.md) resolves the proof-job manifest and cache state and checks the differences from the pinned release. The [fresh runner feasibility study](RT-38-SEL4-X64-FRESH-RUNNER.md) records the exact OCI distribution, range-checked representation bounds and dependencies for the remaining independent run. The [optional hosted smoke](X64-ISABELLE-HOSTED-SMOKE-01/REPORT.md) verifies hosted runner setup and actual strict positive and negative Isabelle proofs. The release refinement stack remains open. The [cold ExecSpec retry](X64-EXECSPEC-COLD-INPUT-01/HOSTED-RETRY-RECEIPT-01/REPORT.md) establishes exact Word_Lib and ExecSpec completion with fresh heaps and the required strict flags. The other release sessions and theorem-object dependence remain open. The [proof-admission census](X64-PROOF-ADMISSION-CENSUS-01/REPORT.md) records exact source markers, unresolved imports and a source-level initialization dependency for subsequent theorem-object checks.
The [higher-half ELF pilot](RT-38-X64-HIGHER-HALF-ELF.md) checks a two-segment load layout for one synthetic X64 artifact and isolates the remaining boot and machine assumptions.
The [X64 model source audit](RT-38-X64-MODEL-SOURCE-SCOPE.md) checks ACL2 and Sail lineage, source entry points and the application-view limit of a documented validation example.
The [pinned PC99 build audit](RT-38-SEL4-X64-BUILD-SCOPE.md) checks the actual default and fast-path-disabled upstream configurations, exact image identities and their ELF program headers. The [PC99 load-material replay](RT-38-SEL4-X64-LOADER-MATERIAL.md) checks all three loaded intervals at the GRUB handoff for each exact ELF, including file-backed bytes and zero tails. The [Multiboot2 handoff replay](RT-38-SEL4-X64-MULTIBOOT2-HANDOFF.md) checks the tagged block and exact boot module in memory for both upstream images. The [two-node PC99 replay](RT-38-X64-PC99-SMP-STARTUP.md) checks the linked boot and lock sequence on CPU 1, with the one-node ELF tested under the same two-vCPU topology. The [proof launcher preflight](RT-38-SEL4-X64-PROOF-RUNNER-PREFLIGHT.md) checks explicit PC99 selection and proof options before attempting the full Isabelle sessions. The [PC99 runtime image replay](PC99-RUNTIME-IMAGE-01/REPORT.md) compares the same physical text and read-only prefix with live virtual bytes in the ordinary Yield handler.
The [CSpec preprocessing audit](RT-38-SEL4-X64-CSPEC-INPUT.md) runs the exact l4v preprocessor target for default and one-domain PC99 and checks the generated C against direct CMake builds. The [PC99 self-priority replay](PC99-SELF-PRIORITY-01/REPORT.md) joins exact upstream source conditions and linked stores to the API reply for self-priority updates.
The [PC99 singleton scheduler queue replay](RT-38-SEL4-X64-SINGLETON-QUEUE-STATE.md) checks all current-domain queue headers and the selected TCB at five linked stops on both upstream images. The observation covers one runnable thread.

The [PC99 long-mode replay](PC99-LONG-MODE-01/REPORT.md) checks the exact bootstrap register transition, translation and first executed instruction on both original upstream images. Its artifact correspondence covers the observed entry sequence.

The [PC99 blocking cross-core stall replay](PC99-SMP-STALL-01/REPORT.md) separately observes both barrier arrivals and a successful remote suspend on the exact capacity profile.
The [PC99 two-round stall replay](PC99-SMP-TWO-ROUNDS-01/REPORT.md) observes two physical barrier rounds with a verified intervening resume and checks a separate single-round control. The [affinity migration replay](PC99-SMP-AFFINITY-MIGRATION-01/REPORT.md) observes live affinity transfer and immediate stack and register continuity under a matched startup observation.

The [PC99 cross-core reschedule replay](PC99-SMP-RESCHEDULE-01/REPORT.md) observes scheduler IPI delivery and a real second-core user-thread handoff on the separate BootInfo-capacity profile, with same-core affinity as control.

The [PC99 initial application ELF replay](PC99-ROOT-ELF-01/REPORT.md) follows the same exact stock images through root-task staging, relocation and the first user-visible bytes on all five mapped pages.

The [PC99 TSS and interrupt stack replay](PC99-TSS-IST-01/REPORT.md) checks linked task-register setup and independently binds an APIC timer frame to the live IST1 stack on both original kernels.
The [PC99 IRQ FS context replay](PC99-IRQ-FS-CONTEXT-01/REPORT.md) observes save and restoration of a user FS base at exact linked timer interrupt instructions in two stock images. The [M1 transition census](PC99-M1-TRANSITION-CENSUS-01/REPORT.md) binds the reached and excluded scope of eleven retained experiments and adds an ordinary initial FPU save and restore. The [descriptor load replay](PC99-DESCRIPTOR-LOADS-01/REPORT.md) adds three reached sites per image and validates the 256 installed gates per image against exact loaded and linked state. The [passive startup quantum replay](PC99-PASSIVE-QUANTUM-01/REPORT.md) checks the exact combined payload through passive AP trampoline acceptance under an explicit timing matrix.

The [PC99 two-thread FIFO replay](PC99-TWO-READY-QUEUE-01/REPORT.md) observes a handoff between two distinct runnable TCBs on a separately built BootInfo-capacity profile. Both original profiles reached ordinary fixture refusal because their BootInfo descriptors supplied no non-device range. The replay retains the distinct configuration identities.

The [kernel configuration theory replay](RT-38-SEL4-X64-KERNEL-CONFIG.md) checks three fresh profiles and shows a stale domain count when the same direct Makefile target is reused without refreshing its configuration inputs.
The [bitfield definition replay](RT-38-SEL4-X64-BITFIELD-DEFS.md) generates three exact prerequisite theories and records where the complete build requires the Isabelle-generated UMM artifact.

## 2. Reuse and gap audit

Existing [RT-38](README.md) KRN-01–14 and specification reuse stages remain active. The [refined lookup](RT-38-SEL4-REFINED-LOOKUP-2026-11-24.md), [source decoder](RT-38-SEL4-LOOKUP-SOURCE-DECODER-2026-11-25.md) and [transfer controls](RT-38-SEL4-LOOKUP-TRANSFER-AND-CONTROLS-2026-11-25.md) check scoped RISCV64 wrapper evidence using delegated operations and a tiny byte grammar; the x86-64 host is not the verified target. The [SMP/DMA model](RT-38-SCOPED-SMP-DMA-REUSE-2026-11-25.md) has conditional completion receipts, not an x86-64 concurrent kernel theorem.

| Existing owner | Reuse; new X64 discriminator |
|---|---|
| RT-37, KRN-01/06; ADR-036/050/076 | Freestanding closure and transitive target allowlist; separate PC99 ring-0 profile from hosted Linux; no hidden libc, unwinding, allocator or runtime |
| RT-03/04/09, KRN-02–05; ADR-021/026/040/052/065/068 | Reuse semantics, ownership, layout and primitive contracts; prove actual privileged instruction and architectural effects |
| RT-07/08/32/33, ADR-018/029/039/069/082/083 | Reuse source semantics, obligation accounting and proof admission; new seL4 refinement, cross-logic correspondence and exact binary obligations |
| RT-13, KRN-11, ADR-081, [Lean plan](../../../plan-lean.md), [trusted Toolchain](../../../plan-trusted-toolchain.md) | Reuse pass composition and translation validation; extend hosted copy slice to privileged linked images, including assembly, interrupt entry and relocations |
| RT-10/16/34/36, KRN-07–10/13; ADR-053/056/057/070/071 | Extend existing capability, scheduling, resource and assumption work to X64 policy and concurrent hardware semantics; hosted schedulers are not kernel models |
| ADR-019/020/061/073/074/075/077/078 | Preserve exact ABI, implementation, contract, dependencies and source provenance; no new persistent identity schema |
| ADR-043/044/047/049/051/055/058 | Reuse exact numeric/vector contracts; distinguish feature admission from preservation of full processor context |

Inventory all numbered ADRs at the baseline, including proposed ADR-072 (hosted async file I/O, not a freestanding prerequisite). No accepted syntax, SPG schema, language edition, or existing verification gate is superseded by this study. ADR-082/083 keep LLMLang-owned semantics/VIR/VCG, external proof tools optional and proof checking independent. Isabelle/HOL is a valuable external reference and replay tool, not a mandatory core dependency. An Isabelle theorem is not automatically a theorem in Lean: prove/check a semantics and logic bridge, or use independently checked evidence with explicit foundations. Do not assert that unchecked exported statements are axioms of the core.

### Open pull requests at audit time

| PR / pinned head | Relevant pending work | Disposition |
|---|---|---|
| [#1090](https://github.com/aivibeflow/LLMLang/pull/1090) — `1e8a41d298b7e4a1d50a118007d559d8570b8b7e` | Draft Stage 0 evidence, research index and dependency/plan reconciliation; changes PLAN and RESEARCH. | Retain its historical replay and review scopes; merge additive roadmap links with its updates. No new X64 theorem is supplied by its listed work. |
| [#1069](https://github.com/aivibeflow/LLMLang/pull/1069) | Draft implementation of unified imports and content identities, including branch ADR-079 (release-only migrations) and ADR-080 (target ABI word integers) and amendments to ADR-076. | Use exact release/profile and ABI identity for new evidence; do not assume intermediate migration support or branch implementation is already in main. Machine-word contracts must resolve before proof; they do not model privileged instructions. No schema changes in this roadmap. |

Reviewed the two open PR heads and relevant changed-file inventories; both touch shared plan/navigation or architecture files, so recheck generated ADR lists, links and changes on integration. Proposed/open-branch material is not treated as merged authority. The 68 numbered main ADRs consist of 67 accepted and one proposed (ADR-072); branch-only decisions are scoped above. No new RT IDs or dependency IDs are needed.

## 3. Proof architecture and alternatives

Prefer ordinary code generation plus sound per-artifact translation validation before investing in a fully verified optimizer. Compare a verified compiler route, a restricted native code generator, and independently checked proof-producing translation; assess coverage of privileged instructions, feasibility, evidence size, TCB and change cost. A passing differential test is not a semantic preservation theorem; a hash binds evidence but proves no behavior.

```mermaid
flowchart TD
  A[Upstream abstract and design specification] --> R[Checked refinement]
  S[Resolved SPG and public contracts] --> R
  S --> V[Native VIR and complete VCG]
  V --> C[Independent source proof checking]
  S --> L[Compiler IR and linked ELF]
  L --> T[Checked translation and loader relation]
  S --> T
  H[X64 ISA and device model] --> T
  R --> E[Composed binary theorem]
  C --> E
  T --> E
  P[Explicit assumptions and security policy] --> E
```

Define a state relation R between abstract kernel state and concrete machine state, including reachable memories, capabilities, architectural registers and pending events. For every admitted initial state and input/environment trace, each concrete execution observation must be matched by an allowed abstract trace (including faults and termination/divergence at the claimed scope); prove initialization of R and preservation under steps, including stuttering/progress obligations where required. Record the chosen simulation direction, observable projection, scheduler and fairness premises. Source contract validity alone is insufficient. Security hyperproperties such as noninterference require a compatible observation relation and proof of preservation across related executions; ordinary single-trace refinement alone need not preserve them.

The exact artifact manifest includes source/SPG and dependency closure, semantic editions and profile, enabled feature/instruction inventory, model/policy revision, compiler/linker/options, ELF/load map and bytes/relocations, expected initialization, proof statements, checker versions and audited axioms, assumptions and dependency identities. Check instruction decoding, all reachable code (including stubs, assembly, compiler helpers, startup when in scope), actual loader mapping and entry state; independently validate every transformation or prove the implemented transformation sound. Reject unsupported behavior, missing or stale required obligations, unknown/timeouts, unverifiable rules and mismatched artifact/profile. Distinguish model theorem, conditional result, bounded observation, independent proof, solver-only verdict and unresolved claim according to existing evidence vocabulary. Keep firmware, processor errata, physical timing, device correctness and microarchitectural observation assumptions explicit; no implicit promise of silicon correctness.

## 4. Staged research and exit criteria

All gates are open. Begin with a fixed PC99 single-core non-MCS configuration, disable VT-x, DMA-dependent devices and fast path until separate evidence; pin CPU features and boot boundary. M0–M3 may use small independently checkable slices in parallel; no promotion until dependencies are met.

| ID | Existing packages | Exit / discriminator |
|---|---|---|
| X64-M0 | KRN-01/11, RT-07/36 | Replay exact upstream X64 abstract/design/C refinement proof chain without admitted/skip proofs; record theorem coverage and dependencies. Document blockers, not completion, on failed replay. |
| X64-M1 | KRN-02–06, RT-37/09/13 | Select and audit machine-checked architectural ISA semantics; cover every reachable instruction form, flags, faults, canonical addresses, ring transition, CR/MSR, descriptor tables, NX, page walks, permissions, PCID/TLB, interrupt and syscall entry/exit, FPU/XSAVE features used. Compare candidate formal models (e.g. ACL2 x86isa, Sail models) for actual privilege coverage; prove or explicitly exclude uncovered instructions. Boot and exact ELF closure checks plus independent simulator/hardware discriminators. |
| X64-M2 | KRN-07–10, RT-07/32/33 | Independently check source-to-upstream abstract refinement for lookup, allocator, mappings, revocation, scheduling and IPC; then all reachable kernel operations, errors and invariants. Remove delegated foreign assumptions or inventory them with exact provider contracts. Prove non-vacuity and complete obligations under admitted semantics; no toy wrapper extrapolation. |
| X64-M3 | KRN-11/12, RT-13/36 | Check per-artifact or verified-compilation chain for exact linked/loaded single-core image; include loader/boot relation (boot may be a declared premise until separately verified), traps, ABI, context, permitted effects and external assembly. Compose M0–M2 to binary theorem; boot tests and hardware traces independently discriminate but do not replace proof. |
| X64-M4 | KRN-08–10/14, RT-16/34/36 | Prove policy-parametric integrity, access-control availability and confidentiality for M3 binary, with initial configuration/authority well-formedness and observer model; prove noninterference or appropriate unwinding, declassification and explicit permitted flows. Separate fairness, liveness, resource starvation and real-time timing; no unconditional availability or side-channel claim. |
| X64-M5 | KRN-05/08/09/13, RT-04/10/13 | Model x86-TSO, atomics/locked instructions, fences, APIC/IPI, interrupt interleavings, per-core state, locks and remote TLB acknowledgement; prove concurrent refinement, race freedom, revocation/quiescence and security for admitted core topology, with deadlock/progress premises. Two-core pilot and hardware ordering controls precede generalization. |
| X64-M6 | KRN-03/04/13, RT-16/36 | Extend to explicit Intel VT-x VMCS/VM entry and exit, EPT/VPID permissions and invalidation, guest faults/interrupt injection and host/guest context isolation. Prove refinement against extended virtualization specification, with adversarial guest and policy model. Separately verify VT-d DMA remapping, device quiescence, IOTLB invalidation and ownership. AMD SVM/IOMMU are separate research profiles if supported, not inherited. |
| X64-M7 | KRN-06/14, RT-34/36 | Extend to startup, optional fast path, further FPU/vector features and scoped timing/cache/speculation observations where required; independently audit full manifest, replay from clean checkout, publish claim matrix and residual TCB. Never label an excluded profile fully verified. |

```mermaid
flowchart LR
  M0[M0 upstream] --> M2[M2 source]
  M1[M1 machine model] --> M3[M3 binary]
  M2 --> M3
  M3 --> M4[M4 security]
  M4 --> M5[M5 SMP]
  M4 --> M6[M6 virtualization and DMA]
  M5 --> M7[M7 combined profile audit]
  M6 --> M7
```

The M7 combined-profile claim requires explicit composition of SMP and virtualization/DMA, not the conjunction of independently verified configurations. Any claim about fast path, startup, side channels, devices or additional processor features is scoped separately. A feasibility report may falsify a hypothesis; it does not satisfy a missing proof gate.

The [PC99 combined manifest replay](PC99-COMBINED-MANIFEST-01/REPORT.md) records exact rebuilt image identities, the observed VMXON and zero-remapping-unit path, and different boot progress when observation density changes. The [paired APIC observer comparison](PC99-APIC-OBSERVER-01/REPORT.md) distinguishes passive accepted SIPI from an active VMXON single-step difference on the exact same ISO.

### Practical execution boundary

Apply the [practical execution plan](../../research-management/registry/PRACTICAL-EXECUTION.md) to X64-M0 through M7. Prior finite projections remain useful methodology and regression evidence within their original boundaries. Do not extend them merely by adding scalar states or operation counts. For M2 the next material deliverable is one genuine upstream seL4 kernel operation with its actual state representation implemented in LLMLang and a source-bound, independently checked refinement to the pinned Isabelle/HOL abstract specification, with provider assumptions and failure cases explicit. If a required language, memory, ABI or compiler facility is absent, implement that prerequisite instead. Follow with actual freestanding integration and M3 linked-artifact correspondence when eligible. M4–M7 and physical timing remain dependent on their designated artifacts, hardware, and proofs. No change to formal criteria or proposed ADR status.

## 5. Required benchmark cohort SEL4-X64 (planned)

Extend the [existing proof-obligation benchmark](../../formal-verification/PROOF-OBLIGATION-BENCHMARK/README.md) and KRN-14 rather than create a competing corpus. Each family has revisions, independent expected observations or mathematical oracle, a correct implementation, alternative valid candidate where meaningful, targeted mutants and witnesses, exact profile/bounds, property and obligation IDs, dependency/assumption manifests and expected evidence class. Require both positive acceptance and negative discrimination under the appropriate model; unsupported/unknown must not pass. Compare upstream reference and LLMLang with identical admitted inputs, where feasible. No cases or measurements are claimed yet.

| Family | Positive case | Required negative control |
|---|---|---|
| X64-B01 | Decoding, flags and bitvector arithmetic with exact machine width | Wrong flag, signedness, noncanonical address, unsupported opcode |
| X64-B02 | Syscall, exception, interrupt and context return with correct ABI | Lost register/flag, wrong privilege or stack, unmodeled trap |
| X64-B03 | Page permissions, mapping and TLB generations | Stale mapping, NX/permission inversion, wrong invalidation target |
| X64-B04 | Allocation, zeroing, capability hierarchy and revocation | Stale capability, alias, premature reuse, omitted rollback |
| X64-B05 | IPC, blocking and scheduler progress under stated fairness | Lost wakeup, unauthorized send, starvation trace |
| X64-B06 | Source/VC/IR/ELF correspondence, linker and boot relation | Dropped VC, altered query, wrong instruction/relocation, hidden helper, stale digest |
| X64-B07 | Integrity/availability/noninterference under a fixed policy | Unauthorized write, resource interference, distinct public observations of private input |
| X64-B08 | TSO litmus tests, locks and remote shootdown | Removed fence, lost acknowledgement, premature publish, deadlock |
| X64-B09 | VM entry/exit, EPT and guest isolation | Wrong VM state or EPT permission, stale VPID/translation |
| X64-B10 | DMA ownership, VT-d/IOTLB and device drain | Reuse before drain, stale DMA mapping, wrong device identity |
| X64-B11 | Checker scope, composition and admission | Invalid proof, changed assumptions, circular trust, unsupported feature, replay for different binary |
| X64-B12 | Combined SMP+VM+DMA profile and conditional observations | Cross-core guest context or DMA visibility missing from composition |

Report counts by family/obligation/evidence class and false accept/reject/unknown separately, proof and replay effort, time, peak memory, certificate/image size, build and incremental invalidation cost, IPC latency and throughput where measured. Record hardware/emulator identity, flags, sample size, units, raw receipts, repeatability and limits; do not pool unlike profiles. Bounded schedules and litmus/model tests are not universal concurrency proofs. Use real hardware for physical claims and document discrepancies; QEMU may overapproximate or hide faults. Independent review checks oracle correctness, mutation sensitivity and exact claim coverage before promotion.

## 6. Open decisions

Choose the upstream release/theorem inventory, CPU-model subset and initial boot premise after reproduction; evaluate available ISA model licenses, completeness and applicability. Determine whether source refinement can reuse l4v definitions directly or needs a conservatively checked bridge. Compare proof-producing versus verified code generation, proof composition for security observations, and realistic scope for VM/DMA and side channels. Maintain a per-profile coverage matrix; publication remains conditional on explicit unresolved premises. The project does not promise that every goal is feasible or that upstream proof gaps will be closed by any date.
