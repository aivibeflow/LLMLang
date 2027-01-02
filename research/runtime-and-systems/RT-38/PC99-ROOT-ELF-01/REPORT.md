# PC99 initial task ELF materialization

**Registry study** `x64-m3-binary-refinement` · criterion c3 · `RT38-PC99-ROOT-ELF-01`\
**Status** Exact hosted evidence for one ordinary root image, with c3 open\
**Baseline** LLMLang `341e984f3976185cbcd00f98bedc462025aeb7d9` · seL4 17.0.0 `62e345c240a15671484530b4e6e069ce266c28d7`\
**Updated** 2026-12-20

## Question and scope

Does the exact stock seL4 kernel materialize a sparse root-task ELF as its file-backed prefixes and zero-filled regions, relocate it, and expose the same image at initial user entry? The [GRUB loader experiment](../RT-38-SEL4-X64-LOADER-MATERIAL.md) checked the loaded **kernel** before the kernel executes. The [user page-walk experiment](../RT-38-SEL4-X64-PC99-PAGE-WALK.md) checked the single small code payload of a different fixture. This experiment checks the kernel's own ordinary loader for the initial user task, tracing the same bytes from the input ELF through staging, relocation and live mapping.

The [preregistered protocol](protocol.json) uses both exact PC99 kernel ELFs, an ordinary single-core Bochs boot and a freestanding root task with two well-formed load segments. The [fixture](probe.S) reads one initialized data word and the first and last BSS words into registers before it reaches an inert loop. BSS is the region occupying memory without file-backed initializer bytes. The [link script](probe.ld) places code at `0x400000` and writable data at `0x402000`; the BSS tail extends across multiple pages. The module is padded to 12 MiB for the existing loader fixture. ELF segment bounds come from program headers, independent of the module padding.

## Completion criteria and evidence

| Test under c3 | Result on both exact PC99 ELFs | Falsifying outcome and independent check |
| --- | --- | --- |
| Exact input bytes and zero staging | The compact module at `0xa21000` matched the independently extracted ELF. All 20,480 bytes of staging at `0x1621000` were zero immediately before the linked `elf_load` call. | Stale module digest, wrong linked call or any nonzero byte in the staging capture. [Raw stage records](raw-observation.json) |
| Segment copy and relocation | The loader put 67 file-backed bytes in the two regions. Every other byte across all five pages matched the expected zero projection. After the separate contiguous relocation, the whole image matched at `0xa21000`. | A byte differs from the direct program-header projection, or runtime relocation registers disagree with the independently derived physical bounds. [Audit](audit.py) |
| Initial user mapping and ordinary read | The monitor reported five consecutive mappings from `0x400000` to physical frames starting at `0xa21000`. The complete user span matched the relocated span before its first instruction. The fixture read `0x0123456789abcdef` and two zero BSS boundary words, then set its marker. | A different page assignment, byte, privilege boundary, or marker. [Result](evidence.json) |

```mermaid
flowchart LR
    M["Compact root module · PA 0xa21000 at loader call"] --> Z["Disjoint zero staging · PA 0x1621000"]
    Z --> S["elf_load copies both file-backed prefixes"]
    S --> R["Linked boot loop relocates complete 5-page span"]
    R --> F["Final backing · reuses PA 0xa21000"]
    F --> U["User mapping · VA 0x400000 through 0x404fff"]
    U --> X["Ring-three reads · initialized data and BSS edges"]
```

The diagram follows the observed byte relationships, including reuse of the old module area only after the separate image is staged. The [runner](check.py) binds the exact call, return and relocation exit to file-backed kernel instructions. The staged source is above the original padded module. The relocation source and destination are disjoint. The kernel image end from its linked symbol, after applying the kernel offset, agrees with the page-rounded end computed separately from its load headers. The observed relocation destination at that boundary reuses the module's original address in this fixture.

