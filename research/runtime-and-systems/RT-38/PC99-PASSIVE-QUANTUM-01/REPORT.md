# RT-38 passive PC99 startup across Bochs quantum and IPS

Study `x64-m7-combined-profile/c2/c3`, experiment
`RT38-PC99-PASSIVE-QUANTUM-01`, updated 2026-12-20. The [revision audit](../../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) found neither the
reported LLMLang baseline `3446af59972681b9e9c8ee0e8d88e68a8a03d87d`
nor the matrix registration `c09a624245ebfb7f23d9b55755838e61c313fa15`.
The package at `a24fdf26` preserves the results. Recover the original
affinity replay prerequisite and registration history before claiming
an exact reproduction. Both subjects use stock
seL4 17.0.0 revision `62e345c240a15671484530b4e6e069ce266c28d7` and
existing linked ELFs. This evidence informs the proposed
[ADR-084](../../../../draft/adr/084-sel4-x64-end-to-end-verification.md).

## Question and method

The [observer comparison](../PC99-APIC-OBSERVER-01/REPORT.md) distinguished
passive startup from debugger timing on the exact two-core combined
image. The [SMP affinity replay](../PC99-SMP-AFFINITY-MIGRATION-01/REPORT.md)
required an extra startup step under its debugger script. This study varies
two explicit Bochs settings while running without the debugger.
The SMP quantum is the configured number of instructions in a virtual
CPU scheduling slice. IPS is Bochs' configured nominal instruction rate
for the simulated machine. The experiment asks whether the outcomes and
event ticks repeat at each fixed setting, and which claims carry between
two existing subjects.

All sixteen boots use separate Bochs processes, the same pinned Haswell
model and firmware, two virtual CPUs and 256 MiB. Each subject uses one
bit-identical ISO across every case. The combined ELF is
`fbf0770559f38bb4afd628c86bbaa023b7c19a6ef658539b7a048158f31e8df4`.
The keep-affinity ELF is
`2cae6ab55a9951860c28317e9c76de60ded3d6095d4595aaa68875d4b4cfbbba`.
The runner extracts and hashes both kernel and module at the start and
checks whole ISO identities before and after the matrix. Each launch
has no debugger flag or script, receives no console commands and
uses only the emulator and firmware logs as the observer. Captures
end eight host seconds after the second logged SIPI or at an overall
105-second wall limit. The runner verifies the actual SMP quantum
printed by Bochs and records the requested IPS setting.

```mermaid
flowchart LR
  E["One exact ISO per subject"] --> C["Explicit quantum and nominal IPS"]
  C --> R["Two cold Bochs processes per cell · log observation only"]
  R --> B["Identify firmware trampoline at 9F00"]
  B --> K["Compare kernel INIT, reset, SIPI and acceptance at 0100"]
  K --> U["Keep later CPU and user architectural state outside passive inference"]
```

The diagram separates the BIOS episode from the kernel
application-processor episode. The INIT and startup IPI (SIPI) tick
difference is a within-process Bochs log coordinate. It does not measure
elapsed hardware time or establish a required APIC timer delay.

## Executed matrix

| Exact subject | Quantum | Nominal IPS | Kernel vector accepted | SIPI minus INIT, Bochs ticks |
| --- | ---: | ---: | ---: | ---: |
| Combined | 1 | 40,000,000 | 2/2 | 4, 4 |
| Combined | 1 | 80,000,000 | 2/2 | 4, 4 |
| Combined | 4 | 40,000,000 | 2/2 | 4, 4 |
| Combined | 4 | 80,000,000 | 2/2 | 4, 4 |
| Combined | 16 | 40,000,000 | 2/2 | 16, 16 |
| Combined | 16 | 80,000,000 | 2/2 | 16, 16 |
| SMP affinity, keep fixture | 4 | 80,000,000 | 2/2 | 4, 4 |
| SMP affinity, keep fixture | 16 | 80,000,000 | 0/2 | 0, 0 |

