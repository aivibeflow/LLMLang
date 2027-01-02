# RT-38 higher-half X64 ELF load-layout pilot

[X64-M1](../../../PLAN.md#651-sel4-x86-64-end-to-end-verification-rt-38-extension) requires an exact image load relation independently of source and ISA proofs. This pilot asks whether a small freestanding executable can be bound to a closed load layout with explicit file-backed bytes, zero-fill and distinct virtual and physical ranges. It uses a synthetic image whose entry body is a fixed constant return. The image is an inspectable artifact and is never executed. The [upstream baseline](RT-38-SEL4-X64-UPSTREAM-BASELINE.md) addresses a separate seL4 source and prover scope.

## Candidate layout

The linker places the image in the higher canonical half for an assumed 48-bit linear address space. It declares two 4 KiB-aligned `PT_LOAD` entries. One contains read-execute code and read-only constant bytes in the same segment. The other contains read-write data and zero-fill, with no execute flag. The physical test window is `[0x100000, 0x200000)` and this fixture uses one fixed difference between virtual and physical addresses. The validator checks that the address intervals are half-open, fit their windows, are disjoint and use nonoverlapping file ranges. The entry must lie in the file-backed executable bytes. An explicitly allowed link layout makes scope visible. A general ELF loader would need additional policies for other segment forms, alignments, large pages, dynamic relocation and boot state.

```mermaid
flowchart LR
  Source[Small assembly and exact linker script] --> ELF[Freestanding two-segment ELF]
  ELF --> Decode[Closed program header decoder]
  ELF --> Reference[Independent GNU readelf view]
  Decode --> Match[Compare file and address ranges]
  Reference --> Match
  Match --> Proof[Lean range and material statements]
  Decode --> Controls[Refuse modified metadata controls]
```

The routing diagram separates byte decoding from the checked mathematical relation. The Lean model defines a loaded virtual address as either a file offset, a zero-filled byte or outside the segment. It proves bounded file reads under profile assumptions, zero fill after the file-backed prefix and unique assignment for two ordered disjoint virtual ranges. The exact fixture also checks physical disjointness. The GNU view supplies an independent parse of the selected ELF headers, symbol placement and relocation information.

## Results

| Segment | Virtual base | Physical base | File offset | File bytes | Memory bytes | Flags |
| --- | --- | --- | --- | ---: | ---: | --- |
| Code and constants | `0xffffffff80000000` | `0x100000` | `0x1000` | 10 | 10 | Read, execute |
| Data and zero fill | `0xffffffff80001000` | `0x101000` | `0x2000` | 8 | 48 | Read, write |

The exact entry is `0xffffffff80000000`, the first file-backed byte of the executable segment. The writable segment has a 40-byte zero-filled tail. Both parsing routes agree on the two mappings. GNU `readelf` shows no relocation section and no named undefined symbol. The build uses no standard library and treats unmatched sections and unexpected dynamic-linkage residue as link failures. The recorded bytes include the emitted instructions and constants. These observations establish structural closure and do not provide the execution semantics of the instruction sequence.

Fifteen deterministic metadata controls were refused. They cover truncated headers, a foreign machine identifier, an incorrect program table, a nonload segment, incompatible permissions, misalignment, file extent, canonical and physical windows, misplaced entry, overlapping virtual, physical or file ranges, and inconsistent virtual-to-physical displacement. The mutated bytes remain inputs to this local parser and do not run through an operating-system loader. Nine Lean theorem reports cover three general model properties and six exact layout properties. The scope excludes an actual boot loader, page table and TLB behavior, privileged execution, entry stack and register state, processor feature admission, and any seL4 or LLMLang binary. Those remain separate M1 and M3 obligations.

## Reproduction

Use GNU binutils and the exact Lean version recorded in the [receipt](X64-ELF-CLOSURE-01/evidence.json). The [checker](X64-ELF-CLOSURE-01/check.py) assembles and links the [entry](X64-ELF-CLOSURE-01/entry.S) using the [layout](X64-ELF-CLOSURE-01/Image.ld) in a temporary directory. It compares the [Lean material model](X64-ELF-CLOSURE-01/Layout.lean) with facts generated for the decoded image. The receipt preserves exact tool and source hashes, linker arguments, the independent header dump, segment payloads and all refusal identities. Both hash seeds produced byte-identical receipts.

```sh
study=research/runtime-and-systems/RT-38/X64-ELF-CLOSURE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    "$(command -v as)" "$(command -v ld)" "$(command -v readelf)" "$LEAN" \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

The diagram was checked against the two parsers and the proof model. Hosted rendering was outside local validation.
