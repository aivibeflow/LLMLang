# Practical research execution plan

This is the current execution filter for the [research registry](README.md), not
an additional study, a new language rule, or a replacement for any completion
criterion. The project owner directed the research programme to spend resources
only on work that produces a tangible future benefit and to stop extending toy
models for their own sake. This applies to all research, including previously
published but not yet executed protocols. It does not authorize execution now.

## Research admission and stopping rule

Before spending resources on an experiment, specify:

1. The **actual deliverable and consumer**: which compiler, verifier, SPG/MCP
   workflow, runtime, kernel component, release decision or other required
   artifact will use the result. Name the existing plan, code path and open
   criterion. A result with no production-facing consequence is not a priority.
2. The **incremental value**: the unresolved decision, real implementation gap,
   independently checkable theorem or concrete defect the work will address;
   what prior evidence already establishes; and which observed outcome changes
   the next implementation or design decision.
3. The **correspondence and acceptance**: exact source, target and artifact or
   independently specified reference; runnable acceptance and negative controls;
   integration point for the result. Formal models are valuable when their
   abstraction is justified against the actual component or they provide a
   reusable proof/checker required for a named gate. A small regression fixture
   exposing a concrete fault is useful. A further hand-built toy model merely
   reproducing the same conclusion is not.
4. The **prerequisites and budget**: required production capabilities, hardware,
   independent evaluator or proof resources; bounded cost and a stop signal.
   If a required prerequisite is missing, record the blocker once and either
   implement the missing capability or defer. Do not substitute weak proxies,
   repeat known failed runs, or launch another experiment just to use available
   quota. Re-run only when inputs or mechanisms materially change, with a
   discriminating test and a reason the result would be different.

```mermaid
flowchart TD
  A[Open criterion and downstream consumer] --> B{Material decision or reusable deliverable?}
  B -->|No| D[Defer without changing status]
  B -->|Yes| C{Required real artifact or evidence available?}
  C -->|No| E[Implement prerequisite or record blocker]
  C -->|Yes| F[Bounded discriminating test with independent check]
  F --> G[Integrate result into actual route or decision]
  G --> H{New unresolved practical question?}
  H -->|No| D
  H -->|Yes| A
```

An inconclusive experiment is not a failed research policy if it identifies a
real blocker. It is not a reason to keep repeating low-value variants. Preserve
all prior evidence, exact original criteria and independent checking rules.
Never mark a deferred criterion as met. Do not reopen historical completed work
without a concrete affected claim, changed implementation, regression or new
acceptance requirement. A quota is a ceiling, not a target.

## Registry-wide review

Reviewed the live plan and all eleven registry files at the pinned PR #1102
head `c1823f9694d028e150f46e1dc2b9cdf48072afe0`: 150 records with 362 criteria,
107 completed, 40 partial, three open; 297 met and 65 unmet criteria. Seven
completed records are historical MVP deliveries rather than active research.
The 107 completed records are retained as evidence, not work queues. All 43
unfinished records are covered below without amending their original test
wording or status. This is a task-selection review, not an audit of every
historical observation or a claim that all research was completed correctly.

