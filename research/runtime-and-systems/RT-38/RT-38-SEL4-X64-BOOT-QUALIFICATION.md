# RT-38 PC99 boot handoff and feature qualification under emulation

[X64-M1](../../../PLAN.md#651-sel4-x86-64-end-to-end-verification-rt-38-extension) needs evidence that an exact linked image can pass its loader and machine assumptions. The [build audit](RT-38-SEL4-X64-BUILD-SCOPE.md) identifies two reproducible ELF64 PC99 images from seL4 revision `62e345c240a15671484530b4e6e069ce266c28d7`. One uses the upstream X64 cache preset. The other explicitly disables the fast path. This study tests how far those files execute under the available QEMU translator and separates their results from a modified diagnostic control.

## Boot routes

The QEMU direct kernel loader and GRUB Multiboot2 consume the same rebuilt ELF bytes. The runner checks the two SHA-256 identities against the original build receipt. It also extracts each ELF from the GRUB ISO with isoinfo and compares its bytes with the build input. The guest runs with one virtual CPU, 256 MiB of memory, SeaBIOS and no network interface. FSGSBASE enables user-level reads and writes of segment bases, a huge-page feature enables the kernel's selected page size, and a process-context identifier (PCID) distinguishes translation contexts in hardware. The kernel checks those CPU features before entering its C boot path.

```mermaid
flowchart LR
  Exact["Two exact upstream PC99 ELF64 images"] --> Direct["QEMU direct kernel loader"]
  Direct --> Reject["ELF64 direct-load refusal"]
  Exact --> Grub["GRUB Multiboot2, unmodified ELF bytes"]
  Grub --> Features["Early FSGSBASE, huge-page and PCID checks"]
  Features --> TCG["TCG cannot supply PCID"]
  Probe["Diagnostic build with PCID off and one domain"] --> DG["GRUB and selected emulated CPU"]
  DG --> Module["Load the inert, bounded user probe"]
  Module --> QMP["Sample CPL, instruction pointer and marker register"]
```

The diagnostic build disables the fast path, PCID and IOMMU, sets one domain, enables serial printing and disables verification-build mode. It retains the same pinned upstream source. The [user probe](SEL4-X64-BOOT-QUALIFICATION-01/probe.S) writes a fixed marker to register R15 and loops without memory writes, syscalls or privileged instructions. The [link script](SEL4-X64-BOOT-QUALIFICATION-01/probe.ld) sets its entry to `0x400000` and gives it one readable, executable load segment. Optional 12 MiB module packaging adds zero bytes after the compact ELF and leaves its loadable segment unchanged. GRUB includes the module only when its boot script supplies the module directive.

## Observed results

| Image and route | Observation |
| --- | --- |
| Both exact images with QEMU's direct loader | Rejects the ELF64 kernel before guest boot. |
| Both exact images, GRUB and Nehalem CPU | Each emits the FSGSBASE refusal. Adding FSGSBASE reaches the huge-page refusal, and also adding 1 GiB-page support reaches the PCID refusal. |
| Both exact images, same features plus requested PCID | QEMU reports that TCG does not support PCID and the kernel still observes it as absent. The executor has no KVM device. |
| Diagnostic image with no Multiboot2 module directive | Kernel reports the missing userland module. |
| Diagnostic image with padded probe and the selected Nehalem CPU | Kernel loads the probe, then stops at the XSAVE support check. |
| Diagnostic image with padded probe and QEMU's max CPU | Kernel reports dropping to user space. QEMU's monitor confirms CPL 3, the R15 marker and an instruction pointer inside the two-instruction loop. The sampled state also has paging and long mode active and PCID off. |

The printed boot info warns that some untyped regions cannot be reported in the diagnostic success case. The monitor confirms execution of this probe without establishing completeness of boot info, the general user ABI or mapping security. The exact upstream profiles reach the early hardware check and do not reach the successful control condition on this executor. The result exercises the loader, ordered feature refusals and one ring transition in a different configured image. Physical PC99 correspondence, PCID-enabled execution, MMU and TLB invariants, trap/context qualification and all Isabelle proof sessions remain open. The [later Bochs replay](RT-38-SEL4-X64-BOCHS-BOOT.md) reaches user mode on both exact images in a different emulated CPU profile with PCID enabled.

## Reproduction

Use CPython 3.12.14, GNU binutils 2.44, the tools and source/archive inputs from the [build audit](RT-38-SEL4-X64-BUILD-SCOPE.md#reproduction), QEMU 10.0.13, SeaBIOS 1.16.3, GRUB 2.12 and genisoimage 1.1.11. Unpack the pinned archives in the [package manifest](SEL4-X64-BOOT-QUALIFICATION-01/packages.json) into separate boot-tool, emulator and emulator-dependency directories. The [runner](SEL4-X64-BOOT-QUALIFICATION-01/check.py) checks the previous build at LLMLang revision `3d92834d2f0a9d4a75472a490c7999851c0e265f`, rebuilds all three images and records guest observations. The [stable receipt](SEL4-X64-BOOT-QUALIFICATION-01/evidence.json) preserves tool and loader identities, both exact prior image hashes and the loaded diagnostic segment fingerprints. The diagnostic whole-file ELF hashes differ across fresh build directories. Its load comparison clears only the ELF section-table location and size/count/index metadata in the header before hashing the segments. The [raw snapshots](SEL4-X64-BOOT-QUALIFICATION-01/raw-observation.json) retain both exact diagnostic ELF hashes, complete diagnostic serial output and the QEMU register responses. The two seeds reproduce the stable receipt. The exact sampled instruction within the loop may vary.

```sh
study=research/runtime-and-systems/RT-38/SEL4-X64-BOOT-QUALIFICATION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$SEL4_ARCHIVE" "$SEL4_TREE" \
    "$BUILD_TOOLS" "$BOOT_TOOLS" "$QEMU_TOOLS" "$QEMU_DEPENDENCIES" \
    --raw "$out/raw-$seed.json" > "$out/boot-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/boot-$seed.json" || exit 1
done
```

The diagram was checked against the loader and guest observations. Hosted rendering was outside local validation.
