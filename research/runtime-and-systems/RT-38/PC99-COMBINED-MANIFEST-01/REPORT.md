# RT-38 detached replay of the combined PC99 manifest

- Study `x64-m7-combined-profile/c3`
- Experiment `RT38-PC99-COMBINED-MANIFEST-01`
- LLMLang baseline `c884fbbabf09a6c7c5369a1b102600d2fe0a5e13` and reported local registration `1caae273f4f6133d565f3fdc5bd3b0418fdf6e86`
- seL4 17.0.0 revision `62e345c240a15671484530b4e6e069ce266c28d7`
- Evidence covers source identities, clean builds, linked bytes and bounded emulator observations.
- Updated 2026-12-20.
- The combined-profile qualification and c3 remain open. This work informs the proposed [ADR-084](../../../../draft/adr/084-sel4-x64-end-to-end-verification.md).

## Question and alternatives

The [composition audit](../RT-38-X64-PROFILE-COMPOSITION-AUDIT.md)
observed that a two-core request with one scheduler domain realizes SMP, VT-x,
VT-d and 64-bit guest support. It configured the target and left linking and
execution open. Its verification-build control realizes SMP but masks off both
Intel feature providers. Can each exact archived configuration now be rebuilt
from pinned sources, loaded, and exercised through a bounded ordinary boot on
the same two-CPU emulator? For an LLMLang manifest, generated configuration,
linked support, hardware initialization and later behavior each need their own
evidence.

The runner reuses the archived requested flags verbatim. It rebuilds seL4 in
fresh Ninja directories from the exact upstream archive verified against
1,010 regular Git blobs and compares generated JSON to the earlier cases. It
checks the ELF's three load segments with an independent ELF parser and GNU
`readelf`, then attributes debugger instructions to the physical addresses and
file-backed bytes of their linked sites. Both media use the same padded inert
probe, GRUB boot script, firmware, Haswell CPU model, 256 MiB and two virtual
CPUs. The probe loads a fixed marker into register R15 and runs an inert loop. It never
creates a guest or starts device activity.

The verification control tests whether an ordinary AP (application processor)
and user boot are observable here when VT-x and VT-d are excluded by the
realized build configuration. This is a profile comparison. The archived
verification-build flag affects generated policy and does not isolate a
single causal feature difference. Switching to a different machine with
remapping would answer the separate question of actual VT-d initialization on
that machine.

```mermaid
flowchart TD
  A["Pinned source archive and Git tree"] --> C["Archived combined and verification-control flags"]
  C --> L["Generated config and linked ELF identities"]
  L --> G["GRUB packages each ELF with the same inert module"]
  G --> E["Bochs reads exact entry bytes"]
  E --> V["Combined · primary VMXON and VT-d zero-unit branch"]
  E --> N["Control · secondary boot and inert user marker"]
  V --> S["Combined AP startup"]
  S --> D["Detailed observer · CPU1 boot and CPU0 user marker"]
  S --> F["Coarse observer · capture bounded APIC outcome"]
  D --> R["Record reached and unavailable endpoints"]
  F --> R
  N --> R
```

The flow shows the provenance checks before execution and where the two
observed boot paths differ. VT-x refers to Intel processor virtualization.
`VMXON` enters VMX operation and is distinct from loading a guest or executing
a guest instruction. VT-d refers to Intel DMA remapping. A remapping-capable
binary can run code that accepts zero discovered remapping units. A zero-unit
run supplies no evidence about DMA translation hardware.

## Linked subjects and results

| Profile | Generated JSON SHA-256 | Kernel ELF SHA-256 and size | Linked scope |
| --- | --- | --- | --- |
| Combined | `c6dbde9c03264663bb8ed87ee42d9824b2496b2edc1136b59f77fd68542529b6` | `fbf0770559f38bb4afd628c86bbaa023b7c19a6ef658539b7a048158f31e8df4`, 2,162,664 bytes | SMP, VT-x, VT-d and 64-bit guest support. |
| Verification control | `308bc78be43053248b1038206c8e2cf43e79d473d5b8d078ae140299f1c836d7` | `b9bfdc2c46d1ea1d9aa705853a72d4c3eb763e780b9a46ee0b42e4a7fd3e2cb3`, 156,680 bytes | SMP. Its linked image has no VT-x or VT-d initialization provider. |

Both realized profiles use one scheduler domain and two cores, PCID and XSAVE,
with kernel debug, printing and fast path disabled. The identical sample at
physical entry `0x10041e` identifies one loader checkpoint. The packaged ELF
digests and distinct later linked checkpoints identify the separate subjects.
The sample covers exact entry and subsequent observed instruction bytes.
Checking other loaded bytes, zero-fill, and a full source-to-target mapping
for the combined image remains a separate task.

## Coverage and exclusions

