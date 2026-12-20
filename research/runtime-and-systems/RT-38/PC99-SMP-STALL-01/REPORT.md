# PC99 ordinary remote stall completion

**Registry study** `x64-m5-smp-refinement` · criterion c2 · `RT38-PC99-SMP-STALL-01`\
**Baseline** LLMLang `3db116db5686e213c15240465a4b10269ee97a28` · seL4 17.0.0 `62e345c240a15671484530b4e6e069ce266c28d7`\
**Decision status** Bounded hosted evidence under proposed [ADR-084](../../../../draft/adr/084-sel4-x64-end-to-end-verification.md)\
**Updated** 2026-12-20

## Question and scope

Does a normal call to suspend a root-owned thread running on the other processor complete a blocking remote stall before it returns? The [non-blocking PC99 reschedule replay](../PC99-SMP-RESCHEDULE-01/REPORT.md) observes a child becoming runnable through vector 159. This study runs a different path after startup and placement have finished. It sees the actual vector 158 and both participants in the blocking response barrier. The [earlier two-core acknowledgement model](../RT-38-X64-TWO-CORE-ACK.md) describes the instance-independent ordering question. The present observation supplies one concrete scheduler case with linked instructions and observed counter state.

The [protocol](protocol.json) pins the same unmodified two-core, one-domain, legacy non-MCS capacity-128 ELF used for the reschedule study. The checker generates released libsel4 headers against the identical kernel settings and reuses the exact kernel ELF without rebuilding it. The [root fixture](probe.c) uses ordinary boot-granted RAM and a TCB capability. The child is configured to run at priority 254 and affinity 1 while the root runs on CPU 0 at priority 255. The [child](probe.S) sets a marker and a readiness word in its shared address space, then remains in a pause loop. At the observation start, the debugger sees it executing user instructions on CPU 1. The root invokes the normal `TCB_Suspend` operation. The matched control has a single changed loaded word, skips that call and reaches the same return marker. Both boot the same exact kernel ELF with the same firmware and interpreter.

## Linked path and observations

The existing kernel calls `remoteTCBStall` from the normal TCB invocation path when the target runs on another CPU. The sender distributes a blocking remote-call IPI and joins `ipi_wait`. The receiver takes the ordinary linked vector entry, executes `ipiStallCoreCallback`, clears the pending state and reaches the same `ipi_wait` code. In that routine, a locked `xadd` increments a shared arrival count. The last arrival advances `globalsense` and resets the count. The sense is a shared round counter used by the waiting side to distinguish completion of the round it joined.

The [runner](check.py) checks upstream source, relative linked calls and the xadd bytes, and decodes the counted field address directly from the xadd instruction. It uses the covering physical load segment to derive the barrier address. The debugger reports both CPU register files and reads the three physical words for count, sense and expected remote participants. CPU selection changes only the debugger view. The sender checkpoint is removed after observing the blocking dispatch because a later ordinary reschedule can call the same generic sender routine. The [audit](audit.py) matches actual CPU-indexed PCs and checks the counter evidence independently.

```mermaid
sequenceDiagram
    participant R as CPU 0 root task
    participant S as CPU 0 kernel
    participant A as CPU 1 kernel
    participant B as Shared barrier
    R->>S: Suspend the running CPU 1 child
    S->>A: Blocking vector 158, mask 0x2
    S->>B: First locked arrival, count 0 to 1
    S->>B: Wait for globalsense to change
    A->>A: Run ordinary remote stall callback
    A->>B: Second locked arrival, observe count 1
    B-->>S: Sense advances to 1, count resets
    S-->>R: Verified successful Suspend return
```

The diagram describes the observed arrival order. At the root return marker, CPU 1 was still in ring zero at `0xffffffff8080db9b`, inside the linked `rescheduleRequired` routine. The separate event check accepts either participant order when counts, causal relations and final state match. CPU 1's linked interrupt entry precedes the callback, and the callback precedes its barrier arrival. No wall-clock timing estimate follows from these debugger stops.

| Criterion slice | Observed on the exact SMP ELF | Independent control |
| --- | --- | --- |
| Normal root invocation with child running remotely | At the pre-suspend boundary the root had six successful setup steps and CPU 1's user registers show the child's marker and pause loop. The root observed successful Suspend as its seventh step. | The control reaches its final marker after six steps, with the child still running its same user loop. |
| Blocking IPI delivery and remote stall | CPU 0 sends vector 158 with mask 2 and blocking flag 1. CPU 1 reaches the linked interrupt stub and stall callback through the actual IRQ path. | The audit rejects a changed vector. The control reaches the root marker before any monitored dispatch or receiver. |
| Both CPUs join the linked barrier | Both CPUs stop at the same file-backed `lock xadd`. Count is 0 at CPU 0's arrival and 1 at CPU 1's arrival. At the second arrival CPU 0 is waiting in the linked sense loop. The final count is 0 and sense moves from 0 to 1 before successful return. | The audit rejects duplicated participant identity, unchanged final sense and a changed terminal count. The no-call control leaves the three physical barrier words unchanged. |

## Reproduction and limits

Use the pinned [two-node toolchain](../RT-38-X64-PC99-SMP-STARTUP.md#reproduction) and the exact capacity-128 kernel from the preceding [reschedule replay](../PC99-SMP-RESCHEDULE-01/REPORT.md#reproduction-and-decision-boundary). The loader and emulator tools are the same pinned local inputs. The [raw observation](raw-observation.json) preserves both CPU register views and physical words. The [compact evidence](evidence.json) records the independently calculated progression and four refused changes. Both seeded rebuilds of the fixtures and boots reproduced the same checked observations. Replay comparisons retain the exact payloads and observations and exclude the serialized ISO hash because its packaging contains timestamps. The table and diagram display trace states, which have no sampled timing metric.

```sh
cd research/runtime-and-systems/RT-38/PC99-SMP-STALL-01
PYTHONHASHSEED=37 python3 -B check.py sel4 tree.json build-tools grub-tools bochs-tools smp-cap128.elf --raw /tmp/smp-stall-37.json
PYTHONHASHSEED=91 python3 -B check.py sel4 tree.json build-tools grub-tools bochs-tools smp-cap128.elf --raw /tmp/smp-stall-91.json
python3 -B audit.py /tmp/smp-stall-37.json --compare /tmp/smp-stall-91.json
```

The result gives one ordinary cross-core acknowledgement trace on a deterministic hosted profile. Repeated and overlapping epochs, arbitrary ordering or progress, hardware consistency, remote translation invalidation and complete SMP refinement remain separate. The physical word addresses are guest physical addresses in this emulator profile. The exact lock operation and two participants provide a candidate system-model discriminator, with all general concurrency and physical hardware obligations still open.

| Quality gate | Scoped review |
| --- | --- |
| Q1 · Traceability | Pass. Exact source, reused kernel, fixture options and raw state are pinned and traceable. |
| Q2 · Inspectable method | Pass. Independent byte and state interpretation check the exact linked sites, physical words and CPU ownership. The monitor and live execution share the same emulator. |
| Q3 · Claim classification | Pass. This is an ordinary execution observation and correspondence boundary, with no general scheduling, lock or hardware theorem. |
| Q4 · Falsifiers | Pass. The no-call control and four offline evidence changes test the observed distinctions. |
| Q5 · Decision boundary | Pass. Both broader [X64-M5 criteria](../../../research-management/registry/stage-6.json) remain open. |
