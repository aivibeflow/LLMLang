# RT-38 PC99 Multiboot2 data at the exact kernel entry

**Registry study** `x64-m3-binary-refinement`, criterion c3.
**Experiment** `RT38-PC99-MULTIBOOT2-HANDOFF-01`.
**Baseline** Repository `4e70cf996ef4598521c62f59b98af55f22967a6c`, upstream seL4 `62e345c240a15671484530b4e6e069ce266c28d7`.
**Evidence** Bounded emulated observations, exact byte comparison and independent archive audit.
**Decision status** Exploratory under proposed [ADR-084](../../../draft/adr/084-sel4-x64-end-to-end-verification.md).

## Question and scope

The [GRUB load-material replay](RT-38-SEL4-X64-LOADER-MATERIAL.md)
checked the file and zero-tail bytes of three kernel load segments per
image. It also checked the handoff magic in EAX and the address alignment
in EBX. The [load composition theorem](RT-38-SEL4-X64-LOAD-COMPOSITION.md)
uses the segment observations as premises and leaves the Multiboot2 data
outside its memory relation. This experiment asks what the pointer in EBX
actually names at the same physical entry in the same emulator profile.

GRUB gives seL4 a Multiboot2 information block. Its length precedes a
sequence of tagged records padded to eight-byte boundaries. A module tag
names a separately loaded payload. A memory-map tag describes address
ranges as reported to the guest. The experiment records the tag framing,
module, map and final end tag before the first kernel instruction. It
compares the module with the expected bytes, through the same independent
ISO extraction check as the original boot replay. The [protocol](PC99-MULTIBOOT2-HANDOFF-01/protocol.json)
fixes the artifact identities, observations and falsifiers.

```mermaid
flowchart LR
  E["Pinned upstream ELF and probe"] --> G["Build unchanged GRUB media and independently extract inputs"]
  G --> H["Break on the physical entry before executing the kernel"]
  H --> I["Read EBX information block and decode tags"]
  H --> P["Stream all bytes from the referenced module"]
  L["Previously measured PT_LOAD ranges"] --> X["Check disjoint ranges against the reported usable map"]
  I --> X
  I --> P
  G --> M["Compare every streamed byte with admitted probe"]
  P --> M
  X --> C["Additional observed boot premises for X64-M3"]
  M --> C
```

The upper path holds the exact media and entry fixed. The two evidence
paths inspect distinct objects. Only the bounded metadata extent, named
module extent and previous load relations are joined.

## Results and evidence

For both exact ELF profiles, the first stop has EAX `0x36d76289`,
EBX `0x7179b0` and instruction address `0x10041e`. Paging is disabled
in the measured 32-bit protected-mode phase. Each capture contains
1,256 bytes of framed Multiboot2 information inside the 4,096-byte read.
The two information blocks have distinct exact hashes. Both have 12 tags
including one terminal tag, one module and a version-zero memory map
with six entries of 24 bytes each.

| Check | Falsifier | Observed for each profile | Boundary |
| --- | --- | --- | --- |
| Entry and framing | Register mismatch, malformed extent, missing required tag or missing termination | The matching entry names the block at `[0x7179b0, 0x717e98)`. | Other tags were traversed for framing. Their payload meanings were outside the test. |
| Module identity | Wrong extent or any differing byte | The module occupies `[0xa21000, 0x1621000)`. All 12,582,912 bytes, exactly 12 MiB, match the probe independently checked against the ISO extraction. | This includes the padded tail and measures the RAM contents at entry. |
| Physical range consistency | Overlap or a range outside the reported usable map | The information block, module and three prior `PT_LOAD` ranges are pairwise disjoint and lie within the reported usable interval `[0x100000, 0xfff0000)`. | The map is an observed GRUB claim for this emulator. Its ranges have no physical hardware validation here. |
| Defensive archive checks | Acceptance of the changed receipt | Four offline controls refuse truncated information, missing termination, shortened module extent and placement overlapping the information block. | The controls compare copies of observer data. The guest and media are unchanged. |

The [receipt](PC99-MULTIBOOT2-HANDOFF-01/evidence.json) preserves both raw
information blocks, the decoded tag extents, both module hashes, the exact
input hashes and each refusal. Its [archive auditor](PC99-MULTIBOOT2-HANDOFF-01/audit.py)
reads the little-endian fields from the raw bytes without importing the
replay parser. It independently checks all five address ranges against
the prior receipt and the raw map. Module-byte equality was also checked
in each replay by comparing stream chunks directly. The streamed module
bytes are regenerated on demand from the pinned media inputs.

## Reproduction and limitations

Prepare the exact `upstream-default.elf` and `fastpath-disabled.elf`
as in the [Yield replay](RT-38-SEL4-X64-YIELD-DISPATCH.md#reproduction)
and use the [pinned Bochs and GRUB tool roots](RT-38-SEL4-X64-BOCHS-BOOT.md#reproduction).
This replay used CPython 3.12.14, GNU binutils 2.44, Bochs 3.0,
GRUB 2.12-9+deb13u4 and genisoimage 1.1.11 on Linux x86-64.
The runner checks exact executables, BIOS, VGA ROM and Bochs plugin hashes
against the earlier receipt. Each seeded replay starts Bochs twice per
profile. The first stop resolves the module extent. The second repeats
the same information read and streams the full module from guest RAM
through a FIFO. Sparse storage kept the largest allocated scratch
checkpoint at 708,608 bytes per profile.

```sh
study=research/runtime-and-systems/RT-38/PC99-MULTIBOOT2-HANDOFF-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    "$SEL4_SOURCE" "$PC99_IMAGES" "$GRUB_TOOLS" "$BOCHS_TOOLS" "$out" \
    > "$out/handoff-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/handoff-$seed.json" || exit 1
done
python3 -B "$study/audit.py"
```

Both seeds give byte-identical receipts. The archive auditor independently
rederives the categorical counts and ranges. Exact research inputs remain
unchanged at applicability checkpoint `bd87b16ad9690f912fdb02d22f63f78a082d2fdb`.
The table and diagram express the discrete observations without a
statistical chart. Hosted Mermaid rendering remains untested.

The results support an initial boot-data premise for these upstream ELFs.
A downstream proof can consume explicit byte and range statements instead
of assuming that an aligned pointer names valid data. The observed map,
the emulator, GRUB and its firmware remain in this experiment's trust
boundary. The next check is to relate these observations to the upstream
Multiboot2 consumer and to an exact LLMLang-linked image, then account for
later initialization, address translation, traps, ABI, context and
effects. [X64-M3 c3](../../research-management/registry/stage-6.json)
remains open.
