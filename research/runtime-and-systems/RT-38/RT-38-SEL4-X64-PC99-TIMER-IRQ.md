# RT-38 local APIC timer entry and IRETQ on both pinned PC99 images

- **Research item:** RT-38 / X64-M1
- **Registry study ID:** `x64-m1-machine-model`
- **Experiment ID:** `RT-38-X64-PC99-TIMER-IRQ-01`
- **Status:** Completed for the observed interrupt path. X64-M1 remains open.
- **Outcome:** Supported within scope.
- **Decision status:** No decision requested.
- **Baseline:** LLMLang `913e03e8319d1ef79e4f023215262eeb292a365b`, seL4 17.0.0 `62e345c240a15671484530b4e6e069ce266c28d7`.
- **Evidence type:** Mixed pinned source, linked bytes and executable observation.
- **Updated:** 2026-12-19
- **Normative boundary:** Exploratory evidence for the proposed [ADR-084](../../../draft/adr/084-sel4-x64-end-to-end-verification.md).

## Problem and hypotheses

The [initial Bochs boot](RT-38-SEL4-X64-BOCHS-BOOT.md) reaches a ring-three loop on both pinned upstream seL4 images. The [Yield replay](RT-38-SEL4-X64-BOCHS-YIELD.md) exercises the synchronous syscall ABI. The next question concerns ordinary asynchronous delivery while the same inert loop is running. The hypothesis is that the stock local Advanced Programmable Interrupt Controller (APIC) timer vectors through the linked interrupt gate, invokes the timer handler and reaches the interrupted user instruction with its saved context restored by `IRETQ`.

## Completion criteria and evidence

| Criterion ID and observable test | Expected outcome or falsifier | Observed result and scope | Evidence link and independent check | Remaining work and next test |
| --- | --- | --- | --- | --- |
| C1 · Bind timer vector, live interrupt gate and instructions to both exact ELFs. | The pinned timer vector resolves to the linked stub through a present ring-zero interrupt gate. Wrong IDT bits, code bytes or artifact identity falsify the test. | Both live gates select vector 157, selector `0x0008`, interrupt-stack index 1 and the same linked stub. Both linked return instructions are `48 cf`. | [Receipt](SEL4-X64-PC99-TIMER-IRQ-01/evidence.json). Git blobs predict the vector. A separate byte decoder reconstructs the gate from four debugger words and compares its address with GNU objdump and file-backed ELF bytes. | Compare the same gate and instruction inputs with a selected architectural model. |
| C2 · Observe the stock IRQ frame, C call, timer dispatch and return. | The saved user frame agrees with the reconstructed return frame and registers after one IRETQ step. Missing dispatch, a different ABI argument or a changed user context falsifies the test. | Both exact images execute the linked dispatcher and timer handler, use kernel PCID 0, switch back to user PCID 1 and restore the recorded ring-three frame. | [Raw checkpoints](SEL4-X64-PC99-TIMER-IRQ-01/raw-observation.json). The checker reads the two memory frames independently, verifies linked call and return addresses and compares them with the live register readback. | Cross-check on a distinct backend or physical PC99 run. Qualify nested IRQs, wider contexts and scheduler state separately. |
| C3 · Exercise a pre-delivery control and reject altered observations. | The first 32-step window remains in the user loop without hitting the timer breakpoints. A modified gate, vector or return frame must fail the matcher. | Both short windows remain at the inert probe in ring three. All five record mutations per profile are refused. | [Protocol](SEL4-X64-PC99-TIMER-IRQ-01/protocol.json) and [control results](SEL4-X64-PC99-TIMER-IRQ-01/evidence.json). Mutations run offline on parsed records. | Add a second controlled delivery profile if a matching emulator or physical target supplies an independent trace. |

## Prior art and alternatives

The [boot-time XSAVE experiment](RT-38-SEL4-X64-XSAVE-BOOT.md) observes the processor configuration write for extended state. The [page-walk experiment](RT-38-SEL4-X64-PC99-PAGE-WALK.md) independently decodes one user translation. Neither samples an interrupt frame. This study reuses the exact inert media instead of a user-side instruction that requests kernel entry. An interrupt-source event injected by a debugger would answer a different question about the receiver path under a test stimulus. Continued stock execution exercises the configured path with its ordinary emulator interrupts. The single inert user thread allows an exact state comparison and leaves other runnable-thread scheduling open.

