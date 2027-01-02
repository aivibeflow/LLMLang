# PC99 long-mode activation and higher-half entry

**Registry study** `x64-m1-machine-model` · criterion c3 · `RT38-PC99-LONG-MODE-01`\
**Related criterion** `x64-m3-binary-refinement/c3`\
**Baseline** LLMLang `341e984f3976185cbcd00f98bedc462025aeb7d9` · seL4 17.0.0 `62e345c240a15671484530b4e6e069ce266c28d7`\
**Updated** 2026-12-20

## Question and boundary

The [physical loader experiment](../RT-38-SEL4-X64-LOADER-MATERIAL.md) checked bytes at the pre-paging handoff, and the [later PC99 page walk](../RT-38-SEL4-X64-PC99-PAGE-WALK.md) checked a ring-three mapping. This experiment asks whether the exact boot assembly connects those kinds of observations through the expected early mode changes and one concrete higher-half instruction execution. The higher half is the sign-extended upper canonical virtual-address range. The same two stock upstream PC99 images and the inert Multiboot2 module run on single-core Bochs.

The [protocol](protocol.json) fixed the mode bits, linked instruction checkpoints, and agreement between a raw physical page walk, observed physical address and ELF load header. The [retirement protocol](retirement-protocol.json) preregistered a final single-step discriminator after the first-entry observation. The audit now checks the register effect of the first higher-half instruction as well as its entry bytes.

## Method and results

The runner verifies the pinned source archive and Git tree, assembly blobs, unchanged ELF and boot media identities. It verifies that the expected `WRMSR` and CR0 write are file-backed linked instructions. It decodes the far jump's selector and destination and the 64-bit trampoline's indirect target from the ELF. The debugger takes single steps at the mode changes and at the first higher-half instruction, reads the actual mode registers and segment cache, and captures five physical page-table words and 16 bytes at the target frame. The debugger uses breakpoints and read-only memory commands throughout.

| Boundary | State observed on both images | Independent result |
| --- | --- | --- |
| `WRMSR` at `0x1003de` | CR3 is `0x107000`, the linked bootstrap PML4. CR4.PAE is set. EFER changes from `0` to `0x100`; paging and EFER.LMA are clear. | The recorded address and data registers identify the IA32_EFER write and value. |
| CR0 write at `0x1003e8` | CR0 changes from `0x60000011` to `0xe0000011`; EFER changes from `0x100` to `0x500`. CS stays selector `0x10` with its long bit clear. | The emerging IA-32e compatibility mode has paging and long mode active, while the existing code segment still selects 32-bit execution. |
| Far jump at `0x100436` | CPU resumes at identity-mapped `0x10043d` with CS `0x8` and CS.L set. | Decoded far-jump bytes `ea3d0410000800` select the observed address and segment. The resulting code is now in the 64-bit submode. |
| First higher-half instruction at `0xffffffff8010846f` | Monitor physical PC `0x10846f`; physical 16-byte window equals the ELF bytes at file offset `0x46f`. | An independent 4-level walk ending in a 2 MiB page reaches the same physical PC. The `PT_LOAD` conversion from linked virtual address agrees. |
| One step at higher-half entry | New RIP is `0xffffffff80108476`; RAX becomes `0xffffffff80000000`. CR0, CR3, CR4, EFER and CS cache remain stable. | Opcode bytes `48c7c000000080` encode a seven-byte move with signed immediate `0x80000000`, matching the destination value and fall-through. |

LME is the long-mode enable bit. LMA reports whether long mode is active. CS.L selects 64-bit code within active long mode. PAE selects the required paging structure format. The page-map check uses each VA's PML4 and PDPT index, then the large-page directory leaf and offset. Both aliases reach the same physical leaf at the bottom of the low physical region. The checked values in the table and diagram are discrete register and address observations, with no timing comparison.