The subsequent three [deferred Sail studies](../../../PLAN.md#653-sail-based-machine-code-verification-deferred) remain open and prerequisite-gated, outside the pinned 150-record count above. Start only after a reproducible compiler self-build and a working seL4 port implemented in LLMLang have both been demonstrated; SAIL-02 follows the compiler theorem and SAIL-03 follows the actual pilot coverage. No experiment is authorized by this registration.

| Execution priority | Studies | Meaning |
| --- | ---: | --- |
| Build | 19 | Next meaningful task is a real implementation, integrated test or a reusable independently checked proof. Prioritize the missing mechanism. |
| After prerequisite | 22 | Keep open; wait for required technology, qualified hardware/evaluator or upstream proof before spending on the remaining comparison. |
| Targeted | 2 | Perform only on demand when an affected technical decision, dependency or release claim needs evidence. |

The table's open criterion IDs identify the exact remaining obligations in the
linked registry file. For all deferred studies, the [explicit implementation and external prerequisites in the main plan](../../../PLAN.md#implementation-and-external-prerequisites-for-deferred-research) identify the responsible layer and resumption gate. The deliverable is the next useful step, not a weaker
replacement for all original acceptance tests. The stop rule is explicit.

| Study / remaining criteria | Priority | Concrete next useful result | Avoid or defer |
| --- | --- | --- | --- |
| [`corpus-claim-evidence`](stage-0.json) (c3, c4) | Targeted | Prioritize claims used by accepted ADRs, release gates, compiler/checker soundness or current implementation decisions; maintain a reproducible claim-to-dependency index and resolve actual contradictions. | Do not replay the entire historical corpus merely to increment coverage; leave unreviewed claims open and identify critical consumers. |
| [`contract-corpus-routing`](stage-1.json) (c3) | Build | Use every pending obligation family on the ordinary SPG authoring, generation, verification and commit route; add missing sound compiler/verifier support and retain minimal cases as regression tests. | Finish the actual route inventory and independent contract/obligation oracle, not more stand-alone toy solvers or alternate hand-coded model bodies. |
| [`backend-claim-correspondence`](stage-1.json) (c3, c4) | Build | Bind the executed source, generated obligation, query, assumptions, result and publication for each production route; test stale evidence and fresh-equivalent invalidation in the real cache. | No extra isolated query demonstrations unless they detect a real mismatch in the production chain. |
| [`source-paths-and-cleanup`](stage-1.json) (c3) | Build | Exercise real parser, ownership checking, destructor calls, unwind, transfer, async cancellation and budget exhaustion on a reusable stdlib/resource workload; implement missing source-bound obligations. | The POB-006 lexical model is diagnostic only; generalize to real provider calls and effect/state relations, not more bounded owner-count examples. |
| [`certificate-source-correspondence`](stage-2.json) (c4) | Build | Implement and prove the exact supported decoder/checker rules and discharge or inventory Logos trust; wire adversarial malformed evidence to the actual admission path and proof CI. | Do not prove hand-copied rules while the actual parser/checker is unmatched. |
| [`spg-lean-translation`](stage-2.json) (c3) | Build | Use exact SPG-generated statements, existing issuer-admission and proof replay to exercise stale, rotated and revoked callee evidence on a real multi-package caller. | A synthetic issuer ledger or detached Lean proposition cannot discharge source correspondence. |
| [`optimization-preservation`](stage-2.json) (c2) | Build | Select a real optimization used by the compiler and one production program with observable results, errors and ordered effects. Provide checked translation or independently checked artifact evidence. | Defer broader parity until the source-to-artifact path exists; do not compare isolated equivalence expressions. |
| [`vcg-04-modular-generation`](stage-2.json) (c3, c4) | Build | Extend the native generator and its checked correspondence to actual source calls, provider/frame/effect clauses, loop invariants and recursion termination. Reuse rank-admission groundwork in real MCP publication. | The prepared finite slice rank gate is not general recursion; test actual missing obligations and changed providers, not detached SMT formulas. |
| [`vcg-08-paired-benchmark`](stage-2.json) (c3, c4) | After prerequisite | Run the complete shared benchmark only once native/legacy comparable generation, solving, checking, long-lived server and cache paths exist; use actual packages, common oracle and per-stage costs. | Stop microbenchmarks of isolated encoders or disconnected processes; no claim of native parity from a partial family. |
| [`vcg-10-migration`](stage-2.json) (c5) | After prerequisite | Build and install the actual required toolchain in a clean environment without .NET/JVM/Boogie/Why3 after native coverage and independent evidence parity; exercise verification and publication. | Do not remove legacy CI to manufacture independence. |
| [`smt-07-12-proof-checker`](stage-2.json) (c3, c4) | Build | Prove the actual resource-bounded checker and decoder against independently specified semantics; integrate exact source/query/polarity/assumptions/proof-model identity and mandatory fail-closed policy in the live verifier. | Optional first-event evidence is a useful starting point only. No more empty-assumption special cases unless they extend a reusable implementation or theorem. |
| [`smt-20-31-theory-combination`](stage-2.json) (c3, c4) | Build | Implement admitted theory modules and actual typed combination of production VIR constraints; independently check consistency and proof/model rejection at the real obligation gate. | No free-standing bounded SAT table solely to add scope; unsupported theories must remain explicit. |
| [`smt-32-37-integration`](stage-2.json) (c3) | Build | Exercise real typed and SMT-LIB adapters, capability/evidence negotiation, cancellation, resource limits, incremental and parallel sessions on native verifier obligations. | No mock solver round trips when production APIs are unavailable; build the endpoint first. |
| [`smt-38-40-bootstrap`](stage-2.json) (c2, c3, c4) | After prerequisite | After solver/checker implementation and proof correspondence, qualify exact executable artifacts, clean self-hosted builds, independent seed, profile coverage and rollback. | Do not equate separately built toy checkers or matching outputs with trusted self-hosting. |
| [`snapshot-mapping-recovery`](stage-4.json) (c2) | After prerequisite | Respect ADR-014 deferral; when the authorized integration exists, use an actual Git/SPG snapshot with callers and fault injection at every real state transition. | No more disconnected mapping-ledger simulations or artificial Git histories without the real commit path. |
| [`type-provider-composition`](stage-5.json) (c2) | Build | Implement a reusable owned record with receiver, invariant, effect inference and typestate; exercise real alternate provider representations through MCP, verification and builds. | No scalar encoding of an owned record or hand-assumed invariant as substitute. |
| [`runtime-budget-settlement`](stage-5.json) (c3) | Build | Finish practical hosted executor attribution on the actual scheduling and delegated-provider boundaries; use logical vs transport, resident and virtual measures with explicit authority and overshoot bounds. Test the prepared live socket path. | No artificial ledger arithmetic outside an executor; do not generalize logical accounting to physical or CPU hard limits. |
| [`backend-effect-portability`](stage-6.json) (c2) | After prerequisite | Use the same reusable stdlib/effectful SPG workloads on two admitted real compiler backends and actual target execution including errors and cleanup. Implement missing backend capabilities first. | Disassembly or an interpreter alone cannot claim executed equivalence across targets. |
| [`provider-selection-races`](stage-6.json) (c2) | Build | Finish RT-35 guarded real publication, exercise actual competing client edits and independently derive selection and contract binding at the active revision. Keep exact immutable pins and existing admission. | No selection-only toy graph or unverified rebinding; prepared guard and protocol already provide the next test. |
| [`x64-m0-upstream-refinement`](stage-6.json) (c3) | After prerequisite | Run the pinned upstream Isabelle/HOL abstract-to-C proof chain on a qualified sufficiently resourced environment. Preserve theorem coverage, inputs and exact outputs. | Do not rerun known under-resourced sessions or replace missing C proof with a smaller theorem or an archive replay. |
| [`x64-m1-machine-model`](stage-6.json) (c3, c4) | Build | Tie a reusable system model to the linked real PC99 image and its concrete reachable privileged instruction/ABI/fault/boot behavior. Prioritize actual MMU/TLB and context operations, qualify independent negative and hardware/emu observations at stated scope. | Do not add more isolated transition models or claim timing/physical behavior from emulation. |
| [`x64-m2-source-refinement`](stage-6.json) (c2, c3) | Build | Choose one genuine in-kernel seL4 operation (e.g. ready-thread selection with actual TCB/queue state), port the relevant source to LLMLang and bind its exact resolved source to the pinned Isabelle/HOL abstract theorem and real provider contracts. Prove the relation for all admitted states, then integrate actual kernel bytes and extend components. | Stop enlarging finite scalar projections of kernel behavior. The PC99-SOURCE-CHAIN toy is historical methodology only; its conditional proof is not upstream refinement. If the language/runtime cannot express the real operation, record and implement the missing capability first. |
| [`x64-m3-binary-refinement`](stage-6.json) (c3) | After prerequisite | Compose M0–M2 with an independently checked translation/link/load witness for the exact booted LLMLang kernel artifact, including traps, ABI, external assembly and loader assumptions. | More upstream ELF snapshots are not LLMLang source-to-binary proof. |
| [`x64-m4-security-properties`](stage-6.json) (c1, c2) | After prerequisite | Define policy, observer and initial authority for the admitted M3 artifact; independently prove scoped integrity/confidentiality/access-control availability against it. | No generic abstract security theorem without artifact correspondence. Do not equate fairness with policy guarantees. |
| [`x64-m5-smp-refinement`](stage-6.json) (c2, c3) | After prerequisite | Qualify actual admitted SMP runtime and x86-TSO operations using a real linked multiprocessor artifact, physical ordering observations and checked concurrent refinement. | Do not expand synthetic two-core traces without the real topology and state relation. |
| [`x64-m6-virtualization-and-dma`](stage-6.json) (c2, c3) | After prerequisite | Qualify the actual supported virtualization and DMA profiles only after machine/source prerequisites, on appropriate hardware and independently specified authority/isolation guarantees. | Do not infer device isolation from emulated control bits or combine Intel/AMD profiles. |
| [`x64-m7-combined-profile`](stage-6.json) (c2, c3) | After prerequisite | Only when individual profiles are independently qualified, verify exact combined build, manifest, linked/loaded artifact and complete reproducibility/TCB coverage. | No combinatorial paper profiles or additional flag matrices without implemented feature combinations. |
| [`os-kernel-boundary`](stage-6.json) (c1, c2) | Build | Implement reusable freestanding LLMLang modules and actual C/LLMLang endpoint ABI pairings on pinned PC99, real lookup and endpoint operation using independently specified ABI and upstream contracts. | Do not substitute hosted scalar exports or generated mock BootInfo for a booted freestanding artifact. |
| [`os-resource-domains`](stage-6.json) (c1, c2) | Build | Use actual upstream allocation APIs and accounting of live untyped/frame/CNode/lease resources; finish checkpointed QEMU trial only for a real allocator policy decision. For isolation use independently replaceable service domains and actual capability authorities. | No Linux memfd proxy for seL4 resources or retry of terminal-only Bochs logging; no physical performance or inter-manager guarantee from one C task. |
| [`os-async-ipc`](stage-6.json) (c2) | After prerequisite | Benchmark all three implemented IPC transports on named physical hardware with matched requests, sizes and copy strategies; use actual ownership and completion traces. | Eventfd and emulator timing are not substitutes for physical seL4 transport evidence. |
| [`os-scheduling`](stage-6.json) (c1, c2) | After prerequisite | Implement the user-level policy, qualify MCS configuration, run real contention and priority-inversion workloads on pinned physical cores; measure shared vs sharded queues and actual scheduling events. | No synthetic dispatch-count or finite queue model as a physical scheduling comparison. |
| [`os-linux-abi`](stage-6.json) (c1) | Build | Establish one safe native user-space syscall boundary with an actual admitted LLMLang service and pinned upstream kernel. Verify ABI and independently exercise legitimate success and failure cases. | Unicorn branch observations or interpreted requests do not establish native entry or ABI closure. |
| [`os-driver-isolation`](stage-6.json) (c1, c2) | After prerequisite | Reuse a real device service and isolated guest-backed driver on a qualified device/profile. Verify ownership, reset, interruption and completion conditions with lawful controlled device access and independently checked resource accounting. | No simulated device trace as a physical device/drain guarantee. |
| [`os-integrated-read`](stage-6.json) (c2) | After prerequisite | Run unchanged native and Linux client workloads against the actual admitted LLMLang kernel and upstream control, verify identity through real service replacement. | The Linux broker/interpreted ELF reference is already known; do not repeat until actual kernel exists. |
| [`agent-workflow-pilot`](stage-7.json) (c2, c3) | After prerequisite | Run matched actual agent edits of maintained LLMLang code with isolated evaluator and authoritative tool/model/budget records; measure accepted edits, uncertainty and held-out value. | No synthetic responses or repeated public organizer exercises when isolation cannot be demonstrated. |
| [`contract-author-and-auditor-trials`](stage-7.json) (c2) | After prerequisite | Use unchanged real projects and independent rule inventory, genuinely isolated author/auditor with evaluator evidence; assess missed defects and false alarms. | Do not label simulated or self-reviewed outputs as independent evaluation. |
| [`sealed-assignment-calibration`](stage-7.json) (c2, c3) | After prerequisite | Preflight actual starter tasks and independent reference/fault detection using real toolchain workflows; proceed with full disjoint sealed corpus only after isolation, reviewer and reliable scoring are established. | Do not mass-produce variants or repeat public toy tasks before a credible live evaluation is possible. |
| [`contract-feedback-trials`](stage-7.json) (c2, c3) | After prerequisite | Compare the six defined conditions with real matched agent changes and separate reviewed requirements; freeze pre-feedback implementation, capture escapes, costs and regressions. | No proxy feedback or self-grading; preserve original denominators and missing data. |
| [`toolchain-workspace-recovery`](stage-7.json) (c3) | After prerequisite | Provide two distinct authorized clients/actors and a coordinated actual Git/SPG path. Interrupt and recover real publication under competing edits, independently reconcile permissions and state. | No duplicate single-owner sessions or mocked recovery state to claim multi-actor isolation. |
| [`verified-caller-migration`](stage-7.json) (c3, c4) | Build | Implement the complete Change Impact Plan on actual SPG/Git content, independent propagation oracle and real publication gate protecting exact verified changes. Use callable contract/prototype and dependency locks consistently. | Do not silently rebind immutable direct calls, use synthetic mapping examples, or fake an omitted action result. |
| [`syntax-profile-trials`](stage-7.json) (c2) | After prerequisite | Only run a controlled three-profile comparison on actual maintained tasks after an independent evaluator exists and one changed factor is isolatable. | No parser-only or generated response proxy for accepted edits. |
| [`vllm-sglang-prefix-reuse`](model-assisted-authoring.json) (c3) | After prerequisite | Use authorized matching model, tokenizer, hardware, runtime settings, identical actual Toolchain prompts and telemetry; compare cold/warm serving costs and supported configurations. | Do not rerun synthetic prefix traces or purchase hardware/serving resources to fill a checkbox. |
| [`synthesis-vector-compatibility`](synthesis.json) (c2) | Targeted | Reconcile accepted feature/ADR interactions using actually integrated target profiles and their source/evidence dependencies; record blockers that affect implementation choices. | No arbitrary Cartesian feature combinations lacking executable relevance. Review only when a material design question or new implementation calls for it. |

## Related implementation plans

All thirteen root implementation plans were reviewed at the same pin. The
implementation plans remain the source of their acceptance gates; the list
below states the useful terminal artifact and the corresponding stop boundary.
The global research admission rule applies to preparatory work in each plan.

| Plan | Useful deliverable / stop boundary |
| --- | --- |
| [Bootstrap](../../../plan-bootstrap.md) | Complete C11 and Rust seed handoff, bootstrap-built full compiler, self-rebuild and native server. Prioritize actual reachable compiler closure and link inputs; prepared fragments or isolated scalar examples never close self-hosting. |
| [Verification](../../../plan-verification.md) | Independent soundness theorem connected to actual strict MCP publication, exact SPG, contracts and admitted evidence; expand only via reusable source semantics, lowering and checked obligations. |
| [SAT/SMT](../../../plan-smt.md) | Native search plus independent checker consumed by production VIR/VCG; qualify exact binaries, theory combination and refusal. Stop detached solver microbenchmarks lacking a concrete supported obligation or admission route. |
| [Lean](../../../plan-lean.md) | Exact production source routine and linked machine artifact with checked source-to-binary correspondence. The narrow range-copy slice is valuable if it uses the real source and validation chain; not if it merely duplicates a hand-written model. |
| [Dafny parity](../../../plan-dafny.md) | Representative source programs through ordinary authoring, proof, publication and builds; add actual missing language/verification capabilities. Compare equal claims and trust, not counts of toy examples. |
| [TLA+](../../../plan-tla.md) | Model and independently check the actual scheduler/task cancellation protocol, with a proved or audited refinement relation to concrete runtime operations. A stand-alone finite state machine is development only. |
| [Classes](../../../plan-classes.md) | Real structures, receivers, invariants, lifecycle and managed regions via published MCP/compiler/verification. No handwritten numeric proxy for object state. |
| [Threads](../../../plan-threads.md) | Native ownership model, storage, scheduling, task and coroutine execution with actual runtime traces, proof obligations and cancellation. Preserve native synchronization and interop acceptance. |
| [libc](../../../plan-libc.md) | C ABI compatible LLMLang shared library and clients, actual syscall behavior and shared errno across supported task placement. Compare live artifacts, not just ABI field arithmetic. |
| [Synchronous file I/O](../../../plan-stdlib-io.md) | Seven real LLMLang operations and resource lifecycle through stdlib package import, native execution and provider-bound proof. Do not substitute host-only executor or synthetic resource state for the package route. |
| [Contract quality](../../../plan-contract-quality.md) | Independent requirements inventory, authored contract adequacy and actual admission of intended changes. Use real tasks and isolated reviewer/scorer; synthetic cases only for harness development. |
| [Trusted toolchain](../../../plan-trusted-toolchain.md) | Independent acceptance and recovery of exact native compiler, verifier and server artifacts, dependency chain and real release checks. No proof solely from the candidate's own verdict or matching self-builds. |
| [Adoption](../../../plan-adoption.md) | Independently evaluated real maintenance work, measured cost and defect detection, then released compiler/server artifacts only after gates. Defer broad live trials until tools, isolation and reviewed checks are available. |

## RT-38 immediate change in emphasis

The [PC99 source-chain experiment](../../runtime-and-systems/RT-38/PC99-SOURCE-CHAIN-01/REPORT.md)
demonstrates a limited proof workflow: six scalar bodies, a 16-state manual
projection, 11 operations and an inductive proof for finite traces. Its relation
to an actual reachable Isabelle/HOL heap and real effects is an unresolved
premise. The next useful M2 result is **one real seL4 operation implemented in
LLMLang and independently shown to refine its original pinned upstream abstract
specification over the stated domain**, with a source-bound proof, actual state
representation, explicit external premises and independent failure controls.
Use the ordinary SPG, compiler and verifier; then link into a freestanding
artifact for subsequent M3 work. A genuine missing language feature becomes
implementation work, not another model of the same operation. Expand only after
this correspondence is established. Preserve M0–M7 dependencies and the original
criterion scopes. No registered measurement was started by this review.