## Formal model and assumptions

The interrupt descriptor table (IDT) maps an eight-bit vector to a gate. The gate selects the kernel code segment, a linked entry point and an interrupt stack table index (IST). For this delivery, the hardware frame contains the next user instruction pointer (RIP), code selector (CS), flags (RFLAGS), stack pointer (RSP) and stack selector (SS). The entry stub pushes a zero in the error-code position. The return path constructs a five-word frame and switches to the user page-table context before IRETQ. On x86-64 with PCID enabled, CR3 identifies the translation root and carries a 12-bit context tag.

```mermaid
flowchart LR
  U["Inert user loop · CPL 3 · PCID 1"] --> I["Live vector 157 interrupt gate · IST 1"]
  I --> F["Kernel entry frame · five saved words plus stub zero"]
  F --> D["C dispatcher receives vector 157 · PCID 0"]
  D --> T["Logical IRQ 125 · linked timerTick call"]
  T --> R["Return frame · PCID 1 · CPL 0 until IRETQ"]
  R --> E["Resume saved user RIP · CPL 3 · original user registers"]
```

The flowchart describes the sampled privilege and translation-context boundaries. The code segment selector and cached descriptor supply privilege observations. The runner trusts the pinned Bochs and debugger to report machine state. Independent parsing constrains the gate and frame interpretation and does not qualify emulator architecture or hardware.

## Experiments and method

- **Fixture:** The two exact PC99 ELFs and generated configuration identities from the [build receipt](SEL4-X64-BUILD-SCOPE-01/evidence.json), the [existing inert user probe](SEL4-X64-BOOT-QUALIFICATION-01/probe.S), the pinned seL4 archive and Git tree, and the prior Bochs firmware and media inputs.
- **Tool versions:** CPython 3.12.14, Bochs 3.0 with pinned plugins and firmware, GNU binutils 2.44 and util-linux `script` 2.41.5 on Linux x86-64. The receipt contains artifact hashes.
- **Expected output:** Exit 0 with two complete interrupt traces, two pre-delivery controls and ten altered-record refusals.

