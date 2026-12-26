# RT-13 — LLVM 19.1.7 memory32 replay on macOS arm64

**Research item:** RT-13, [PLAN §0.2 pinned LLVM replay](../../../PLAN.md#02-establish-research-quality-and-decision-rules)

**Status:** Completed for the pinned view workload and named host

**Outcome:** The macOS replay reproduces the archived LLVM input and two Wasm module hashes, and all observations pass.

**Decision status:** No change to accepted backend or target policy

**Baseline:** `9176a0144c43833b77511af6c1c71bdcea6d6797` (main)

**Evidence type:** Fresh compiler and runtime replay, 2026-12-18

## Problem and method

The [original memory32 study](RT-13-LLVM-WASM-BYTE-VIEW-LOWERING.md) executed checked read-only byte views with Debian LLVM/lld 19.1.7 and Node v24.22.1. This replay asks whether a build of the same LLVM release on another host produces the same Wasm bytes and observable results. A changed module digest falsifies byte reproducibility at that optimization level. A failed runtime comparison or changed sentinel falsifies the corresponding observation even if the LLVM input digest matches.

```mermaid
flowchart LR
    I["Pinned LLVM input with wasm32 target"] --> O["LLVM verifier and O0 or O3 optimization"]
    O --> L["llc and wasm-ld produce memory32 module"]
    L --> N["Node checks status, result and output sentinel"]
    L --> H["Compare emitted SHA-256 with original receipt"]
    R["Python reference over 16,200 cases"] --> N
```

From a Git archive the runner invokes the existing compiler probe with Homebrew `opt`, `llc` and `wasm-ld` 19.1.7. The named `wasm-ld` launcher is preserved because the generic driver dispatches by basename. The original Python reference and Node harness are shared with the prior experiment. The wrapper separately computes the expected coverage from two operations, five origin and five expected views, and 18 choices for each signed operand. It parses the original report's SHA-256 values and compares them with the newly generated outputs.

## Results

| Claim | Observation |
| --- | --- |
| Identical input | The IR hash equals the archived `69d4184e…` input at the Wasm target. |
| Identical modules | O0 equals `e8161a35…`; O3 equals `b9609fba…`. These match their respective original Debian output bytes by SHA-256. |
| Observation agreement | 16,200 comparisons pass at O0 and 16,200 at O3. The host checks status and output, preserves the sentinel on rejection, and checks that the initialized slab is unchanged. |

The [raw receipt](DARWIN-WASM-REPLAY-01/evidence.json) retains all hashes and compiler banners. Edge cases include checked signed addition overflow, offsets around ±2³², an empty view, one-past formation, and reads from a mismatched origin. Successful observations are scoped to valid supplied descriptors and a single memory32 host harness. The code does not establish arbitrary pointer provenance, Wasm64 behavior, browser compatibility, execution speed or equivalence of compilation across arbitrary programs.

## Reproduction

The recorded host is macOS 27.0.1 arm64 with CPython 3.12.12, Node v24.19.0 and Git 2.54.0. The Homebrew [bottle receipts](DARWIN-WASM-REPLAY-01/bottles.json) pin the verified archives for LLVM, lld and zstd. The replay records binary digests in addition to release numbers. When using bottles unpacked in temporary directories, include their library directories in `DYLD_LIBRARY_PATH`; an installed toolchain can resolve its normal library paths.

```sh
study=research/compiler-and-translation/RT-13/DARWIN-WASM-REPLAY-01
out=$(mktemp)
python3 -B "$study/run.py" --opt /path/to/opt --llc /path/to/llc \
  --wasm-ld /path/to/wasm-ld --node "$(command -v node)" > "$out"
cmp "$study/evidence.json" "$out"
```

Q1–Q2 pin the baseline, compiler and executed fixture. Q3 checks source and artifact identity separately from engine behavior. Q4 covers the archived boundary and rejection inputs. Q5 retains the original scoped result and no broader policy change. Mermaid source was inspected as text.
