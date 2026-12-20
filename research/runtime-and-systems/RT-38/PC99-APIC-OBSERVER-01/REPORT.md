# RT-38 passive and single-stop observation of combined PC99 startup

Study `x64-m7-combined-profile/c2/c3`, experiment
`RT38-PC99-APIC-OBSERVER-01`, updated 2026-12-20. The LLMLang baseline was
`ee8451e2919dfa917ed6f3fb5e605456544cc9e3`. The [main protocol](protocol.json) was preregistered at
`2a2cde5dfd993778a7eb2b7cd4c7b1d0d8d9700f`. The [single-step protocol](step-protocol.json)
was preregistered at `ef496e9b269281a345eb4c1e2bed6ba9450fff42`. The source remains seL4 17.0.0
`62e345c240a15671484530b4e6e069ce266c28d7`. This is
bounded emulated startup evidence for the proposed
[ADR-084](../../../../draft/adr/084-sel4-x64-end-to-end-verification.md).
Both criteria remain open.

## Question and attribution

The [combined manifest replay](../PC99-COMBINED-MANIFEST-01/REPORT.md) reached
the secondary processor and user mode under its detailed Bochs script.
Its coarse script reached the primary's VMXON and VT-d zero-unit path but
timed out before those endpoints. The follow-up asks which outcomes survive
with passive receiver logs, a terminal-only breakpoint, or one earlier
stop. A paired VMXON test then changes exactly one debugger execution
command on the same medium to check whether stepping is sufficient to
change that observed outcome.

The unchanged kernel application processor (AP) trampoline is at physical
address `0x1000`, represented as real-mode segment `0100`, offset zero. The earlier firmware trampoline is at
`9f00:00000000`. In the emulator log, INIT is an initialization
interprocessor interrupt and SIPI is a startup interprocessor interrupt.
An INIT delivery line, CPU1 software reset, CPU1 waiting for SIPI, the SIPI
delivery line and a successful log entry at the kernel vector are distinct
events. The last INIT identifies the sampled kernel AP episode after the
firmware episode. A successful log entry identifies emulator acceptance of
the startup vector. The user endpoint requires a separate debugger record
at ring three with `R15=0x4c4c4d4c50433939`.

```mermaid
flowchart LR
  K["Linked kernel stores · INIT assert, INIT deassert, SIPI vector 1"] --> B["Bochs CPU1 receiver episode"]
  B --> P["Reset and wait precede SIPI · kernel vector accepted"]
  B --> F["SIPI arrives before logged reset/wait · no kernel vector acceptance within bound"]
  P --> E["If user observer is enabled · check ring-three marker separately"]
  P --> L["Passive run · APIC log endpoint"]
  F --> W["Observer wall timeout in affected active runs"]
```

The diagram separates linked send operations from receiver and user
observations. The two exact ELF images' sampled `start_boot_aps` intervals
contain six consecutive stores: three destination/command pairs to the
xAPIC interrupt-command register. The independent byte decoder recovered
`0xc500` (INIT assert), `0x8500` (INIT deassert), and `0x601`
(SIPI, vector 1) in both. The interval contains no explicit delay or timer
programming. This evidence describes the linked sender sequence.
Bochs logs later delivery and software reset in its own event-counter ticks.
The five- and sixteen-tick differences below order those observed events.
They do not measure a physical interval, isolate a LAPIC timer effect,
or attribute the outcome to a specific emulator scheduling mechanism.
[Linked APIC store receipt](linked-apic.json)

## Methods and results

Both profile ELFs were rebuilt from the exact archive and 1,010 Git blobs,
matched to their prior hashes and generated settings, and packaged in
the same two-vCPU Haswell Bochs setup. All runs for each profile used the
same read-only ISO bytes. The paired VMXON experiment reused the combined
ISO of the first matrix byte-for-byte. Both ISO media contain the same inert
padded user ELF. The probe loads the fixed marker into a register and loops.
The observer scripts never modify guest memory or launch guest workloads.
The first paired attempt retained the VMXON breakpoint long enough to catch
the same site on CPU1, which invalidated the CPU0-only checker sequence.
The correction removes that breakpoint after CPU0 in both paired variants
and leaves one explicit single-step as the only difference between them.
The observer correction is recorded at `517d7e7c`.

The passive process has no `-debugger` flag and no breakpoint. It observes
the receiver log through eight host seconds after the second SIPI record,
subject to an 85-second wall deadline from launch. The active deadline is
also 85 seconds from launch. The endpoint-only observer sets a single breakpoint that can
first fire at the user marker. Other active modes add one breakpoint at a
linked kernel site before that endpoint. The AP and VT-d variants simply
continue after the early stop. Two fresh emulator processes exercised each
row, for sixteen process executions in the two published matrices. For repeat outcomes, the table shows counts and the final SIPI tick
minus final INIT tick within each run.