The [preregistered protocol](SEL4-X64-PC99-TIMER-IRQ-01/protocol.json) fixes the result and falsifiers. The runner derives vector 157 and logical IRQ 125 from the pinned PC99 machine declaration. It reads source evidence for the APIC timer vector, assembly stub, C interrupt handler and IRQTimer branch. It checks that the stub loads the vector and reaches `handle_interrupt`, that the C call is linked, and that the selected timer callback has a matching linked caller. The media adapter uses the [sparse ISO method](RT-38-SEL4-X64-XSAVE-BOOT.md#experiments-and-method), compares the logical ISO bytes with the generator output, and independently extracts the probe and kernel to match their archived identities.

Bochs runs the unchanged guest through the previously recorded user marker. The debugger reads the live IDT descriptor and takes 32 steps with the timer-path breakpoints installed. It then continues to the timer path. The first usable stub checkpoint follows its two-byte `push $0`. The linear breakpoint at the earlier boundary was skipped during the initial asynchronous-IRQ pilot. The receipt therefore binds the gate to the first instruction statically and reads the live hardware frame after the dummy error word is in place. Reads before the linked IRETQ and after one step expose the return frame and the resumed machine state.

Use the archive, tree, GRUB and Bochs inputs from the [prior exact replay](RT-38-SEL4-X64-BOCHS-BOOT.md#reproduction). Supply `upstream-default.elf` and `fastpath-disabled.elf` under `KERNEL_ELF_DIR` as produced by the [PC99 build study](RT-38-SEL4-X64-BUILD-SCOPE.md#reproduction).

```sh
study=research/runtime-and-systems/RT-38/SEL4-X64-PC99-TIMER-IRQ-01
scratch=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$SEL4_ARCHIVE" "$SEL4_TREE" \
    "$KERNEL_ELF_DIR" "$GRUB_TOOLS" "$BOCHS_TOOLS" "$scratch" \
    --raw "$scratch/irq-raw-$seed.json" > "$scratch/irq-$seed.json"
  cmp "$study/evidence.json" "$scratch/irq-$seed.json"
  cmp "$study/raw-observation.json" "$scratch/irq-raw-$seed.json"
done
```

## Results and evidence classification

| Claim ID | Claim | Primary class | Exact scope and evidence | Falsifier or missing evidence |
| --- | --- | --- | --- | --- |
| IRQ-01 | The live gate and source identify the same timer vector and linked entry. | Experimental result | Two exact linked and loaded image identities in Bochs. [Decoded gate](SEL4-X64-PC99-TIMER-IRQ-01/evidence.json) | Different gate type, selector, stack index, offset or code identity. |
| IRQ-02 | The interrupt traverses the C vector and logical IRQ ABIs and reaches the linked timer handler. | Observation | Raw `RDI=157, RSI=0` in `c_x64_handle_interrupt` and `RDI=125` in `handleInterrupt`. The timer handler stack records the return address of its exact linked call. [Raw trace](SEL4-X64-PC99-TIMER-IRQ-01/raw-observation.json) | Different vector, syscall marker, logical IRQ, handler address or call successor. |
| IRQ-03 | IRETQ resumes the recorded ordinary user context on both exact profiles. | Observation | Both saved, restored and live states agree on `(RIP, CS, RFLAGS, RSP, SS) = (0x40000c, 0x2b, 0x202, 0, 0x33)`. The sixteen captured general-purpose registers and original user CR3 are preserved. [Frames and register bundles](SEL4-X64-PC99-TIMER-IRQ-01/evidence.json) | Different saved or resumed context, or missing retirement. |
| IRQ-04 | Five altered records per profile fail the interpretation, and the early user interval hits no timer-path checkpoint. | Experimental result | Two bounded 32-step control windows and ten offline mutations. [Control results](SEL4-X64-PC99-TIMER-IRQ-01/evidence.json) | A modified gate offset, gate type, dispatch vector, return RIP or return IF bit is accepted. |

The live IDT entry at `0xffffffff80819348` names gate target `0xffffffff80805347`. The first observed timer stub instruction boundary is `0xffffffff80805349`, still with user CR3 `0x0f001001` and with the interrupt flag clear. The C dispatcher and timer handler run with kernel CR3 `0x00a1e000`. The `IRETQ` at `0xffffffff80807cb3` runs with user CR3 restored and code privilege still at ring zero. A single debugger step resumes the loop's jump at `0x40000c` in ring three with the user interrupt flag restored. The probe's saved RSP is zero because it performs no stack accesses. The experiment checks restoration of that observed value.

### Negative results, rejected options and UNKNOWN

The early short step interval is an executable control for reaching user code without a corresponding timer-path observation. The record controls alter one gate or frame field at a time. No kernel instruction, APIC setting or guest memory changes were used to manufacture a negative trace. Timer arrival time, APIC in-service/acknowledgment state, hidden translation-cache state and timer behavior under different processor schedules are unmeasured.

## Limitations and threats to validity

This run checks one normal asynchronous event with an inert user thread on each exact upstream ELF and the same Bochs CPU model. The debugger samples selected instruction boundaries. It provides no physical interrupt delivery or timing result and no proof of the architecture, nesting rules, event prioritization, wider exception semantics or preservation of hidden hardware state. The experimental trace supplies a concrete comparison for a future formal system model and leaves X64-M1 open.

## Decision boundary and recommendation

Use these exact traces to discriminate candidates for the timer interrupt entry and restoration part of X64-M1. A model or independent replay that disagrees on the IDT gate, frame, handler ABI or restored context requires investigation of the model, profile and emulator before any machine qualification. The observed PCID transitions are register observations. Actual invalidation effects and the remaining boot, trap and context closure need separate checks.

## Draft impact and traceability

The [roadmap](RT-38-SEL4-X64-END-TO-END.md#4-staged-research-and-exit-criteria) assigns interrupts, descriptor tables and privilege transitions to X64-M1. This report supports the bounded evidence for c3 and c4 in the [X64-M1 registry entry](../../research-management/registry/stage-6.json). The full machine model and hardware gates remain open under the proposed ADR-084.

## Reproduction and quality-gate review

The structured receipt and debugger trace match byte-for-byte across Python hash seeds 37 and 91. Q1 pass for exact configuration and criterion provenance. Q2 pass for documented reader, debugger checkpoints and independent raw layouts. Q3 pass for distinguishing linked, architectural-emulation and physical claims. Q4 pass for the early interval and gate, vector and frame controls. Q5 pass for the bounded decision boundary. Hosted Mermaid rendering and independent reviewer sign-off remain pending.