| Claim | Combined profile | Verification control | Boundary |
| --- | --- | --- | --- |
| Exact build, packaged ELF and entry | Observed | Observed | Pinned source and tools, exact generated config, ELF load table, media extraction, Multiboot2 entry and sampled instructions. |
| VT-x startup | On both CPU0 and CPU1, `CR4.VMXE` is set at the linked `VMXON`. The selected CPU’s RIP advances by six bytes and both CF and ZF are clear after the instruction. | Excluded in generated config and linked scope. | The emulator executes `VMXON` on two CPUs. Guest objects, VM entry, VM exit and EPT translation are outside this probe. |
| VT-d bootstrap | The bootstrap receives zero discovered units and follows the zero-unit return. | Excluded in generated config and linked scope. | No remapping unit is observed and no translation, request, drain or IOTLB behavior is exercised. |
| SMP and user endpoint | Under the detailed observer, CPU1 reaches linked boot and initialization. CPU0 reaches the ring-three inert marker. | CPU1 reaches its linked boot entry and CPU initialization. CPU0 reaches the same ring-three inert marker. | Both exact profiles succeed under this stop protocol. Coarser observations must be qualified separately. |
| Formal, physical and timing status | Open | Open | No checked Isabelle theorem, composed LLMLang binary or policy theorem, physical PC99 execution, performance measurement, traffic or platform promotion. |

## Observer control

The coarser debugger script retains the same boot inputs and removes the
zero-unit return and AP startup breakpoints. The combined image still reaches
CPU0's `VMXON` and the VT-d call with zero discovered units. Its final logged
INIT and SIPI arrive at the same Bochs tick, followed by a log entry that CPU1
was still running, a CPU1 reset and a wait for SIPI. The selected CPU1 boot and
user endpoints are absent by the observer's wall-time bound. With the detailed
script, the final SIPI follows INIT by five emulator ticks and CPU1 starts at
the kernel trampoline. The verification control reaches AP and user endpoints
under both scripts. [Raw coarse observation](coarse-observation.json)

These logs distinguish outcomes under the two debugger scripts. A tick is the
Bochs event counter used to order sampled events. The result supplies neither
a processor timing measurement nor attribution to a single breakpoint.
The positive startup claim applies to the detailed observer protocol.

## Remaining discriminator

A future follow-up should attach exact Bochs configuration and firmware aliases
to an independently defined model of INIT/SIPI delivery, or replay the same
kernel, user and policy subjects on a supported PC99 platform with discovered
VT-d units. Check secondary entry and CPU1 VMXON, nonzero remapping-unit
initialization, then the precise allowed guest and device observations
required by the frozen claimed profile. Link any formal or physical evidence
by its exact artifact and configuration. Keeping guest or device activity out
of this boot probe keeps the startup inference independent of such behavior.

## Independent checks and reproduction

The [protocol](protocol.json) pins source/archive identities, tool and fixture
inputs, planned controls and refusal conditions. A [follow-up protocol](observer-protocol.json)
fixes the CPU-local observer and tests the stop-density discrepancy.
The [runner](check.py) records linked bytes and terminal outputs. The [auditor](audit.py) separately
parses the raw stop text and register values and checks which evidence admits
each scope. Offline controls refuse a missing source file, transplant of the
earlier SMP-only ELF, substitution of the verification-control configuration,
a load claim from ELF linkage alone, unsupported guest, DMA, physical and
proof scopes, an altered loaded opcode and a substituted debugger CPU. Ten
offline substitutions are checked independently of target execution. See the [recomputed results](evidence.json) and the
[raw observer output](raw-observation.json).

Trust remains in the pinned upstream source/tree acquisition, the compiler
and its system libraries, ELF/disassembly inspection tools, GRUB and firmware,
Bochs and its debugger, and the host process and pty environment. The detailed observations under seeds 37 and 91 are byte-for-byte identical
(`d65681ef5bc8becc46829f8708147b397601a4876b3b4b1f85d9b6de55f08e46`).
The second run reports a clean detached worktree at
`8e92853f6a6b569ef106431f3f6c4095bf396733`. The [revision audit](../../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could recover
neither that tree nor the earlier registration. The published digests
allow a content comparison. Rechecking the clean-tree claim requires
the original tree or a fresh clean run. Both runs rebuilt from a new verified archive extraction and share the
backend and debugger. The transition table and diagram present categorical
results without a performance chart.

Use the exact [build tool setup](../RT-38-SEL4-X64-BUILD-SCOPE.md#reproduction)
and [GRUB and Bochs setup](../RT-38-SEL4-X64-BOCHS-BOOT.md), plus Python
with the recorded `pexpect` and `ptyprocess` identities. Run the following
inside this directory on the same pinned checkout, with a fresh scratch
directory for each run.

```sh
PYTHONHASHSEED=37 python3 -B check.py "$archive" "$tree" "$build_tools" "$grub" "$bochs" "$scratch" --raw seed37.json
PYTHONHASHSEED=91 python3 -B check.py "$archive" "$tree" "$build_tools" "$grub" "$bochs" "$scratch" --raw seed91.json
PYTHONHASHSEED=37 python3 -B check.py "$archive" "$tree" "$build_tools" "$grub" "$bochs" "$scratch" --coarse --raw coarse.json
python3 -B audit.py seed37.json --compare seed91.json --coarse coarse.json
python3 -B audit.py raw-observation.json --coarse coarse-observation.json
```
