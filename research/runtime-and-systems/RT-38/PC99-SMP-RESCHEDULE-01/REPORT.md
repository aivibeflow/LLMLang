# PC99 remote resume through the normal reschedule IPI

**Registry study** `x64-m5-smp-refinement` · criterion c2 · `RT38-PC99-SMP-RESCHEDULE-01`\
**Baseline** LLMLang `f26265f06552d5b84cd64d3db69ffda442ce066d` · seL4 17.0.0 `62e345c240a15671484530b4e6e069ce266c28d7`\
**Status** Bounded hosted result, with c2 and c3 open\
**Updated** 2026-12-20

## Question and boundary

Can the running two-node PC99 kernel wake an ordinary lower-priority child on an idle secondary processor after both cores finish startup? The [earlier exact SMP startup replay](../RT-38-X64-PC99-SMP-STARTUP.md) observed the secondary processor entering its lock and scheduler startup path. The [bounded ordering model](../RT-38-X64-TWO-CORE-ACK.md) studies a different round-trip completion relationship. Here the observable path is a **non-blocking reschedule interprocessor interrupt** (IPI) followed by actual ring-three execution on CPU 1. The result supplies one downstream scheduler and APIC delivery observation for X64-M5.

The [protocol](protocol.json) fixes an original two-node ELF with BootInfo descriptor capacity 50 and a separate unchanged-source stock configuration with capacity 128. BootInfo describes the initial task's boot capabilities. The extra capacity permits the kernel to hand out ordinary RAM descriptors after its device entries in this emulator. Both configurations use one domain, legacy non-MCS scheduling, PCID and the same two Bochs vCPUs. The generated kernel configurations agree in 179 of 180 entries. The one remaining entry is the supported `MAX_NUM_BOOTINFO_UNTYPED_CAPS` setting.

The [root fixture](probe.c) only uses normal boot-granted capabilities and released libsel4 calls. It creates and configures a TCB, installs a minimal user context, assigns priority 254 below the root's 255, calls `TCB_SetAffinity`, then calls `TCB_Resume`. The [inert child](probe.S) only sets a register marker and pauses. Both capacity-128 variants use the same boot media recipe and kernel ELF. The only differing loaded user bytes are one 8-byte affinity word with values 1 and 0. CPU 1 is idle before enabling the remote child. The control keeps the child at a lower priority on the already active CPU 0.

## Method and checks

The [runner](check.py) checks 1,010 upstream regular files against the pinned Git tree, records tool hashes and binds the linked sender and receiver sites to the rebuilt kernel bytes. The compiler inlines the normal mask check into `schedule`. An initial breakpoint on the separate out-of-line `doMaskReschedule` function did not observe the active route. The corrected check stops on the exact linked conditional branch in `schedule` after filtering the mask, then on the linked generic dispatch and interrupt entry. The next instruction at `int_9f+2` is the usable entry after the linked zero push.

Bochs reports which CPU hit each breakpoint separately from the debugger's selected register view. At each stop the runner uses the documented `cpu N` debugger selection and reads both register files. The [independent audit](audit.py) selects the corresponding CPU from the stored views, checks the exact linked PC and privilege, and reconstructs the relevant order and register arguments. All operations affecting guest state are ordinary boot and libsel4 operations.

```mermaid
sequenceDiagram
    participant R as CPU 0 root task
    participant S as CPU 0 scheduler
    participant A as CPU 1 interrupt handler
    participant C as CPU 1 child task
    R->>S: Resume lower-priority child assigned to CPU 1
    S->>S: Filter ready-update mask to 0x2
    S->>A: Send non-blocking vector 159
    par Receiver progresses
        A->>C: Reach child entry and ring-three marker
    and Sender returns
        S-->>R: Resume call returns normally
    end
```

The diagram shows the required causal path. Root return and CPU 1 delivery can interleave after the send. In the affinity-0 control, the mask check is reached with zero, and the root reaches its return marker before any monitored dispatch, delivery or child event.

| Test under c2 | Outcome | Independent check |
| --- | --- | --- |
| Original stock two-node BootInfo prerequisite | The initial task reaches its setup refusal before any API call. BootInfo contains 50 device descriptors and no ordinary RAM descriptors. Both logical CPUs are present. | Decode the full BootInfo page and compare the guest probe's descriptor counters and setup stage. |
| Matched ordinary setup and local control | Capacity 128 yields 99 descriptors, with 33 ordinary RAM descriptors large enough for a TCB. Both variants complete the same five setup calls and the Resume call. Affinity 0 reports a zero filtered mask and reaches the CPU 0 return marker. | Match actual loaded affinity bytes, per-step API status and CPU-indexed breakpoints. |
| Remote mask, delivery and selected user task | Affinity 1 produces CPU 0 mask 2 and non-blocking dispatch of vector 159. CPU 1 starts at the linked idle loop, reaches the interrupt entry and then executes the child's ring-three marker. | Check vector and mask registers, actual stop CPU and its own register view, and the causal event order. Reject changed mask, receiving CPU or marker in the recorded evidence. |

## Reproduction and decision boundary

Prepare the [exact source, tree and build inputs](../RT-38-SEL4-X64-BUILD-SCOPE.md#reproduction), the original two-node ELF from the [SMP startup replay](../RT-38-X64-PC99-SMP-STARTUP.md#reproduction), and the same Bochs and GRUB tool roots. The runner uses only local inputs, one build directory at a time and sparse boot media. The [raw record](raw-observation.json) contains the tool and image identities, complete initial BootInfo pages, debugger selections, register slices and status bytes. The [compact audit](evidence.json) records the results and independent refusal controls. The diagram and table show categorical outcomes, with no interrupt-latency or ordering-rate estimate.

```sh
cd research/runtime-and-systems/RT-38/PC99-SMP-RESCHEDULE-01
PYTHONHASHSEED=37 python3 -B check.py sel4 tree.json build-tools grub-tools bochs-tools original-smp.elf --raw /tmp/smp-resume-37.json
PYTHONHASHSEED=91 python3 -B check.py sel4 tree.json build-tools grub-tools bochs-tools original-smp.elf --raw /tmp/smp-resume-91.json
python3 -B audit.py /tmp/smp-resume-37.json --compare /tmp/smp-resume-91.json
```

The two candidates are distinct from the single-core verified profile. The observed vector is the normal reschedule interrupt. Proof of lock invariants, remote translation invalidation and acknowledgements, memory ordering under contention, scheduler progress under arbitrary interleavings and physical hardware execution remain open. The result remains an input for future concurrent refinement and hardware controls under proposed [ADR-084](../../../../draft/adr/084-sel4-x64-end-to-end-verification.md).

| Quality gate | Review for the observed scope |
| --- | --- |
| Q1 · Traceability | Pass. The preregistration, source and tool pins, original ELF and separate generated configuration are preserved. |
| Q2 · Inspectable method | Pass. An independently decoded BootInfo and CPU-indexed register views match actual linked sites. The monitor and execution share the same emulator. |
| Q3 · Claim classification | Pass. Configuration, source explanation and live observations remain separate. |
| Q4 · Falsifiers | Pass. The original prerequisite refusal, affinity control and three offline evidence changes are checked. |
| Q5 · Decision boundary | Pass. This bounded runtime case leaves the two parent criteria open. |
