# PC99 Yield with two same-priority thread control blocks

**Registry study:** `x64-m2-source-refinement` · RT-38 · `RT38-PC99-TWO-READY-QUEUE-01`\
**Status:** Bounded hosted observations, with c2 and c3 open\
**Decision:** Exploratory evidence for proposed [ADR-084](../../../../draft/adr/084-sel4-x64-end-to-end-verification.md)\
**Baseline:** LLMLang `483a4ab718fda7327cca3f417e373c83caf65a1a` · seL4 17.0.0 `62e345c240a15671484530b4e6e069ce266c28d7`\
**Updated:** 2026-12-20

## Question and scope

When two different runnable threads share one priority and the root thread voluntarily calls `seL4_Yield`, does the exact PC99 kernel append the root after the waiting thread, select the queue's existing head and leave the root queued? FIFO means first in, first out. A thread control block (TCB) stores the kernel context and scheduler state of one thread. The [prior singleton observation](../PC99-SINGLETON-QUEUE-STATE-01/evidence.json) covers empty and singleton queues. The additional discriminator here is a real list with distinct head and tail. An observation of the switch alone could miss an incorrect queue update.

The [initial protocol](protocol.json) selected the existing stock images. A root-task setup probe reached the fail marker before TCB creation. The [follow-up protocol](capacity-protocol.json) fixed the original applicability test and preregistered a separate supported CMake configuration before building or testing it. The new binary uses the same unchanged upstream source and `KernelFastpath=OFF`. Its generated kernel configuration differs from the fastpath-disabled profile in exactly one of 180 entries, `MAX_NUM_BOOTINFO_UNTYPED_CAPS`, which changes from 50 to 128. Both images otherwise use the single-core, non-MCS PC99 profile. The Bochs ISA model is `corei7_haswell_4770` with 256 MiB and one virtual CPU. Each boot starts the ordinary root task via GRUB Multiboot2. The packaged user ELF has a zero-filled tail to 12 MiB in all five runs.

## Completion criteria and evidence

| Criterion | Test | Result and evidence | Remaining work |
| --- | --- | --- | --- |
| c2 · exact profiles and ordinary setup | Decode the 4 KiB BootInfo page and compare actual setup receipts for the original two profiles and the new profile. | Both original ELFs exposed 50 device descriptors and zero ordinary RAM descriptors. The fixture stopped before any setup call. Capacity 128 exposed 98 descriptors, including 32 suitable RAM descriptors. All five ordinary setup calls returned success in the three capacity-128 runs. [Raw BootInfo and stages](raw-observation.json) · [audit](audit.py) | Reconcile the admitted LLMLang provider and complete artifact correspondence. The exact original images still lack the prerequisite in this loader and simulator profile. |
| c2 · queue and selection | Read the whole ready-queue bank and priority bitmaps at linked call boundaries, then observe the selected TCB enter user code. | Capacity 128 showed the waiting child as the existing head and the root newly appended as the tail. The switch received that head and left only the root ready. The child's normal Yield returned to the root. [Raw bank and debugger registers](raw-observation.json) · [trace builder](check.py) | Prove the matching list relation for the admitted reachable scheduler operations and cover distinct priorities, domains, and errors. |
| c3 · independent control and residual obligations | Compare the same-width user NOP, repeat the observation, and mutate saved data. | The NOP reached the root-return breakpoint before any monitored kernel or child checkpoint. The positive trace repeated on a fresh boot. The independent decoder rejected all three evidence mutations. [Ordered checkpoints](raw-observation.json) · [oracle](audit.py) | Finish independent source-to-spec refinement, all branches, errors and invariants. A single simulator and two threads give bounded evidence. |

## Setup and controls

BootInfo is the initial task's description of the capabilities supplied by the kernel. An untyped capability authorizes retyping part of a memory region into a kernel object. This fixture chooses the first ordinary non-device descriptor with at least `seL4_TCBBits` (11 bits, or 2048 bytes) and creates a TCB in the first free capability slot. The [root task](probe.c) uses the generated libsel4 API for `Untyped_Retype`, `TCB_Configure`, `TCB_WriteRegisters`, `TCB_SetPriority` and `TCB_Resume`. The child shares the initial task's CSpace and VSpace, which provide capability lookup and virtual address mappings. It starts on its own stack, emits a user-register marker and issues the ordinary Yield. Setup fails on any libsel4 error or assertion. The fixture neither retypes device memory nor writes kernel state directly.

Pinned upstream `src/kernel/boot.c` visits device regions before recycled boot memory and ordinary free RAM. Its `provide_untyped_cap` materializes descriptors and capabilities only within the configured limit. This gives a source explanation for the original Bochs readouts. The runtime result still depends on the supplied boot memory map. The enlarged configuration exercises the supported setting without changing source, emitted kernel bytes after linking, or kernel validation. Replacing the user task's two-byte `syscall` with two-byte `66 90` preserves every other file-backed loaded user byte and provides the ordinary return control. The builder binds exact calls to the new linked ELF and checks the concrete offsets used by the independent decoder.

## Results

