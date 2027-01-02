# RT-38 exact PC99 kernel load bytes at the GRUB handoff

The [prior Bochs boot replay](RT-38-SEL4-X64-BOCHS-BOOT.md) reached a user instruction in both pinned seL4 images. That endpoint depends on enough of the kernel having loaded to boot, while [X64-M3](RT-38-SEL4-X64-END-TO-END.md#4-staged-research-and-exit-criteria) needs a concrete initial memory relation for the linked image. This study checks the loaded bytes at the boundary itself. The [synthetic ELF pilot](RT-38-X64-HIGHER-HALF-ELF.md) checks a candidate load relation without running a loader. This follow-up exercises the unchanged GRUB media and the actual upstream PC99 layouts, each of which has three read-write-execute load segments.

## Observation and independent expectation

A physical breakpoint stops at the kernel ELF entry before its first instruction executes. The debugger sees ring-zero protected mode, a flat 32-bit code segment, paging and long mode off, Multiboot2 magic `0x36d76289` in EAX and a nonzero aligned handoff pointer in EBX. With paging off, the debugger's linear memory dump addresses match the physical load addresses in this configured emulator. An independent physical word read at the first segment observes the expected ELF signature.

An ELF64 decoder reads the three program headers directly and agrees with the build receipt and GNU `readelf`. For each `PT_LOAD`, it compares every byte at `p_paddr` through the file-backed prefix with the bytes at `p_offset`. It then checks that the remaining `p_memsz − p_filesz` bytes are zero. Whole kernel and padded module hashes match the prior boot setup. Using only the final user marker would miss extra or altered bytes that the kernel never consumes. Observing only a few words at entry would leave the rest of the load extent unchecked.

```mermaid
flowchart LR
  ELF["Pinned PC99 ELF"] --> Headers["Decode and compare all three load headers"]
  ELF --> GRUB["Pinned GRUB ISO"]
  GRUB --> Stop["Break at the physical ELF entry"]
  Stop --> Dump["Read whole load intervals with paging off"]
  Headers --> Compare["File prefix equality and zero tail"]
  Dump --> Compare
  Mutants["Changed prefix or zero byte in dump"] --> Compare
```

The two paths derive expected bytes from the exact ELF and obtain actual bytes independently from the emulator. The refusal controls change only the local copy of one dump byte. They do not modify the kernel, loader or emulator memory.

## Results and limits

Both profiles stopped at `0x10041e`. Each run checked 8,582,485 bytes across all three nonoverlapping physical intervals.

| Image profile | Matching file bytes | Observed zero bytes | Refused dump mutations |
| --- | ---: | ---: | ---: |
| Upstream default | 116,898 | 8,465,587 | 6 of 6 |
| Fast path disabled | 116,866 | 8,465,619 | 6 of 6 |

Each mutation changes the first file-backed byte or the first zero-tail byte of one segment. The observations show that the bytes are present and the tails are zero at handoff. They do not establish whether every zero byte was explicitly written by the loader, since preexisting RAM can already hold zero. The aligned pointer check does not validate the pointed-to Multiboot2 structures. The observation depends on the pinned emulator, BIOS, GRUB media and debugger. It supplies one initial-memory premise for X64-M3. The full boot relation, permission and translation properties after entry, physical conformance and composition to a binary theorem remain open. No timing data was collected. The [physical load composition proof](RT-38-SEL4-X64-LOAD-COMPOSITION.md) shows when the observed segment relations give a unique combined initial RAM relation.

## Reproduction

Prepare both exact image files as described in the [Yield dispatch replay](RT-38-SEL4-X64-YIELD-DISPATCH.md#reproduction) and the tools from the [Bochs replay](RT-38-SEL4-X64-BOCHS-BOOT.md#reproduction). Use CPython 3.12.14, GNU binutils 2.44 and Bochs 3.0. The [runner](SEL4-X64-LOADER-MATERIAL-01/check.py) checks inputs at `f7848a551848d90c0a0545075fd34c8a88347fbc`. The [receipt](SEL4-X64-LOADER-MATERIAL-01/evidence.json) records all segment bounds, file and full RAM digests, counts and control dispositions. The [debugger trace](SEL4-X64-LOADER-MATERIAL-01/debugger.json) records the entry state. The full dumps are regenerated in the scratch directory and removed after each run. Both seeds produce byte-identical receipts and entry traces. The diagram was checked against the runner and records. Hosted rendering was outside local validation.

```sh
study=research/runtime-and-systems/RT-38/SEL4-X64-LOADER-MATERIAL-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$IMAGES" "$BOOT_TOOLS" "$BOCHS_TOOLS" "$out" \
    --raw "$out/loader-debugger-$seed.json" > "$out/loader-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/loader-$seed.json" || exit 1
  cmp "$study/debugger.json" "$out/loader-debugger-$seed.json" || exit 1
done
```