| Image class | Bytes per image | How the audit determines origin |
| --- | ---: | --- |
| File-backed code and data | 67 | 35 bytes from the first load segment and 32 from the second |
| Intersegment gap | 8,157 | Uncovered virtual addresses between the two segments |
| BSS | 8,224 | Memory extent of the second segment beyond its file extent |
| Page-rounded tail | 4,032 | Final page remainder beyond the second segment |
| **Whole mapped span** | **20,480** | Five 4 KiB pages |

The table describes the partition of one exact image. The [chart generator](chart.py) uses the same audited program headers to draw the byte ranges and page boundaries. The compact ELF is 8,952 bytes. The occupied file prefixes account for 67 of those bytes because the ELF also contains headers, alignment and section tables. The code, initialized data, gap and tails are checked over their full extents. The source confirms that the loader clears its destination before copying prefixes. The zero snapshots establish the contents at the measured boundaries.

The decoder reconstructs the expected image from the ELF64 program headers recovered at the actual loader call. It compares the file inputs with media identities and the loaded layout with GNU readelf. It also compares each monitor page mapping with the physical relocation range and the exact user registers. Changing a gap byte, a file-backed byte, a BSS byte or a page assignment causes the decoder to refuse the modified receipt in each profile. None of the altered records is executed.

## Reproduction and decision boundary

Use the exact source archive, Git tree, original two kernel ELF files and extracted media and Bochs tools from the [prior Bochs replay](../RT-38-SEL4-X64-BOCHS-BOOT.md#reproduction). GNU binutils 2.44 builds the fixture and CPython 3.12.14 drives and audits the replay. Relative paths below refer to those pinned inputs.

```sh
cd research/runtime-and-systems/RT-38/PC99-ROOT-ELF-01
PYTHONHASHSEED=37 python3 -B check.py sel4.tar.gz tree.json images grub-tools bochs-tools --raw /tmp/root-elf-37.json
PYTHONHASHSEED=91 python3 -B check.py sel4.tar.gz tree.json images grub-tools bochs-tools --raw /tmp/root-elf-91.json
python3 -B audit.py /tmp/root-elf-37.json --compare /tmp/root-elf-91.json
python3 -B chart.py /tmp/root-elf-37.json /tmp/root-elf-layout.svg
```

The archived receipts retain debugger registers and page mappings, exact payload and ROM/tool hashes, and every requested memory byte as compressed Base64 with length and digest. Replay comparison excludes the serialized ISO's packaging timestamp by excluding that whole-image digest. It still checks exact extracted module/kernel, GRUB core, linked sites and all substantive readouts. The decoder is independent of the observation script and uses the same Bochs evidence. The page evidence comes from the Bochs monitor.

This result supplies a concrete artifact relation for the ordinary initial-task loader path. Full X64-M3 requires a checked corresponding LLMLang artifact, admitted ELF/input semantics, linked and loaded bindings for all reached code, boot and privilege boundaries and their compatibility with the upstream and machine proofs. Cases involving different image layouts, ELF segment flags, exceptional paths and physical PC99 remain beyond this observation. The open criterion and proposed [ADR-084](../../../../draft/adr/084-sel4-x64-end-to-end-verification.md) retain their current scope.

| Quality gate | Result for the bounded study |
| --- | --- |
| Q1 · Traceability | Pass. Protocol, upstream blobs, fixture, exact ELF identities and raw evidence are linked. |
| Q2 · Inspectable method | Pass. GNU binutils checks the file layout; a separate decoder reconstructs the image from raw program-header bytes and tests the observed mappings. |
| Q3 · Claim classification | Pass. Full-span equivalence concerns the observed fixture and phases. Write histories, other inputs and general correspondence remain outside the result. |
| Q4 · Falsifiers | Pass. The four independent offline mismatches were rejected for both profiles. |
| Q5 · Decision boundary | Pass. The evidence provides a concrete load-and-relocation witness and leaves c3 open. |