All eight within-cell pairs agree in outcome, absolute INIT, reset and
SIPI ticks, serial-drop-message classification and terminal observation
category. The alternate nominal IPS changes the combined absolute event
coordinates while preserving the per-quantum relative differences in the
sample. Quantum 16 at 80,000,000 IPS exactly matches the earlier
implicitly configured passive combined readings, with INIT at
`753849274` and SIPI at `753849290`. The combined subject accepts the
kernel trampoline in all twelve sampled runs.

The separate affinity subject supplies the outcome discriminator. At
quantum 16 the final SIPI arrives before the logged CPU1 reset and wait
in both runs. Both logged kernel INIT and SIPI have tick `729848171`,
and the kernel vector remains unaccepted through the bounded capture.
At quantum 4 reset and wait occur ahead of SIPI by four ticks. The
emulator records acceptance at `0100:00000000` and the kernel prints its
boot-finished serial message in both runs. The original debugger-assisted
migration result retains its scope. Passive trampoline acceptance and
the kernel's serial message supply no user register observation.
[Raw matrix](raw-observation.json) · [Derived results](evidence.json)

## Artifact and evidence checks

The [auditor](audit.py) reconstructs event ordering from raw CPU1 and APIC1
lines, checks the exact case coverage and separates requested settings,
applied quantum and observed outcomes. It refuses five altered records
that substitute a firmware vector, shift the reset order, supply a wrong
ISO, report the wrong effective quantum or claim an unobserved user
endpoint. The table shows counts and event coordinates, with no runtime
performance chart. All observations share the same interpreter and host;
agreement in two cold starts establishes bounded repeatability only.
A different emulator or physical target is a separate qualification.

The two exact ISO layout receipts remove the three large regenerable
payloads, retaining timestamp-dependent metadata, the El Torito header
prefix and all other original bytes. The [restorer](media.py) accepts the
exact regenerated kernel, compact root probe and GRUB core. It restores
the file ranges, zero-pads the compact probe, preserves the original
El Torito-modified first 64 bytes and verifies each final ISO digest.
Both reconstructed media were separately checked against their original
byte sequences. [Combined ISO layout](combined-iso-layout.json) ·
[SMP affinity ISO layout](smp-affinity-keep-iso-layout.json)

The result qualifies the observed combined and keep-affinity AP startup
premises under named hosted settings. For X64-M7, a following observer
would need to establish the live secondary kernel and user state without
the same breakpoint or stepping sensitivity. Exact guest behavior, a
nonzero VT-d setup, linked/loaded theorem composition, physical
correspondence and the full manifest remain open. C2 and c3 stay open.

## Reproduction

Use the exact compiled kernels and compact root probe files of the
[combined](../PC99-COMBINED-MANIFEST-01/REPORT.md) and
[affinity](../PC99-SMP-AFFINITY-MIGRATION-01/REPORT.md) experiments.
The compact probes are respectively 4,592 and 22,760 bytes. With their
same GRUB tool distribution, create the common GRUB core using the
previous early script. Then restore both exact boot media and rerun.
A restore performed in another directory uses the same metadata and
requires the same payload identities.

```sh
LD_LIBRARY_PATH="$grub_tools/usr/lib/x86_64-linux-gnu" \
  "$grub_tools/usr/bin/grub-mkimage" -O i386-pc-eltorito \
  -d "$grub_tools/usr/lib/grub/i386-pc" -p /boot/grub -o core.img \
  -c ../SEL4-X64-BOOT-QUALIFICATION-01/early.cfg \
  biosdisk iso9660 multiboot2 serial terminal echo boot
python3 -B media.py combined restore "$combined_kernel" "$combined_probe" core.img combined.iso
python3 -B media.py smp-affinity-keep restore "$affinity_kernel" "$affinity_keep_probe" core.img affinity.iso
python3 -B check.py combined.iso affinity.iso "$grub_tools" "$bochs_tools" "$scratch" --raw replay.json
python3 -B audit.py replay.json
```
