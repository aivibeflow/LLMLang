# F80 sign-copy source, solver and linked artifact correspondence

- **Registry studies** `backend-claim-correspondence/c3` and `optimization-preservation/c2`.
- **Experiment** `F80-COPYSIGN-CORRESPONDENCE-01`.
- **Baseline** `63332860529c76b2b61fd88a741570d5d066aea8`.
- **Preregistration** `c02355bd` and `6977cf7e`. [Ordinary protocol](F80-COPYSIGN-CORRESPONDENCE-01/protocol.json) · [Linked-code protocol](F80-COPYSIGN-CORRESPONDENCE-01/loaded-scope.json)
- **Evidence** Ordinary exact source and contract roles, captured solver inputs, independent raw-word observations and a linked O3 word-level proof.
- **Decision status** Exploratory. The route-wide and hosted criteria remain open.

## Objective and earlier evidence

The maintained [numeric fixture](../../../draft/build/server/tests/f80_copysign_target.py)
checks that the current F80 body copies the donor sign and retains
the magnitude's exponent and significand. The
[historical archive test](../../../draft/build/server/tests/f80_copysign_archive.py)
checks migrated F80 bindings and builds their exact source.
The [migration matrix](RT-33-VCG-MANAGED-CI-COVERAGE.md)
identifies the current numeric fixture in the required job. The
current experiment connects that fixture's ordinary proof and
publication to its own native artifacts. It checks an x87-format
word operation over the Rust ABI, independent of the earlier
[F16 widening](RT-33-F16-ZERO-CLAIM-BOUNDARY.md) and
[F32 verifier reuse](RT-33-F32-VERIFIER-CATALOG-RESTART.md) routes.

A native F80 word holds one 16-bit sign/exponent field and
one 64-bit significand. The significand's top bit is explicit.
On canonical inputs it is zero exactly when the unsigned
exponent is zero. The ordinary verifier uses 79 compact bits.
It reconstructs the explicit integer bit from the exponent.
The native comparison preserves the 80-bit representation
throughout, including NaN payloads and signed zero. The
donor contributes only its sign. No test invokes x87 arithmetic
on a native floating value.

```mermaid
flowchart LR
    S["Exact stored F80 body and two contract roles"] --> Q["Ordinary Z3 requests"]
    Q --> C["Reference publication and mutation refusals"]
    C --> B["Selected O0 and O3 Rust ABI exports"]
    B --> N["Independent 80-bit output comparison"]
    B --> O["Exact linked O3 symbol bytes"]
    O --> M["Restricted instruction and ABI model"]
    S --> P["Canonical source word semantics"]
    M --> L["Lean equality"]
    P --> L
```

## Ordinary verification and independent solver replay

The [runner](F80-COPYSIGN-CORRESPONDENCE-01/check.py) invokes the
entire maintained ordinary fixture. The retired operation is
refused during authoring. The reference body conformance and
public refinement verify and publication succeeds. Both mutant
bodies are refused at ordinary commit while their public
refinement checks remain distinct. The raw receipts keep exact
source text, stored implementation, provided and public scope,
role IDs and observed counterexamples.

The real backend receives five checks for the reference
preview and ten during the joint mutant refusal in each
repeat. Successful reference commit sends no new captured
SMT request. All 15 checks replay through the exact pinned
Z3 executable. The two ordinary body conditions independently
grounded at eight canonical input pairs each, alongside the
reference body condition, give the following results.

| Captured body query | Satisfiable grounded violations / 8 | Ordinary result |
| --- | ---: | --- |
| Exact sign copy | 0 | Both roles verify and publication succeeds |
| Sign from magnitude instead of donor | 4 | Body rejected and publication refused |
| Low significand bit flipped | 8 | Body rejected and publication refused |

The four wrong-sign witnesses in the grounded set have
opposite magnitude and donor signs. Among the ordinary
countermodels, magnitude negative zero and donor positive zero
produce negative zero on the wrong-sign body. With both
inputs positive zero the wrong-significand body returns the
low-bit subnormal. The independent audit recomputes these
returned words from the authored mutations. It keeps the raw
ordinary requests apart from the detached witness assertions.
The requests and solver responses provide trusted solver
verdicts. Neither ordinary role carries an independently
checked certificate.

## Exact native word and linked O3 comparison

