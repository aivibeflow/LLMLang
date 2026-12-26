# RT-13 first errors and ordered record fields in optimized code

**Study** `optimization-preservation`, c2 open. **Experiment** `OPTIMIZED-SOURCE-CORRESPONDENCE-01`.
**Baseline** `055e6ea56938ee4a404549c6af979cbcfe85938e`. No decision requested.

Seven ordinary published functions agreed with their independent oracle
in 7,128 native calls across two clean trials. A second pair reproduced
the result and every optimized linked binary hash. The first error matters
even when both programs fail. Moving a check behind a return can also
change an error into a contract-compliant success. Exact preservation
therefore requires observing both the success payload and the error tag.

## Problem and prior work

The [checked-add replay](../RT-13-PRODUCTION-CHECKED-ADD.md) tracked
arithmetic and callback visibility. The [occurrence study](../RT-13-PRODUCTION-READ-OCCURRENCE-SLICES.md)
tracked repeated external reads. [F80](../../../formal-verification/RT-33/F80-LIVE-EXPORT-01/REPORT.md)
connected a live optimized export to a narrow decoder. Here the operands
are pure integers. Can a dead-looking computation disappear without changing
the first defined error? Can named initialization order change without
changing the returned bytes? The [protocol](protocol.md) and
[cases](cases.py) froze success, error and ordering falsifiers at
`0345ba98090056dbe903ae6b5c473782c0f33e63`. The first [runner](run.py)
was published at `ab596d5084f5e8490dd0ea95c2f996fcaf3b3d9e`.

## Procedure and identities

```mermaid
flowchart LR
    A[LLMLang source and contracts] --> B[MCP revision and SPG selection]
    B --> C[Verify and commit]
    C --> D[Fresh import and ordinary build]
    D --> E[Generated Rust and argv]
    E --> F[Separate size build]
    D --> G[Linked code]
    F --> G
    G --> H[Native oracle comparison]
    B --> I[Lean source semantics]
    G --> J[Restricted byte semantics]
    I --> K[Kernel equality and falsifiers]
    J --> K
```

[t1](t1.json.gz) retains the initial package capture error. With lossless
binary capture at `c3c984cb1217d80920168ebb7f47294f3a232f29`,
[t2](t2.json.gz) records all requests, responses, staged tables, committed
package bytes, generated source, normalized compiler arguments, outputs,
file lengths and SHA256s, offsets, disassembly and symbol bytes.
[Reproduction](replay.json.gz) used `973f869a60da6ccbc9e91ec27537f18081f3be29`.
Each pair starts fresh daemons and JSON stores. Each package has version
1, edition 2.5.8.1.1, zero dependencies and zero graph call edges.
The selection follows interface → binding → implementation → canonical
body and provided contract. [check.py](check.py) matches each inspected
semantic table to the committed rows, checks actual export identities
and compares fresh results to the exact archived graph. Snapshot IDs vary
between publications. Within each trial the package, import, build and
commit agree. Fresh builds report unchecked after verified authoring.

| Package | Binding hash | Generated Rust SHA256 |
| --- | --- | --- |
| ordered_checks | `59243817414ce2519fffc66b31f9f9ea32b2490403f92691c0ea9c126a9a85e2` | `436bf1a98c9e392d3b5bf2d46efdfcf299b10dc498725fd6253bbbc57b884948` |
| ordered_digits | `ad768d52a8b61c73e9a3c6b4990519c38dc60c87abcfc7e22501282dbe9c56f7` | `f57b027f31bb20a7e520d27c5a43791f9f9a46c0dd9985066859e4ff26fa2424` |

## Results and controls

Each trial executed four signed functions on 105 pairs and three record
functions on all 256 U8 inputs per profile. The oracle uses unbounded
integer subtraction, explicit error tests and divmod. In first, compute
n − 1, then 0 / divisor, then select the decrement for negative n and
the quotient otherwise. Digits returns the high and low nibbles in that
field order. The controls below compare with first or digits per profile.
Every variant verified with its own contract.

| Change | Different full outcomes | Observation that misses it | Commit under original rules |
| --- | ---: | --- | --- |
| reverse the checks | 1/105 | success bit and successful payloads | rejected |
| lazy division after negative return | 6/105 | values only on joint success | verified |
| return n on negative success | 36/105 | success bit | rejected |
| reorder named initializers | 0/256 | no observed change | own rules identical |
| swap field values | 240/256 | sum of fields | rejected |

