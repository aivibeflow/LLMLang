# RT-33: decode the optimized F80 sign-copy subject

- **Criterion:** `optimization-preservation/c2` remains **open**.
- **Experiment:** `F80-OPTIMIZED-BYTE-DECODER-01`.
- **Main baseline:** `153976c60f209f761da543f3a8b7e3e3760287f9`.
- **Prior evidence:** [F80 ordinary correspondence](../RT-33-F80-COPYSIGN-CORRESPONDENCE.md), [RT-13 production checked addition](../../../compiler-and-translation/RT-13/RT-13-PRODUCTION-CHECKED-ADD.md), [RT-13 ordered-effect slices](../../../compiler-and-translation/RT-13/RT-13-PRODUCTION-READ-OCCURRENCE-SLICES.md), [T41 hosted replay](../../../language-design/RT-01/RT-01-T41-HOSTED-REPLAY.md).
- **Prospective protocol:** [protocol.json](protocol.json) at `a8de88d4db20ef20279ba22b468ab32f25b1577d`; [exact executable decoder registered](decode.py) at `4e103ee8acfaf8338377a5651b152b94e0860e07`. Both were read back on the published branch before execution.
- **Evidence class:** Fresh local, finite independent byte interpretation of an archived linked-O3 symbol projection. No new native or hosted run, compiler proof, or adoption decision.

## Question and why this path

Does the selected sign-copy symbol's encoding enforce the same current source property that the ordinary verification route checks, or does that inference depend on a hand-translated mnemonic table? A raw F80 carrier retains an 80-bit representation: sign, exponent and significand. Both zeros compare equal as numbers but have different bits. The donor sign must survive optimization even when the magnitude is zero. This is a direct observable boundary for LLMLang's strict floating semantics.

The prior ordinary study already exercised exact authoring, two semantic mutant refusals, positive commit, O0/O3 native comparison and an abstract Lean word-level proof. Repeating its maintained numeric comparator would not resolve what the O3 instructions mean. This follow-up decodes the selected optimized bytes to operands and flags rather than assuming the text printed by a disassembler. It checks a copied byte-only sign-loss control under both bitwise and deliberately weaker numeric-zero observation. It does not execute altered artifact bytes, patch anything, or publish faulty source.

```mermaid
flowchart LR
    S["Archived ordinary source and stored SPG identity"] --> A["Archived O3 artifact/export receipt"]
    A --> B["72-byte symbol projection; two agreed seeds"]
    B --> D["Restricted decoder and explicit ABI model"]
    D --> O["Result bytes, reads, stores and return pointer"]
    W["Independent source-visible word rule"] --> O
    X["Data-only changed donor sign mask"] --> D
    H["T41 hosted archive; different program"] -. no transfer .-> B
```

The solid arrows denote equality or association checks carried out at the identified boundary, not a universal proof of upstream compiler transformations. The dotted arrow marks absent hosted evidence for this exact subject.

## Exact correspondence

The [raw receipt](observations.json) binds both archived publication snapshots, the selected implementation ID, stored body digest, export name, artifact and linked reader digests, instruction projection digest and observed result stream. It checks the actual originally authored body against the stored body and the exported implementation identity before interpreting the bytes. The archived artifact and linked reader digests are retained provenance, not newly verified binaries: the setup retains the instruction projection and stream, not the full linked reader needed to map its executable segment again. The original disassembler is trusted as the source of that projection. Its mnemonic text is not an input to this interpreter; replacing it with unrelated prose leaves exactly the same decoded operations.

At the selected main revision, **all 12 pinned ordinary source, verifier, test and workflow inputs** match the prior protocol digests. An [independent audit](audit.py) also found no changes in maintained server/library code, server build/test files or workflows between the selected main and archived #1090 head `b617cd30bd2c407cb17679585d8855d7b9f540eb`. This scoped source-applicability result does not claim that a fresh build would preserve the compiled bytes or that all other dependencies are unchanged.

