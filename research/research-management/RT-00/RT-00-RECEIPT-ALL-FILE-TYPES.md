# RT-00 — Source resolution across all archived file types

The [earlier source-resolution audit](RT-00-RECEIPT-SOURCE-RESOLUTION.md) found 376 fields outside direct path matches in 747 archived receipts. It indexed only selected file suffixes. This follow-up asks which fields can be tied to their exact inputs when the search covers every regular file, and which source labels need an explicit path, generator or external artifact. It extends the source-evidence work in [PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules).

The validator reads the original receipt fields at review revision `6361ff9c47719d6feb24b5839236895a4e2dd55b` and checks them against the earlier audit's classifications. It indexes 6,989 regular archived files at that revision and 6,538 at the baseline `9176a0144c43833b77511af6c1c71bdcea6d6797`. The classifier first tries the field's explicit path, then follows recognized producers and dependencies. It retains equal bytes at other paths as candidates unless the producer or the field designates the input. This avoids conflating a renderer's own source with an imported fixture that happens to match by digest.

```mermaid
flowchart TD
    R["Verify each field in its archived receipt"] --> P["Try its named path across all file types"]
    P -->|Exact match| D["Record path and revision"]
    P -->|Path does not resolve| S["Check producer, generated input or external bundle"]
    S -->|Source relation established| D
    S -->|Source relation unresolved| C["Retain equal-content paths as leads"]
```

The diagram shows the evidence needed to assign a source role. The generator route reuses the exact archived generator for source creation while the final digest comparison is independent. It stops before executing the emitted test programs or checking the emitted proofs.

## Results

| Resolution at the pinned revision | Fields |
| --- | ---: |
| Direct tracked path after removing the suffix filter | 113 |
| Exact checker self-source field | 34 |
| Generated input reproduced from pinned code | 25 |
| Exact public upstream source archive member | 4 |
| Exact external Toolchain executable input | 2 |
| Previously verified historical path or producer alias | 9 |
| Equal-content file candidates with unresolved source roles | 189 |
| **Total flagged fields reviewed** | **376** |

The path gains include LLVM IR, WebAssembly text, shell and assembly sources, linker scripts, text inputs and version manifests. The earlier suffix filter excludes every newly recovered direct path. Thirty-four producer fields identify the checker by hashing `Path(__file__)`. The reader's generic label `run.py` did not identify these `check.py` files correctly. The receipt records the exact producer line for each restored binding.

The generated-source controls recover two [LLVM dynamic-rounding inputs](../../compiler-and-translation/RT-13/RT-13-LLVM-DYNAMIC-ROUNDING-2026-11-25.md), sixteen [Lean extrema-replay modules](../../formal-verification/RT-32/RT-32-F64-EXTREMA-AGREEMENT-GUARD-2026-11-25.md) covering 1,024 archived native input pairs, and seven RT-05 cross-runtime language fixtures. The seven fixtures cover named records, cleanup and Unicode binding. All 25 regenerated source digests agree with their receipts. Changed generators, case order or source bytes could falsify a match.

The four [SGLang frontend](../../language-design/RT-01/RT-01-SGLANG-FRONTEND-REPLAY.md) digests match the named files in the public archive at `40fa10022ceab0c782dd59ce956b70551fbb5c1c`. The same Toolchain binary bytes satisfy both external input fields in the [BAML](../../language-design/RT-01/RT-01-BAML-SCALAR-REPLAY.md) and [Guidance](../../language-design/RT-01/RT-01-GUIDANCE-DEPENDENT-EDITS.md) receipts. This verifies executable identity for the supplied artifact. How the build produced those bytes requires separate build provenance.

The remaining 189 fields have at least one equal-content path, and evidence identifying which path each producer read remains open. No result about actual execution, reviewed semantics or accepted language design follows from an input digest alone.

The [producer-path follow-up](RT-00-RECEIPT-PRODUCER-PATHS.md) resolves 61 members of that historical candidate set using the selected declarations in eleven archived producers and leaves 128 unresolved.

## Reproduce

Use Git 2.56.1, CPython 3.12.14 and the pinned Git history. Supply the public archive below and the original study Toolchain executable with SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`. The [runner](RECEIPT-ALL-FILE-TYPES-01/check.py) and [receipt](RECEIPT-ALL-FILE-TYPES-01/evidence.json) retain the classifications and exact identities. Seeds 37 and 91 produced identical receipts. The diagram was inspected against the classifier. Hosted rendering was not exercised.

```sh
study=research/research-management/RT-00/RECEIPT-ALL-FILE-TYPES-01
archive=$(mktemp)
out=$(mktemp)
curl -fL https://codeload.github.com/sgl-project/sglang/tar.gz/40fa10022ceab0c782dd59ce956b70551fbb5c1c -o "$archive"
PYTHONHASHSEED=91 python3 -B "$study/check.py" "$archive" "$REPLAY_TOOLCHAIN_SERVER" > "$out"
cmp "$study/evidence.json" "$out"
```