The Rust reader links the selected export from the exact
positive publication at O0 and O3. The pinned native runtime
declares the F80 carrier as a transparent ten-byte array.
The reader enters canonical byte words through that exact
representation and retrieves the same output bytes. It does
not use a C F80 ABI or a language-level floating conversion.

Each build tests 131,072 pairs covering every exponent, both
magnitude signs and both donor zero signs with a declared
canonical magnitude payload. An additional 400 ordered pairs
cross 20 signed category representatives including signed
zeros, subnormals, normals, infinities and two NaN payload
forms. Some targeted pairs overlap the grid. All 131,472
results per build agree with the independent word oracle,
for 525,888 compared outputs across the four builds. Exact
artifact and linked reader hashes vary across the two fresh
publication runs and are retained. The selected O3 machine
bytes and returned word streams agree across these runs.

The selected linked O3 symbol has 19 straight-line instructions
and 72 code bytes. The [archived symbol inspection](F80-COPYSIGN-CORRESPONDENCE-01/raw/37/instructions-O3.json)
contains the relative offsets and actual bytes. A restricted
manual decode uses a writable results pointer in RDI and
readable magnitude and donor pointers in RSI and RDX under
the observed Rust ABI. It loads the two-byte sign/exponent
fields at offset eight, zero-extends them, applies the
magnitude and donor masks, and loads the magnitude's low
eight bytes. The apparent 32-bit donor mask `0xffff8000`
selects only bit 15 because the donor load first zero-extends
the 16-bit field. The two `setcc` instructions inspect the
masked exponent and significand sign flag. Their XOR sets
the zero flag used by both conditional moves. The two moves
choose preserved words for the canonical case and the
runtime's fixed quiet NaN words for the other case. The
symbol stores the two result fields at offsets zero and eight.

The [Lean proof](F80-COPYSIGN-CORRESPONDENCE-01/LoadedCopysign.lean)
checks that the modeled word effects of the selected O3
operations equal the source mask and constructor rule. It
separately proves the canonical branch produces exactly the
source's sign-copy pair. The audit requires the complete
expected O3 byte sequence before associating this proof with
the symbol. Lean 4.34.0 reports only the ordinary axioms
listed in the receipt. The proof does not rely on the
native compiler for proof-term reflection.

| Criterion | Evidence added | Remaining scope |
| --- | --- | --- |
| c3 exact ordinary backend correspondence | Current stored F80 roles, exact queries, publication and separate genuine faults, linked to both tested native builds. | Other production routes and independently admitted solver certificates. |
| c2 optimization preservation | Exact selected O3 symbol and Lean proof of its modeled word effects, with matched native O0 and O3 checks and output-changing controls. | CI replay and an independently checked machine decoder, register/ABI binding and compiler correspondence. |

The trust boundary includes the pinned Toolchain, native
compiler and linker, exact export and reader linkage, memory
layout and register interpretation, GNU disassembler, and
the reviewed mapping from the matched instruction bytes to
Lean. O0 has finite observation and symbol retention.
The modeled O3 instruction effects do not verify the whole
Rust compiler, binary loader, or all machine states. The
retired or rejected subjects did not enter the build stage.
Successful builds carry `unchecked` artifact metadata.
No CI or production gate was changed.

## Reproduction

Use Linux x86-64, CPython 3.12.14, the pinned ordinary
server, Z3 4.13.3, rustc 1.85.1, GNU objdump 2.44 and
Lean 4.34.0. The [raw receipts and instruction streams](F80-COPYSIGN-CORRESPONDENCE-01/raw)
retain actual digests and native words. The
[independent audit](F80-COPYSIGN-CORRESPONDENCE-01/audit.py)
replays the queries, classifies the distinct scope of each
ordinary receipt, compares all words and checks the selected
Lean axioms and byte match. The
[stable summary](F80-COPYSIGN-CORRESPONDENCE-01/summary.json)
covers both repeats after retaining their publication and
artifact differences separately.

```sh
study=research/formal-verification/RT-33/F80-COPYSIGN-CORRESPONDENCE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" \
    "$Z3" "$RUSTC" "$OBJDUMP" "$out/$seed" > "$out/$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$out" "$Z3" "$LEAN" | cmp - "$study/summary.json"
```

The measured quantities are categorical outcomes and checked
counts. The table and diagram summarize them without a timing
chart. The work leaves hosted rendering and human review pending.
