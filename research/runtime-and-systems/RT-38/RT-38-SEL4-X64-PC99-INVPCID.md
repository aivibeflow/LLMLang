# RT-38 boot-time INVPCID on both pinned PC99 images

The [PCID-enabled Bochs boot](RT-38-SEL4-X64-BOCHS-BOOT.md) confirms that both exact PC99 images reach user mode with PCID enabled. The [physical page walk](RT-38-SEL4-X64-PC99-PAGE-WALK.md) checks one address translation after boot. Neither observation identifies the translation-cache invalidation instruction used when the kernel builds its initial address-space window. This experiment binds one actual boot instruction to that source rule and observes its issue and completion.

## Source rule and observation

At the pinned upstream seL4 revision, `map_kernel_window` calls `invalidateLocalTranslationAll`. With PCID configured, that helper requests `INVPCID_TYPE_ALL_GLOBAL` (type 2) and supplies zero for the address and ASID fields. The helper masks ASID to 12 bits and constructs a 128-bit descriptor with two 64-bit fields. The no-PCID source branch instead toggles the global-page flag. That source alternative remains outside this execution study.

The runner rechecks both prior ELF hashes and the unchanged kernel and probe bytes in the GRUB media. It independently disassembles the exact linked `map_kernel_window` routine and locates its `INVPCID` instruction. In Bochs, a debugger breakpoint samples the issuing register and reads all four 32-bit descriptor lanes from the pointed-to stack address. A single step checks the exact successor address. A later breakpoint checks that the same boot run reaches the inert ring-three probe.

```mermaid
flowchart LR
  Source["Pinned kernel-window call and type-2 source rule"] --> Link["Exact linked instruction in each ELF"]
  Link --> Before["Ring 0, PCID enabled, type 2 and zero descriptor"]
  Before --> Step["Single-step the instruction"]
  Step --> Next["Observe the exact linked successor"]
  Next --> User["Continue to the exact ring-three probe"]
```

The linked instruction is six bytes. A breakpoint at its address establishes reachability, and a step to its exact successor establishes observed completion in the emulator. Separate record controls change the issuing type, one descriptor lane or the post-instruction program counter. The checker refuses these altered observations without executing altered guest instructions.

## Results and limits

Both exact PC99 profiles execute the same type-2 instruction in `map_kernel_window` at `0xffffffff8010c4d3` and reach its successor at `0xffffffff8010c4d9`. At the breakpoint the code selector has ring-zero privilege, paging and PCID are enabled, and RDX is 2. The descriptor at RSP is 16 zero bytes. The step preserves the captured RSP and RDX. Both boots then reach the known user marker with ring 3 and PCID 1. All three altered-observation controls are refused on both profiles.

The result adds exercised privileged instruction and boot translation-cache maintenance evidence to X64-M1. It checks the instruction, operand and completion in one ISA emulator. The experiment does not read hidden translation-cache entries or distinguish implementations that retire the same instruction while invalidating different entries. A behavioral remap or a qualified machine model would be needed to establish the scope of invalidation. User/kernel exception coverage, physical PC99 qualification, SMP shootdown acknowledgement and Isabelle replay remain open.

## Reproduction

Use CPython 3.12.14, GNU binutils 2.44 and the pinned [C, GRUB and Bochs setup](RT-38-SEL4-X64-BOCHS-BOOT.md#reproduction). The [runner](SEL4-X64-PC99-INVPCID-01/check.py) reads previous LLMLang sources and receipts at `e74323c3d7ea385937b599436bc3249ab0d704d5`. The [stable receipt](SEL4-X64-PC99-INVPCID-01/evidence.json) retains exact tool, source, media and machine-state identities. The [raw trace](SEL4-X64-PC99-INVPCID-01/raw-observation.json) retains all three debugger checkpoints for both profiles. The Mermaid sequence was checked against source, disassembly and the two probe runs. Hosted rendering was outside local validation.

```sh
study=research/runtime-and-systems/RT-38/SEL4-X64-PC99-INVPCID-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$SEL4_ARCHIVE" "$SEL4_TREE" \
    "$BUILD_TOOLS" "$BOOT_TOOLS" "$BOCHS_TOOLS" \
    --raw "$out/invpcid-raw-$seed.json" > "$out/invpcid-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/invpcid-$seed.json" || exit 1
done
```
