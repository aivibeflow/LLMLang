# RT-38 kernel image material at ordinary PC99 Yield dispatch

- Study `x64-m3-binary-refinement/c3`, experiment `RT38-PC99-RUNTIME-IMAGE-01`
- LLMLang baseline `8b162e7541b5c85ab3c05909d80cb536e8c660c5`, preregistration `2924a906438ddf6ecdae9f72b95e556ad74c1cb6`
- Exact seL4 17.0.0 revision `62e345c240a15671484530b4e6e069ce266c28d7`
- Updated 2026-12-20

The [GRUB handoff study](../RT-38-SEL4-X64-LOADER-MATERIAL.md) checked every
byte in the three initial physical load intervals, and the
[Yield replay](../RT-38-SEL4-X64-YIELD-DISPATCH.md) sampled linked control-flow
sites after kernel startup. This experiment connects those phases for the
full file-backed kernel text and read-only data sections. It asks whether
every byte in those sections and every intersecting mapped subpage still
correspond to the exact loaded ELF during the ordinary linked C syscall
dispatcher. The [root-task materialization study](../PC99-ROOT-ELF-01/REPORT.md)
covers the earlier and separate user ELF staging and relocation operation.

## Observation and independent expectation

The [preregistered protocol](protocol.json) uses the exact two stock kernel
ELFs, the existing padded Yield fixture and the same GRUB and Bochs tools.
The runner reconstructs the section bounds from ELF64 metadata and checks
them against GNU `readelf`. It resolves the `handleSyscall` symbol from the
exact ELF and binds the runtime breakpoint to the preceding Yield report.
At the known dispatcher it reads both full virtual sections while the
emulator is paused. For every intersecting 4 KiB virtual subpage it also
captures the Bochs `page` result and separate physical page-table words.
Execution then continues to the prior user continuation with the same
ring-three state and marker as the archived dispatcher replay.

```mermaid
flowchart LR
  E["Exact ELF section and program headers"] --> O["Expected .text/.rodata bytes and physical span"]
  H["Earlier GRUB physical file-prefix receipt"] --> O
  Y["Ordinary Yield reaches linked C dispatcher"] --> V["Read whole virtual sections"]
  Y --> T["Read physical table words and Bochs page output"]
  O --> A["Independent byte and mapping check"]
  V --> A
  T --> A
  Y --> U["Continue to ordinary user marker"]
```

The diagram separates file bytes, prior physical handoff and live
architectural observations. A breakpoint at the syscall entry alone
could show one valid opcode and miss a changed section elsewhere in the
image. This method checks the whole selected file-backed range. The read
commands do not modify guest memory or direct guest execution to any
altered location.

## Results

| Exact ELF profile | .text bytes | .rodata bytes | Total bytes, also the third GRUB load prefix | Distinct 4 KiB subpages |
| --- | ---: | ---: | ---: | ---: |
| Upstream default | 82,089 | 2,701 | 84,790 | 22 |
| Fastpath disabled | 82,057 | 2,701 | 84,758 | 22 |

The two sections are contiguous in each ELF. Their combined runtime digest
matches the previously observed physical file-prefix digest of the third
`PT_LOAD` in each image. The auditor compares every byte with the exact
ELF and independently checks that concatenating the runtime section dumps
reconstructs the earlier complete file prefix. The first and second
load segments and all memory-only tails remain outside this runtime
sample. Of the 22 subpages, 21 intersect text and two intersect read-only
data. One subpage is shared by both sections.

At the C dispatcher, the sampled kernel CR3 is `0xa1e000` with PCID 0.
The physical words at `0xa1eff8` and `0xa1dff0` decode as a PML4 link
to `0xa1d000` and a 1 GiB PDPT leaf, respectively. A PML4 is the top
level of the sampled four-level x86-64 page tables and the PDPT is the
next directory level. The two words are sufficient for the selected
addresses because the PDPT entry itself selects a large page. Its
virtual base is `0xffffffff80000000` and its physical base is zero.
The independent software walk agrees with the reported Bochs mapping and
with the ELF-derived physical address for each of the 22 4 KiB subpages.
The mapping is one large leaf, and only the measured section bytes were
compared. After return, the user checkpoint has CR3 `0xf001001`, PCID 1.
The experiment does not walk the kernel section addresses under that root.

## Independent checks and remaining scope

The [auditor](audit.py) decodes the two physical words from their printed
addressed lanes, performs the translation independently of the Bochs
`page` result, and checks exact material and control-flow identities. It
rejects six mutations per profile covering changes to either section,
another validly aligned large backing frame, an altered monitor frame, a
user-stage substitution and transfer from the other profile. The
[raw receipt](raw-observation.json) stores exact virtual dumps using
zlib/Base64 along with all register, page and physical-word monitor text.
The [derived evidence](evidence.json) contains the reconstructed counts and
digests. The two runs under seeds 37 and 91 produce identical normalized
raw digest `d2dd10a28fd94dd4f791685921170fc9f638c022c4076bc48a231d971b71c117`.
The table and diagram describe discrete material and mapping evidence.

The selected byte relation can carry the initial file-backed material
premise through one later ordinary kernel observation. It leaves the
history between checkpoints and all other live state open. Executing
both text bytes and loading mutable kernel objects would require
separate transition and memory relations. The emulator and debugger,
firmware, GRUB, exact kernel toolchain inputs and ELF interpretation are
part of the evidence trust boundary. The observation establishes no
general compiler correspondence or property of physical PC99 hardware.
A next concrete step for X64-M3 is to require an independently checked
transition and load relation over the matching LLMLang artifact's
exact material and machine states. The proposed
[ADR-084](../../../../draft/adr/084-sel4-x64-end-to-end-verification.md)
and criterion c3 remain open.

## Reproduction

Use the exact ELF images, GRUB tools and Bochs installation from the
[original Yield replay](../RT-38-SEL4-X64-BOCHS-YIELD.md#reproduction).
The runner also uses the local Python `pexpect` observer. Run the
following commands from this directory.

```sh
PYTHONHASHSEED=37 python3 -B check.py "$images" "$grub_tools" "$bochs_tools" --raw seed37.json
PYTHONHASHSEED=91 python3 -B check.py "$images" "$grub_tools" "$bochs_tools" --raw seed91.json
python3 -B audit.py "$images" seed37.json --compare seed91.json > replay.json
cmp evidence.json replay.json
```
