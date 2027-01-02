# RT-38 PC99 boot control-register feature projection

**Study** `x64-m1-machine-model/c3/c4` · open

**Experiment** `RT38-PC99-BOOT-CONTROL-REGISTERS-01` at PR #1090 head
`4d0f9605659a1007f75e8860123c98142083918d`

**Protocol** [workload, outcomes and falsifiers](protocol.json) at
`5f1123a8fa917f89c1d036104727047ec24a8189`

**Evidence** [raw Bochs stops](raw-observation.json) · [recomputed results](evidence.json) ·
[rejected setup spelling](setup-diagnostic.json)

## Question and scope

Do the exact stock upstream-default and fastpath-disabled PC99
images set CR0 write protection during ordinary CPU initialization
and independently project the CPU's supervisor-mode feature bits
into CR4? CR0.WP is the architectural write-protect setting in
supervisor mode. SMEP is the supervisor-mode execution-prevention
setting, and SMAP is the supervisor-mode access-prevention setting.
Here the observable contract is the bits and the control flow used
to set them.

On the selected configurations, `PRINTING` and
`DANGEROUS_CODE_INJECTION` are both false. The pinned C source writes
CR0.WP, reads CPUID leaf 7 subleaf 0, and tests EBX bit 20 for SMAP
and bit 7 for SMEP. The corresponding CR4 bits are 21 and 20.
Earlier reports observe other boot transitions, including
[long mode](../PC99-LONG-MODE-01/REPORT.md), [CPU descriptor loading](../PC99-DESCRIPTOR-LOADS-01/REPORT.md),
and [XSAVE setup](../RT-38-SEL4-X64-XSAVE-BOOT.md). This experiment checks
the separate WP sequence and the two independently guarded CR4 writes
before those later user-context checks.

~~~mermaid
flowchart LR
  Begin["Ordinary init_cpu"] --> WP["Apply CR0.WP mask"]
  WP --> Cpu["CPUID 7.0 reads advertised bits"]
  Cpu --> SMAP{"EBX bit 20"}
  SMAP -->|Set| WriteA["Set CR4 bit 21"]
  SMAP -->|Clear| SMEP{"EBX bit 7"}
  WriteA --> SMEP
  SMEP -->|Set| WriteE["Set CR4 bit 20"]
  SMEP -->|Clear| User["Continue boot to existing ring-3 marker"]
  WriteE --> User
~~~

Each arrow from a test represents the next linked instruction observed
after the branch. The guest runs the existing inert probe and ordinary
boot code. The monitor records state without writing to guest registers
or memory, forcing accesses, or changing page tables.

## Method and result

The runner binds both seL4 17.0.0 images and the boot media to the
previously pinned stock receipts at upstream commit
`62e345c240a15671484530b4e6e069ce266c28d7`. It checks the generated
configuration digests, identifies the exact source masks, and
independently reads file-backed instruction bytes from both ELF
load mappings. The Bochs checkpoints identify matching bytes at
the loaded physical locations. The monitor steps over each selected
write or branch once. In a feature-absent row the write breakpoint
stays installed while execution follows the bypass and continues
through the existing user endpoint.

The first setup used an unsupported `include_features` directive for
SMAP. Bochs returned a configuration error before executing the guest.
The retained [setup records](setup-diagnostic.json) show the failure.
The preregistered feature matrix was then executed with the supported
`add_features="smap"` and `exclude_features="smep"` controls on the same
Haswell Bochs model. All other boot, firmware, GRUB and user-image
inputs follow the pinned profile.

| CPU row | CPUID.7.0 EBX | SMAP write | SMEP write | Ring-3 CR4 |
| --- | ---: | --- | --- | ---: |
| Baseline | `0x27ab` | Bypassed | Observed | `0x170220` |
| Add SMAP | `0x1027ab` | Observed | Observed | `0x370220` |
| Exclude SMEP | `0x272b` | Bypassed | Bypassed | `0x70220` |
| Add SMAP and exclude SMEP | `0x10272b` | Observed | Bypassed | `0x270220` |

The two images agree on these four rows. Across the matrix the
other CPUID leaf-7 words and EBX bits agree. The exact CR0 control
write changes `0xe0000011` to `0xe0010011` in every replay. The
SMAP write changes only CR4 bit 21 and the SMEP write changes only
CR4 bit 20. The captured source operands predict each resulting
control-register value. The write-protect setting and each chosen
feature bit persist to the unprivileged marker. CR4 has other
unrelated boot changes before the marker, including later FPU setup.

The [auditor](audit.py) validates branch displacements from instruction
bytes, derives the branch prediction from the observed CPUID bits,
and checks the actual next PC, one-step register delta and final user
state. Both hash seeds reproduced the same raw observations. Its six
mutated controls per observed row cover stale loaded
bytes, wrong leaf, wrong feature bit, wrong branch flag, an unrelated
CR0 bit changing, and a changed user-mode CR4 result.

## Reproduction and remaining obligations

Use the predecessor [boot and XSAVE inputs](../RT-38-SEL4-X64-XSAVE-BOOT.md),
with the original stock images and unchanged inert marker.

~~~sh
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B check.py "$archive" "$tree" "$images" "$grub_tools" "$bochs_tools" "$scratch" "/tmp/rt38-boot-cr-$seed.json" || exit 1
done
python3 -B audit.py /tmp/rt38-boot-cr-37.json --images "$images" --compare /tmp/rt38-boot-cr-91.json > /tmp/rt38-boot-cr-evidence.json
cmp evidence.json /tmp/rt38-boot-cr-evidence.json
~~~

This adds a feature-controlled emulator receipt for the exact linked
instructions and the resulting machine state. The x86-64 model still
needs independently checked semantics covering memory permissions,
including the access checks and actual writable/executable-page
behavior associated with these bits. Physical evidence and observed
invalidation effects for c4 remain separate. Neither c3 nor c4 is
closed by these boot observations.
