# RT-38 user-mode execution on both exact PC99 images with PCID enabled

The [QEMU boot qualification](RT-38-SEL4-X64-BOOT-QUALIFICATION.md) reaches the early PCID feature check in two exact upstream seL4 images, and confirms a ring-three endpoint in a distinct diagnostic build. QEMU TCG 10.0.13 in that fixture does not expose PCID. This study uses the same exact upstream kernel ELF files and GRUB script with a second emulator that exposes PCID and INVPCID. QEMU's exact-profile media used the 4,592-byte compact inert probe. Bochs used the same compact prefix padded to 12,582,912 bytes. The exact module identity agrees with QEMU's separately built diagnostic profile. The [media provenance audit](../../research-management/RT-00/RT-00-PC99-REPORT-RELATIONSHIPS.md) compares the receipt hashes and records both differences. It asks whether the pinned images can execute a known user instruction with the required translation-context feature enabled.

## Boot and observation

Both images are built from seL4 revision `62e345c240a15671484530b4e6e069ce266c28d7` and the [pinned PC99 build settings](RT-38-SEL4-X64-BUILD-SCOPE.md). The runner checks the exact ELF and C receipts and independently extracts both the kernel and probe bytes from the GRUB media. The Bochs `corei7_haswell_4770` model runs one CPU with 256 MiB of guest memory. Its boot log independently records both PCID and INVPCID as exposed features. The same inert module writes a fixed R15 marker before reaching a `pause` loop. The debugger stops at the exact `pause` instruction and captures the complete register state.

```mermaid
flowchart LR
  Kernel["Exact upstream PC99 ELF, default or fast path off"] --> Grub["Verify GRUB media bytes and boot"]
  Probe["Padded inert root probe"] --> Grub
  Grub --> Haswell["Bochs Haswell model exposes PCID and INVPCID"]
  Haswell --> Entry["Stop at the probe's first pause instruction"]
  Entry --> Priv["Check ring-three code segment and R15 marker"]
  Entry --> MMU["Check paging, long mode and PCID register state"]
```

A process-context identifier (PCID) tags cached translations by context. The observed CR4.PCIDE bit and CR3 low value of 1 establish that the emulator executes the selected user context with PCID enabled. The instruction's linear and physical addresses are checked against the breakpoint record and an independent debugger page-table walk. The leaf for the probe is present, user-accessible and writable in both builds, and the walk refuses address zero. The source contains no kernel entry instruction or call in its loop. The test observes the kernel's prior transition into user mode and does not exercise a return path through a syscall.

## Observations

| Observation | Upstream default | Fast path disabled |
| --- | --- | --- |
| Exact prior ELF reproduced and independently extracted from GRUB media | Yes | Yes |
| Instruction pointer and instruction | `0x40000a`, `pause` | `0x40000a`, `pause` |
| Executing physical address | `0xa2100a` | `0xa2100a` |
| Code-segment selector and descriptor privilege | `0x002b`, ring 3 | `0x002b`, ring 3 |
| R15 marker | `0x4c4c4d4c50433939` | `0x4c4c4d4c50433939` |
| CR0.PG, CR4.PAE, CR4.PCIDE and EFER.LMA | All set | All set |
| CR3 context tag | 1 | 1 |
| Debugger page walk | `0x400000` maps to `0xa21000`, and page zero is unmapped | Same |

This closes the immediate emulator feature gap found under QEMU for the pinned images. It is a boot and one-context paging observation on a second interpreter. It does not qualify the emulator as a formal machine model or identify the effect of an INVPCID instruction in an actual workload. The fast-path configuration comparison does not exercise the fast path because the fixture makes no system calls. Physical PC99 conformance, trap/context tests, TLB transition coverage and upstream Isabelle replay remain open. X64-M1 stays open for those remaining evidence requirements. The [seL4_Yield replay](RT-38-SEL4-X64-BOCHS-YIELD.md) uses the same two images to observe a syscall entry, kernel translation context and user ABI return.

## Reproduction

Use CPython 3.12.14, the [previous pinned build inputs](RT-38-SEL4-X64-BUILD-SCOPE.md#reproduction) and the [GRUB setup](RT-38-SEL4-X64-BOOT-QUALIFICATION.md#reproduction). Unpack the Bochs 3.0, terminal-display, BIOS and VGA BIOS packages from the [archive manifest](SEL4-X64-BOCHS-BOOT-01/packages.json) into one local directory. The runner uses util-linux `script` for a local pseudoterminal. The [runner](SEL4-X64-BOCHS-BOOT-01/check.py) verifies the build and media sources at LLMLang revision `0a025ddfab7f58bf9b57ec02647e3119d642b0e5`. The [receipt](SEL4-X64-BOCHS-BOOT-01/evidence.json) preserves runtime binaries, firmware, plugins, media and endpoint observations. The [debugger record](SEL4-X64-BOCHS-BOOT-01/raw-observation.json) preserves the breakpoint and register text. The Mermaid routes were reviewed against the executable setup. Hosted rendering was outside local validation.

```sh
study=research/runtime-and-systems/RT-38/SEL4-X64-BOCHS-BOOT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$SEL4_ARCHIVE" "$SEL4_TREE" \
    "$BUILD_TOOLS" "$BOOT_TOOLS" "$BOCHS_TOOLS" \
    --raw "$out/debugger-$seed.json" > "$out/boot-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/boot-$seed.json" || exit 1
done
```