The byte reader uses opcode, prefix, register and addressing encodings to build 19 straight-line operations. The modeled x86-64 ABI starts with result, magnitude and donor pointers in RDI, RSI and RDX; the three ten-byte ranges are aligned and disjoint. It uses 32-bit zero extension and preservation of upper bits for the admitted byte/word operations, per the [AMD64 general-purpose instruction reference](https://docs.amd.com/v/u/en-US/24594_3.37); the [Intel instruction reference](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html) specifies the relevant conditional moves and flags. On each finite case the interpreter checks two header reads, one magnitude payload read, a payload store and header store to the result, and the result pointer in RAX at return. The register-transfer and flag operations are checked on the admitted cases, not formally proved against a full ISA definition. The interpreter's untaken 32-bit conditional move leaves the destination's high 32 bits unchanged; the [Intel SDM, Vol. 2A, CMOVcc Operation](https://cdrdv2-public.intel.com/874240/325462-090-sdm-vol-1-2abcd-3abcd-4.pdf#page=859) specifies that an untaken 32-bit CMOVcc clears them in IA-32e mode. At this exact instruction, the preceding 32-bit write to EDX has already cleared those bits, and the result store uses only DX. The simplification does not affect the reported exact-span observations and is not a generic CMOV semantics claim.

## Controls and results

Two local runs on CPython 3.12.16 under hash seeds 37 and 91 produced byte-identical output, SHA-256 `f59b98b19111b8808ec55445683399d0bd93cdd92088c66658e52323439b744a`. Each compared all four ordered signed-zero pairs against a separately stated bit formula and the matching four rows of each retained native O3 stream. The positive byte interpretation also matched the raw word oracle on the matched 131,072-case grid; the four zero cases are part of that grid, not additional cases.

| Checked policy | Original mismatches | Sign-loss mismatches on zero pairs | Sign-loss mismatches on full grid |
|---|---:|---:|---:|
| Preserve all F80 bits | 0 / 131,072 | 2 / 4 | 65,536 / 131,072 |
| Ignore only zero's sign | 0 / 131,072 | 0 / 4 | 65,534 / 131,072 |

The earliest zero witness is positive magnitude zero with negative donor zero. The original returns negative zero; the altered bytes return positive zero. The other witness has negative magnitude zero and negative donor zero. In the grid every negative donor flips the expected sign relative to the fault; weak equality ignores this in exactly the two zero cases. The copied projection with an unsupported return-byte replacement was refused during decoding, before any output could count as valid. These are local interpreter/data controls. The two original ordinary source mutant refusals and four native builds belong to the earlier report. The [separate audit receipt](audit.json) recomputes all four zero witnesses and the grid rejection counts without importing the interpreter, corroborates encoded instruction widths using archived byte chunks, and checks three workflow scopes.

## What would close the actual gap

| Existing route | What it independently checks | Why the c2 bridge is not closed |
|---|---|---|
| Required server numeric job | Maintained ordinary reference and faulty body behavior, reported by the earlier F80 study. | Source verification/publication is not a proof about the optimized linked reader; this byte interpreter is not in that job. |
| RT-13 optimization replay | Earlier graph/optimization research ledgers. | Different subjects; neither this F80 path nor the newer RT-13 linked effect slice runs there. |
| T41 hosted proof replay | Retained T41 checked-array-sum binaries, archived cases, generated lemma data and Lean proof receipt. | The hosted job does not rebuild the compiler or load those binaries; the T41 reports explicitly leave source/graph-to-loaded correspondence and some runtime semantics open even for T41 itself. No implication for this F80 artifact. |
| This local experiment | Exact scoped source pins, archived identity, restricted byte interpretation, signed-zero field effects and policy controls. | Input bytes still come from the archived capture rather than a separately mapped and loaded current ELF. Decoder, ABI assignment and source extraction are trusted; existing Lean word facts do not prove the concrete machine instruction relation used here. |

A bounded useful next test, subject to separate CI authorization, is to preserve a clean maintained numeric build's exact graph/arguments, link input and full linked image for this export, independently map executable bytes and bind the caller's actual register/return and memory layout, and check a proof whose terms derive from those exact bytes rather than a manually restated instruction trace. Feed a distinct sign-loss control and hosted receipt through that same route, including explicit trust in any source/IR extraction and loader assumptions. Keep any remaining step conditional, not a whole LLVM correctness claim. This requires no per-ELF prerequisite or change to the deferred compiler/Sail roadmap.

## Reproduction

From a clean checkout of this study branch, make sure both exact Git revisions named above are available for the offline pin comparison (a shallow checkout may need the comparison object fetched). Use CPython 3.12.16, with no compiler or proof assistant needed for these local finite checks:

```sh
d=research/formal-verification/RT-33/F80-OPTIMIZED-BYTE-DECODER-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed timeout 90 python3 -B "$d/decode.py" --repo . \
    --protocol "$d/protocol.json" > "$out/$seed.json"
  cmp "$d/observations.json" "$out/$seed.json"
done
python3 -B "$d/audit.py" --repo . "$out/37.json" | cmp "$d/audit.json" -
```
