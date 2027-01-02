# RT-38 independently reconstructed PC99 user page walks

The [exact Bochs boot](RT-38-SEL4-X64-BOCHS-BOOT.md) and [Yield context replay](RT-38-SEL4-X64-BOCHS-YIELD.md) record an active page-table root and PCID on both pinned x86-64 PC99 images. A debugger's reported linear-to-physical mapping comes from the same emulator as the running guest. This follow-up asks whether an independently specified four-level, 4-KiB page-walk model recovers that mapping from freshly read physical memory words. It also checks what happens when an intermediate entry is absent or when a selected permission bit differs.

## Model and measurement

The probe stops at linear address `0x40000a` in user mode. CR3 contains a root frame plus a 12-bit process-context identifier, or PCID. The earlier raw debugger walk supplies addresses at which to take targeted physical reads. The new monitor session reads each selected 64-bit word as two separate 32-bit lanes and joins them in little-endian order. It also reads 16 physical bytes from the mapped code frame and compares the probe's entire 14-byte loadable code with the independently extracted ELF payload. The previous receipt is used for read locations and expected runtime identity. The values consumed by the new model come from the fresh physical reads.

```mermaid
flowchart LR
  Root["Observed CR3 and exact probe address"] --> Read["Fresh physical reads at the table entry addresses"]
  Read --> Walk["Independent four-level walk"]
  Walk --> Leaf["Leaf frame plus the original page offset"]
  Walk --> Null["Stop on nonpresent null-page directory entry"]
  Leaf --> Code["Compare physical code bytes with exact ELF"]
  Controls["Changed context, reachability and permission controls"] --> Walk
  Walk --> Lean["Check the exact word snapshots and controls in Lean"]
```

The model checks 48-bit canonicality and uses address shifts 39, 30, 21 and 12 for the four 9-bit indices. Every table entry is 8 bytes. The model identifies a 4-KiB frame independently of the low PCID bits and checks presence at every level. It intersects user and writable permission bits across all levels. The high no-execute bit removes execute permission when EFER.NXE permits that bit. If an entry sets it with NXE clear, the model reports a reserved-bit case. Large pages and other machine configurations lie outside this profile. The two exact runtime snapshots have neither a large-page entry in this walk nor NXE enabled.

## Observations

| Check | Observed or checked result |
| --- | --- |
| Exact PC99 inputs | Both previously pinned ELF images reproduce and reach the original probe with PCID 1. Each run records five physical paging words and the bytes of the code. |
| Probe page | Python and Lean derive the executing physical address `0xa2100a`, with user, write and execute bits enabled along the observed path. The complete 14-byte code agrees with the GRUB payload. |
| Null page | The actual directory word for address zero is nonpresent. The independent model stops at that directory entry, matching the emulator's earlier null-page observation. |
| Address and structure controls | A noncanonical address, a missing leaf in the captured table and an injected large-page marker each receive a separate refusal. |
| Permission and context controls | Clearing ancestor U or W restricts the effective permission. Setting ancestor NX with NXE enabled removes execute permission. The same NX bit with NXE clear is refused. A changed PCID preserves the modeled frame and changes the tag. |

The privileged permission and alternate-PCID cases are in-memory model controls. The guest page tables are left intact. On each of the two real configurations Lean checks both translations and the eight controlled cases. The two general kernel proofs establish that changing the admitted context tag does not affect the masked root and that composing a mapped frame with an offset preserves the offset. No solver verdict supplies a proof premise.

The experiment contributes a bounded MMU artifact check to X64-M1. Physical reads and the breakpoint both come from Bochs, so the evidence checks consistency across its interfaces and a separate decoder. It does not establish independent CPU implementation agreement, a full architectural treatment of reserved bits, accessed/dirty updates, TLB reuse and invalidation, physical PC99 conformance or kernel refinement. Those claims remain open.

## Reproduction

Use CPython 3.12.14, Lean 4.36.0 and the same [Bochs, GRUB and C build inputs](RT-38-SEL4-X64-BOCHS-BOOT.md#reproduction). The [runner](SEL4-X64-PC99-PAGE-WALK-01/check.py) checks the pinned LLMLang inputs at `9681fe4440fd0113485a8b3e98f682af66f91681`, rebuilds both upstream ELF files, captures the physical words and checks the [Lean model](SEL4-X64-PC99-PAGE-WALK-01/Walk.lean). The [stable receipt](SEL4-X64-PC99-PAGE-WALK-01/evidence.json) records exact inputs and generated Lean fixtures. The [raw monitor trace](SEL4-X64-PC99-PAGE-WALK-01/raw-observation.json) retains both sets of physical read lines and the surrounding register output. The diagram tracks those evidence stages. Hosted rendering was outside local validation.

```sh
study=research/runtime-and-systems/RT-38/SEL4-X64-PC99-PAGE-WALK-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$SEL4_ARCHIVE" "$SEL4_TREE" \
    "$BUILD_TOOLS" "$BOOT_TOOLS" "$BOCHS_TOOLS" "$LEAN" \
    --raw "$out/page-debugger-$seed.json" > "$out/page-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/page-$seed.json" || exit 1
done
```