| Kernel profile | Usertask | BootInfo descriptors | Ordinary RAM | Fits a TCB | Successful setup calls | Root outcome |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| Original fastpath disabled | Yield | 50 | 0 | 0 | 0 | Setup refusal |
| Original upstream default | Yield | 50 | 0 | 0 | 0 | Setup refusal |
| Capacity 128 | Yield, two separate boots | 98 each | 32 each | 32 each | 5 each | Child runs and yields back |
| Capacity 128 | Same-width NOP | 98 | 32 | 32 | 5 | Root passes the boundary directly |

In capacity 128, the first eligible untyped was slot 93 and child capability slot 125. The [chart generator](chart.py) derives counts directly from the independent BootInfo audit. The table resolves the measured counts and outcomes together.

```mermaid
sequenceDiagram
    participant R as Root user task
    participant K as PC99 scheduler
    participant C as Child user task
    Note over K: Ready list [child], running root
    R->>K: Yield
    Note over K: Append root, ready list [child, root]
    Note over K: Select old head, ready list [root]
    K-->>C: Enter child
    C->>K: Yield
    K-->>R: Return after root call
```

The sequence depicts the measured positive transition. The root TCB was `0xffffff800f008400` and the child TCB was `0xffffff8000100400`. The independent [audit](audit.py) decodes 256 two-pointer queue headers and both bitmap levels at each of five kernel stops per positive run, for 1280 headers per run. All non-empty headers belonged to domain 0, priority 255. Level 1 was `0x8` and physical level-2 word 0 was `0x8000000000000000`, with the other three words zero throughout. The child's captured forward scheduler link pointed to the root at switch entry. The two TCBs had the expected priority and domain, and the child set its marker before yielding back. The audit rejects swapped endpoints, the old root left in the current-thread field after selection, and a missing Level-2 bit.

The source configuration comparison and the generated API layout bind the test to the pinned release. The fixture exercises the stock kernel's generated interface and provides a concrete transition against which LLMLang can check a scheduler model. All kernel-side observations apply to the named hosted profiles. Unmeasured scope includes other root loaders and memory maps, other queue lengths and domains, competing priorities, preemption, physical execution, complete provider mapping and proof of refinement.

## Reproduction and artifact identity

Use the pinned source archive and Git tree, extracted build and GRUB tools, Bochs runtime with BIOS and VGA ROM, and the two exact prior ELFs documented in the [build receipt](../SEL4-X64-BUILD-SCOPE-01/evidence.json) and [Bochs receipt](../SEL4-X64-BOCHS-BOOT-01/evidence.json). The builder checks all 1010 regular upstream files against the manifest, checks the expected prior tools, validates generated settings and verifies the two boot files by extraction from each ISO. The study records every ISO hash, including media with packaging timestamps. Replay compares the exact kernel, compact user ELF, padded module, GRUB core and normalized emulator configuration, plus the raw debugger and memory evidence. The Bochs configuration uses no randomized input selection. File names below denote the pinned local inputs.

```sh
cd research/runtime-and-systems/RT-38/PC99-TWO-READY-QUEUE-01
python3 -B check.py sel4.tar.gz tree.json build-tools grub-tools bochs-tools original-images --raw /tmp/pc99-two-ready.json
python3 -B audit.py raw-observation.json --compare /tmp/pc99-two-ready.json
python3 -B chart.py raw-observation.json /tmp/pc99-bootinfo.svg
```

Compilation uses CMake 3.31.6, Ninja 1.12.1, GCC 14.2.0 and GNU binutils 2.44 from the pinned build tool profile. The upstream generated libsel4 headers are used with a freestanding GNU C fixture, since GNU assembly statements occur in the released x86 headers. Only the root task uses the libsel4 IPC buffer helper. The fixture's linker script keeps its code and data in separate load segments. The debugger uses linear breakpoints, register readout and read-only `writemem` export. The attached hashes and actual stop addresses are machine-readable in [raw evidence](raw-observation.json).

Source review, preregistration, executable reproduction and independent data decoding are available here. The previous two exact binaries are reported only at the observed setup boundary. The extended profile supplies a genuine FIFO scheduling witness without changing the target architecture or satisfying the remaining [X64-M2 roadmap](../RT-38-SEL4-X64-END-TO-END.md#4-staged-research-and-exit-criteria) obligations.

| Quality gate | Result for this bounded report |
| --- | --- |
| Q1 · Traceability | Pass. The report links the protocols, pinned prior receipts, exact fixture and independent raw artifact checks. |
| Q2 · Inspectable method | Pass. The builder verifies source, tool and profile identities and the auditor reconstructs the claims using guest memory and register readouts. Both consume the same simulator outputs and use the linked build's field offsets. |
| Q3 · Claim classification | Pass. The BootInfo counts, linked transition and user markers are bounded observations. The source explains the descriptor order. A whole-kernel theorem and loader-independent applicability remain untested. |
| Q4 · Falsifiers | Pass. The two original setup refusals, same-width NOP, repeated positive and three mutations exercise distinct outcome checks. |
| Q5 · Decision boundary | Pass. Both parent criteria stay open. No normative changes or profile promotion follow from the observations. |