```mermaid
flowchart LR
    A["Linked WRMSR · LME 1 · LMA 0"] --> B["Linked CR0 write · PG 1 · LMA 1 · CS.L 0"]
    B --> C["Far jump · CS 0x8 · CS.L 1"]
    C --> D["Identity trampoline · VA = PA 0x10043d"]
    D --> E["Higher-half entry · VA 0xffffffff8010846f"]
    E --> F["Raw page walk and ELF load resolve PA 0x10846f"]
    F --> G["One step · next RIP ends 8476 · RAX holds kernel base"]
```

The arrows follow the recorded checkpoints. The byte comparison also checks the other nine bytes read from the target interval around the first seven-byte instruction. The [independent decoder](audit.py) rejects premature LMA, premature CS.L, a missing high PML4 entry, a shifted large-page frame and an incorrect first-instruction result. All five are offline evidence mutations on both profiles. No live fault was induced.

## Applicability and remaining requirements

This exact ELF witness distinguishes enable, activation and code-segment selection. A model that conflates LME, LMA and CS.L could match the final user trace while mishandling an intermediate instruction. It is also a concrete adapter case between the earlier physical load premise and the first higher-half instruction, with inputs defined by actual loaded bytes and the bootstrap translation state.

To advance X64-M1, import the control registers, CS descriptor and five paging words into a selected system-view model, bind each linked instruction and repeat the three transitions and first retirement. The [candidate-model audit](../RT-38-X64-MODEL-SOURCE-SCOPE.md) establishes source availability for ACL2 X86ISA and related Sail material. Executable system-view qualification and a closed reachable-set inventory remain separate work. X64-M3 still needs checked linking and translation for the LLMLang artifact, plus composition of the loader, upstream, machine, ABI and assembly results. This witness is restricted to the pinned Bochs startup and exact upper alias. Alternate entries, other paging forms, invalidation effects, complete boot and physical hardware remain open.

The [upstream refinement baseline](../RT-38-SEL4-X64-UPSTREAM-BASELINE.md#replay-availability) records the separate Isabelle blocker. Its pinned image has 2,565,024,636 compressed bytes, and the attempted pull exhausted the available storage. Previously checked RISCV64 design sessions use a different target. Neither this boot experiment nor the prior list-mode preflight supplies a checked X64 session.

## Reproduction and quality review

Both fresh two-image replays produced byte-identical normalized traces with SHA-256 `d05b9b2bd6a22484db0ef27226d5f2bc3235707850e413546a4795fad03f345f`.

Use the pinned archive, Git tree, exact existing ELF files, GRUB tools and Bochs runtime from the [previous Bochs reproduction](../RT-38-SEL4-X64-BOCHS-BOOT.md#reproduction). The runner uses CPython 3.12.14 and GNU binutils 2.44. The debugger trace records the exact Bochs registers, sampled PCs and physical words after normalizing the printed `Next at t` label. Package hashes, raw data and the audit summary are in the [raw receipt](raw-observation.json) and [verdict](evidence.json).

```sh
cd research/runtime-and-systems/RT-38/PC99-LONG-MODE-01
PYTHONHASHSEED=37 python3 -B check.py sel4.tar.gz tree.json images grub-tools bochs-tools --raw /tmp/long-mode-37.json
PYTHONHASHSEED=91 python3 -B check.py sel4.tar.gz tree.json images grub-tools bochs-tools --raw /tmp/long-mode-91.json
python3 -B audit.py /tmp/long-mode-37.json --compare /tmp/long-mode-91.json
```

| Quality gate | Result for these observations |
| --- | --- |
| Q1 · Traceability | Pass. The protocols, source hashes, original binaries, media, tools and observed addresses are pinned. |
| Q2 · Inspectable method | Pass. The runner reconstructs linked sites; the independent decoder consumes raw registers and physical words and computes the aliases and first effect. The live data all come from one emulator. |
| Q3 · Claim classification | Pass. Evidence establishes sampled linked and executed states under Bochs. System-view qualification, physical results and binary theorems remain open. |
| Q4 · Falsifiers | Pass. The linked transition sequence and two independent address origins are checked, and the five offline mutations are refused per image. |
| Q5 · Decision boundary | Pass. Both related c3 rows remain open under proposed [ADR-084](../../../../draft/adr/084-sel4-x64-end-to-end-verification.md). |
