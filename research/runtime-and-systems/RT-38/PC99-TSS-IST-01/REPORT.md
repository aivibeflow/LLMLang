# PC99 task-state segment load and timer stack selection

**Registry study** `x64-m1-machine-model` · criterion c3 · `RT38-PC99-TSS-IST-01`\
**Status** Bounded hosted observation, with c3 open\
**Baseline** LLMLang `bca03c57a5e3ea9eee960cc7916637c314990f41` · seL4 17.0.0 `62e345c240a15671484530b4e6e069ce266c28d7`\
**Updated** 2026-12-20

## Question and scope

Does the rebuilt upstream PC99 binary install the long-mode task-state segment (TSS) that the CPU later uses to select the stack for an ordinary timer interrupt from user mode? In this execution, the global descriptor table (GDT) contains a descriptor for the TSS. `LTR` loads that descriptor into the task register (TR) and marks it busy. The interrupt descriptor table (IDT) timer gate separately selects interrupt-stack-table (IST) index 1, which directs the CPU to the TSS's first IST pointer. The [previous timer replay](../RT-38-SEL4-X64-PC99-TIMER-IRQ.md) checked the live gate, delivered frame, handler and IRETQ. This follow-up binds the gate to the loaded TSS bytes and checks where the CPU placed the frame.

The [protocol](protocol.json) preregistered both exact upstream PC99 ELFs, the unchanged inert user module, non-MCS single-core Bochs, and observation at the linked LTR instruction and normal timer path. No instruction bytes or guest memory were modified. The 32-step control interval runs only the inert loop before normal delivery. The debugger observes the first usable timer entry checkpoint after its linked dummy zero push. Source, profile settings, linked bytes, loader inputs, emulator and ROM identities are pinned by the [runner](check.py).

## Completion criteria and evidence

| Test under c3 | Observed on both exact ELFs | Independent check and falsifier |
| --- | --- | --- |
| Bind LTR to the selected 16-byte long-mode GDT descriptor. | At the linked LTR, selector `0x18` identified an available TSS with type 9. After stepping one instruction the descriptor was busy with type 11 and TR showed selector `0x18`, valid, with matching cached low descriptor words. | The byte decoder checked GDT bounds, descriptor base, presence, privilege, type and the one-bit transition. It rejected evidence with the descriptor left available. [Captured descriptors](raw-observation.json) · [Audit](audit.py) |
| Bind the actual timer stack to the TSS and the timer gate. | TSS address `0xffffffff808168c0`, IST1 top `0xffffffff808199b0`, gate vector 157 and linked entry `0xffffffff80805347`. Observed RSP after the dummy push was `0xffffffff80819980` within the linked interrupt stack. | The decoder read the 104-byte TSS, gate fields and six 64-bit frame words. It independently checked the address computation, saved user context and unmodified user CR3 at entry. Wrong IST1 pointer, gate IST and frame position were refused. [Result](evidence.json) |

```mermaid
flowchart LR
    GDT["GDT selector 0x18 · available TSS"] --> LTR["Linked LTR · descriptor becomes busy"]
    LTR --> TR["TR holds selected descriptor"]
    TR --> TSS["TSS IST1 · 0xffffffff808199b0"]
    IRQ["Timer gate 157 · IST index 1"] --> TSS
    TSS --> HW["Aligned top minus five 8-byte hardware words"]
    HW --> STUB["Linked push of zero · one more 8-byte word"]
    STUB --> RSP["Sampled RSP · 0xffffffff80819980"]
```

The diagram follows the measured dependency from selector installation to the stack sample. Architectural stack alignment leaves the observed IST1 top unchanged. The five hardware words save RIP, CS, RFLAGS, RSP and SS. The pinned entry stub adds one word, so the measured difference from IST1 is `(5 + 1) × 8 = 48` bytes. The decoder matched the saved user RIP `0x40000c`, user CS `0x2b` and the other frame values against the inert loop's measured state. The descriptor and stack addresses are categorical state observations with identical values across both profiles, so the diagram and table carry the findings without a performance plot.

## Alternatives and closure feasibility

