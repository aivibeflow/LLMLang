# RT-38 stock PC99 descriptor loads and the installed IDT

**Study** `x64-m1-machine-model/c3`, experiment
`RT38-PC99-DESCRIPTOR-LOADS-01`
**Baseline** LLMLang `ad8b3581c1f4bf499921d878af320ab6bb0d26ca`, seL4 17.0.0
`62e345c240a15671484530b4e6e069ce266c28d7`
**Protocol** `a8a01b3535c34a1607d44fc35f183199bf47689a`, source pin
amendment `2917350c`
**Updated** 2026-12-20

The [M1 census](../PC99-M1-TRANSITION-CENSUS-01/REPORT.md) found four linked
64-bit descriptor sites per stock image. The [TSS and IST experiment](../PC99-TSS-IST-01/REPORT.md)
observed LTR, a live GDT and one sampled timer gate. This experiment observes
the three remaining instructions, LGDT, LIDT and LLDT, and checks the complete
installed IDT against the exact linked stubs. It contributes bounded
executable evidence for proposed [ADR-084](../../../../draft/adr/084-sel4-x64-end-to-end-verification.md).
Criterion c3 remains open.

## Mechanism and observations

The Global Descriptor Table (GDT) supplies segment and system descriptors.
The Interrupt Descriptor Table (IDT) maps vector numbers to handler gates.
LGDT and LIDT each read a ten-byte memory operand giving a 16-bit byte
limit and a 64-bit linear base. LLDT loads a selector for the local
descriptor table. seL4 passes the null selector during this PC99 boot.

```mermaid
flowchart LR
  S["Pinned init_dtrs source and linked instructions"] --> G["LGDT reads the GDT pseudo-descriptor"]
  G --> I["LIDT reuses operand storage for the IDT"]
  I --> D["Read live 4 KiB IDT and check 256 entries against exact linked stubs"]
  D --> L["LLDT with DI = 0 invalidates the cached LDT"]
  L --> U["Ordinary boot continues to user marker"]
```

The sequence shows the three sampled instructions and the read-only table
inspection. No vector was deliberately delivered. The operand pointer
for LGDT and LIDT is the same `0xffffffff80a1f000`; it holds different
contents at the two issue points. The IDT dump address comes from the
pinned prior TSS trace and is accepted only if it matches both the newly
observed LIDT operand and IDTR. The initial hypothesis allowed LLDT to
begin with an already invalid local descriptor cache. The actual ordinary
state exposed a discriminating change, without setting up a guest fixture
or modifying any target state.

| Exact linked PC and opcode | Before | After one instruction |
| --- | --- | --- |
| LGDT `0xffffffff80801dc4`, `0f0117` | GDTR base `0x100450`, limit `0x17` | Base `0xffffffff80818930`, limit `0x47`; nine 8-byte entries |
| LIDT `0xffffffff80801dda`, `0f011f` | IDTR base and limit both zero | Base `0xffffffff80818978`, limit `0xfff`; 256 16-byte entries |
| LLDT `0xffffffff80801dde`, `0f00d7` | DI and visible selector both zero; Bochs reports cached `valid=1` | Selector stays zero and cached `valid=0` |

The same result holds for the default and fastpath-disabled images.
All three successors are at the linked PC plus three bytes. The two
other descriptor registers stay unchanged at each individual step.
Both boots reach the prior ring-three marker with the resulting register
state. Cache validity here is a Bochs debugger field, distinct from a
source-level descriptor bit.

The independent decoder checks all 256 live gates per image, 512
profile/slot comparisons per replay. Each handler address agrees with its
own file-backed ELF symbol. All are present type-14 interrupt gates with
ring-zero selector `0x8`, IST index 1 and zero reserved bits. The source
threshold for this single-core configuration gives 157 DPL-zero gates
and 99 DPL-three gates, including the software-break vector in the latter
class. DPL is the gate's descriptor privilege level field. An inspected
field does not establish delivery behavior. The two tables have identical
SHA-256 `77cac2d44db616dc7a8e55804dd2f66c4559939c6d7cd37771d3e708a03e7ce6`.

## Independent checks and limits

The runner verifies all selected upstream Git blobs against the pinned
archive and Git tree. It locates the operations and destinations through
GNU disassembly, symbol enumeration and direct ELF load-byte extraction.
The [auditor](audit.py) independently decodes the raw pseudo-descriptors
and table words, compares before/after states and optionally reconstructs
the linked facts from the original images. Its nine offline mutations per
image alter an operand, final register, LDTR state, handler, IST, present
bit, privilege level, gate type or reserved field. They are all refused.
The alternative of observing only final register values cannot show
whether each linked instruction actually performed the state change.

The two fresh replays are byte-identical after normalizing debugger
`Next at t` lines. The [raw receipt](raw-observation.json) has digest
`8c8429b75ddbb2599fce02adfdea9413d52408afd17260079b067af99c0760dc`.
The [derived evidence](evidence.json) reconstructs the discrete values and
counts in the table. These do not need a performance chart.

The added three addresses close three previously unsampled descriptor
PCs in the fixed census denominator. A selected system-view model still
needs to reproduce these operations, qualify descriptor fault and
privilege checks, cover non-null selectors where reachable, and prove
or explicitly exclude the remaining instructions and transitions.
The test uses one emulator, one ordinary startup family and no alternate
gate delivery. The tool and observation dependencies include the exact
ELFs, upstream source acquisition, GRUB, Bochs, the debugger and
the read-only inspector.

## Reproduction

Use the pinned archive, tree, ELF images and tools from the
[original boot setup](../RT-38-SEL4-X64-BOCHS-BOOT.md#reproduction).
Run from this directory with those input paths.

```sh
PYTHONHASHSEED=37 python3 -B check.py "$archive" "$tree" "$images" "$grub_tools" "$bochs_tools" --raw seed37.json
PYTHONHASHSEED=91 python3 -B check.py "$archive" "$tree" "$images" "$grub_tools" "$bochs_tools" --raw seed91.json
python3 -B audit.py seed37.json --images "$images" --compare seed91.json
python3 -B audit.py raw-observation.json
```