| Profile / observer | Kernel vector accepted | SIPI − INIT, Bochs ticks | User marker |
| --- | ---: | ---: | --- |
| Combined, passive log | 2/2 | 16, 16 | Outside passive scope |
| Combined, endpoint only | 2/2 | 5, 5 | 2/2 |
| Combined, AP start stop | 2/2 | 5, 5 | 2/2 |
| Combined, VT-d zero-unit stop | 2/2 | 5, 5 | 2/2 |
| Verification control, passive log | 2/2 | 16, 16 | Outside passive scope |
| Verification control, endpoint only | 0/2 | 0, 0 | 0/2 before wall bound |
| Combined, VMXON stop then continue | 0/2 | 0, 0 | 0/2 before wall bound |
| Combined, VMXON stop then step | 2/2 | 5, 5 | 2/2 |

The verification-control endpoint-only mode logged INIT and SIPI at the
same emulator tick. Bochs recorded that CPU1 was still running, reset it,
and then left it waiting for SIPI. Its passive and previously archived
detailed runs accepted the kernel vector. The combined endpoint-only mode
reached the same user marker as the earlier detailed run without a stop
before the user checkpoint. Its passive mode accepted the kernel vector but
cannot credit a later linked AP entry or user register state. Even when the
endpoints agree, active and passive event counters show different tick
spacing. The controls therefore qualify claims by Bochs profile and observer.

In the paired experiment, both variants log the final SIPI at tick
`504150404` in both repetitions. Continuing directly from VMXON logs INIT
at the same tick, before CPU1's software reset and wait. Taking one CPU0
step over the linked VMXON lets the receiver log INIT, reset and wait at
tick `504150399`; the SIPI is then accepted at the same `504150404` tick.
The resulting boundary is the relative order of reset and SIPI, even
though the SIPI tick is unchanged. One step is sufficient to change the
sampled outcome for this particular pair. The earlier multi-stop script
with a VMXON step still timed out, so the paired result remains specific
to the surrounding observer script.

## Checks, limits and reproduction

The [runner](check.py) verifies exact media extraction and binds firmware,
GRUB and Bochs tools to the archived manifest. The [auditor](audit.py)
classifies each receiver episode from ordered raw event lines, checks the
debugger commands and live endpoint bytes/register and compares the immutable
media across the matrices. Four altered recordings are refused. They
substitute the firmware vector, move accepted kernel startup before SIPI,
alter the user marker or credit a passive user endpoint. The [first raw matrix](raw-observation.json),
[paired raw matrix](step-observation.json) and [recomputed results](evidence.json)
preserve evidence for all outcomes. The categorical matrix and event
diagram capture the measured comparison without a performance chart.

The available QEMU TCG fixture did not provide the PCID feature required by
the exact kernel and the executor has no KVM device.
A second executable emulator was therefore outside the qualified route.
[Prior QEMU qualification](../RT-38-SEL4-X64-BOOT-QUALIFICATION.md)

The trusted inputs include the pinned source and compiler, extracted firmware
and GRUB, the exact Bochs device and CPU emulator implementation, terminal
and log observer, and host process execution. The AP event relation is
bounded by the observer windows. Establishing observer-independent CPU
startup would require a second engine or physical target with a separate
state observer. To distinguish a timer effect from CPU/event scheduling,
one follow-up is to compare the exact six linked stores and receiver sequence
with a qualified hardware state trace that identifies timer state and
INIT/SIPI ordering separately. Guest entry and exit, DMA remapping units,
physical conformance and the composed LLMLang proof remain separate.

Run from this directory with the exact source, build and emulator tool
roots used in the [preceding manifest replay](../PC99-COMBINED-MANIFEST-01/REPORT.md).
Choose a new ISO output path on the scratch filesystem. The runner keeps
the read-only combined ISO through the hard link at that path so both
matrices share bytes.

```sh
PYTHONHASHSEED=37 python3 -B check.py "$archive" "$tree" "$build_tools" "$grub" "$bochs" "$scratch" --raw main.json --linked-output linked-replay.json --iso-output "$combined_iso"
cmp linked-apic.json linked-replay.json
PYTHONHASHSEED=37 python3 -B check.py "$archive" "$tree" "$build_tools" "$grub" "$bochs" "$scratch" --step-iso "$combined_iso" --raw step.json
python3 -B audit.py main.json --step step.json
python3 -B audit.py raw-observation.json --step step-observation.json
```