A source-only check of the `init_tss` assignment or an isolated synthetic LTR test could establish intended field layout. The linked trace additionally tests that the installed descriptor is consumed by the running binary and its ordinary interrupt. The decoder supplies a separate interpretation of the observed bytes. It shares the emulator with the execution trace, and the matching hosted results apply to the sampled boot and interrupt paths.

A candidate X64 system model can now be tested against specific initial and final states. The smallest useful next replay starts at the preregistered LTR, checks the TR/descriptor transition, injects the **model's** ordinary timer event from the captured user boundary, and compares the selected stack address and six words against this archive. The live guest replay needs only its existing Bochs and GRUB artifacts. The [candidate source audit](../RT-38-X64-MODEL-SOURCE-SCOPE.md) identified ACL2 X86ISA system-view sources and a Sail translation with a published application-view example. Command lookup in this workspace found neither `acl2` nor `sail`. Exact model-runner acquisition, binding and system-view qualification remain unresolved.

| Obligation | What this result supplies | Required for closure |
| --- | --- | --- |
| Bind the architectural state for descriptor load and interrupt stack selection | Known pre/post LTR boundary, descriptor bytes, IST pointer and actual frame. | A qualified system-view model, checked import of the exact state, and replay of both transitions and their model-specific assumptions. |
| Account for the admitted instruction and feature set | Two concrete instruction and delivery boundaries in two exact ELFs. | An exact reachable instruction/form and privileged behavior inventory, including entry state, exception behavior, segmentation, state updates and explicit evidence for exclusions. |
| Close the complete admitted machine scope | Reproducible positive observations and four offline refusal controls per image. | Checked correspondence covering all admitted behavior, including alternate entries, contexts, MMU/TLB effects and their dependencies. Wider simulator or hardware discrimination stays a separate c4 obligation. |

This supports [X64-M1 c3](../../../research-management/registry/stage-6.json) under the proposed [ADR-084](../../../../draft/adr/084-sel4-x64-end-to-end-verification.md). The intended role in LLMLang is a reference fixture for qualifying externally supplied machine semantics while keeping the language and verifier architecture independent.

## Reproduction and quality review

Supply the [published build receipt's](../RT-38-SEL4-X64-BUILD-SCOPE.md) source archive, Git tree and two exact prior ELF images, plus the pinned GRUB and Bochs tools from the [existing boot procedure](../RT-38-SEL4-X64-BOCHS-BOOT.md#reproduction). The runner checks Git blob identity for eight upstream files and binds the ELF via prior build receipts. The relevant GNU objdump, GNU nm, media tools, Bochs executable and plugin hashes are stored alongside the trace. The archived monitor output preserves sampled registers, addresses and memory words. Its printed `Next at t` labels are normalized because relative observation addresses and values are the discriminators.

```sh
cd research/runtime-and-systems/RT-38/PC99-TSS-IST-01
PYTHONHASHSEED=37 python3 -B check.py sel4.tar.gz tree.json images grub-tools bochs-tools --raw /tmp/tss-37.json
PYTHONHASHSEED=91 python3 -B check.py sel4.tar.gz tree.json images grub-tools bochs-tools --raw /tmp/tss-91.json
python3 -B audit.py /tmp/tss-37.json --compare /tmp/tss-91.json
```

The two fresh runs were byte-identical after that normalization, with SHA-256 `6d06c65c71e9ace487ae5847618c93ef90d67bfb3bca6662dbbfd60536b1e6eb`. Each run included both profiles. The [archived trace](raw-observation.json) reproduces the [compact verdict](evidence.json).

| Quality gate | Review for this result |
| --- | --- |
| Q1 · Traceability | Pass. Preregistered criteria, input identities and exact source and ELF paths are preserved. |
| Q2 · Inspectable method | Pass. Linked-byte checking and independent monitor decoding supply two artifact-level views. Both live executions share the pinned Bochs model. |
| Q3 · Claim classification | Pass. Output describes source-derived structure and bounded execution. A qualified model or physical PC99 trace remains unavailable for this test. |
| Q4 · Negative coverage | Pass. The ordinary pre-delivery control and four independent offline mismatches were evaluated on both profiles. |
| Q5 · Decision boundary | Pass. No new architectural decision or closure of criterion c3 is claimed. |