At MIN and zero, first overflows and reverse reports division by zero.
At −1 and zero, lazy returns −2. At −1 and one, changed returns −1
instead of −2. At x = 1 the swapped record returns (1,0) instead of
(0,1). The lazy control follows [ADR-037](../../../../draft/adr/037-scalar-contract-language.md#L62-L76).
An allowed division error can be replaced by success satisfying the
postcondition. This is a real difference under exact execution comparison.
The study makes no observation of hidden internal evaluation traces.

| Package | O0 build ms | O3 build ms | Size compile ms | Distinct symbol bytes O0 / O3 / size |
| --- | --- | --- | --- | --- |
| ordered_checks | 273, 258 | 374, 404 | 316, 256 | 1335 / 244 / 216 |
| ordered_digits | 288, 381 | 308, 295 | 278, 321 | 81 / 38 / 38 |

O0 and O3 are ordinary MCP build timings. The server has a Boolean
optimize setting. Size is a separate rustc invocation with opt-level=s
added to the exact O0 input. Its timing excludes MCP overhead.
Verification and commit took 1294/221 and 945/220 ms for checks,
154/25 and 171/29 ms for digits. Optimized digits and reorder share
one 21-byte address range per binary. The signed leaves shrink by seven
bytes each under size. The linked Rust drivers still occupy 3,981,816
bytes each and the two shared libraries 3,550,344 bytes each. No whole
file saving or runtime speedup is established. O0 whole-file hashes and
intermediate rlib hashes differed between trials. All measured function
spans repeated exactly.

## Proof scope and remaining trust

[generate.py](generate.py) instantiates [Semantics.lean](Semantics.lean)
with the selected canonical strings and actual linked bytes. The exact
source grammar maps the four checked bodies to ordered steps and the
record bodies to named quotient and residual fields. The signed decoder
follows byte offsets, conditional and signed relative jumps, register
moves, result stores and returns with fuel 20. It recognizes fused
instruction sequences only for these leaves. The model assumes valid
disjoint return storage in RDI, n and divisor in RSI and RDX, tag at
offset 0, error at 1 and success at 8. DEC and NEG both signal overflow
at MIN. Separate range lemmas check this arithmetic, zero quotient and
the bounds on U8 products and residuals.

The eight signed theorems cover all Boolean assignments of MIN, negative
and divisor-zero, even the infeasible MIN with nonnegative sign. They
compare symbolic payloads n, n − 1 and zero or the two distinct errors,
excluding decoder failure. The six record theorems cover all Fin 256
inputs. They recognize the two exact shift, mask and pack sequences and
compare both bytes in AX. Six more claims witness the four differing
variants, a changed mask and a changed error immediate. The first
[decoder draft](decoder-draft.log) failed on NEG. The corrected decoder
checks the actual ModRM byte. The [kernel log](kernel.log) records 23
accepted claims in 24.241 s and seven rejected receipt mutations. Only
propext, Classical.choice and Quot.sound appear in the axiom audit.
No native decision oracle is used in the proofs.

The manual source interpretation, SPG reader, compiler capture, symbol
selection, ELF extraction, ABI, flags, machine semantics, linker,
loader, hardware, Python drivers and Lean kernel remain trusted at their
respective boundaries. Lean checks equality in the narrow models.
Neither complete compiler correctness nor faithful decoding of arbitrary
machine code follows. Whole binaries are identified by hash and rebuilt
on replay. Only the selected spans are archived. O0 has native comparisons
only. Other architectures, effects, arbitrary inputs in native signed
execution, a server size mode and independent end-to-end hosted CI
remain unresolved. No optimizer, verifier or policy changes.

## Reproduction

Use Linux x86-64, CPython 3.12.14, Boogie 3.5.5.0, Z3 4.13.3,
GNU binutils 2.44, Rust 1.85.1 with LLVM 19.1.7, Lean 4.36.0
`611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9` and the locked server
dependencies. The capture includes the server and tool launcher digests.
The resolved rustc binary SHA256 was
`f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed`.
From the repository root, run the archived audit first. The last two
commands add the clean live comparison, which requires matching tool
digests and optimized binary identities.

```bash
R=research/compiler-and-translation/RT-13/OPTIMIZED-SOURCE-CORRESPONDENCE-01
python3 -B "$R/check.py" "$(command -v lean)"
export BOOGIE="$(command -v boogie)" Z3="$(command -v z3)"
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
out="$(mktemp -d)"
timeout 900 python3 -B "$R/run.py" draft/build/server/target/debug/llmlang-server "$out/live.json.gz"
python3 -B "$R/check.py" "$(command -v lean)" "$out/live.json.gz"
```
