# RT-00 — Eight historical records and fresh publication-snapshot replays

**Research item:** RT-00, [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus)

**Status:** Completed for current scope

**Outcome:** The published report and source identities are recoverable. The original execution identities of the executable studies remain unverified.

**Decision status:** No architecture decision requested

**Baseline:** `9176a0144c43833b77511af6c1c71bdcea6d6797` (main)

**Evidence type:** Git source audit and environment-specific fresh execution, 2026-12-18

## Question and method

The [November audit](RT-00-QUALITY-RULES-PROVENANCE-RECHECK-2026-11-23.md) records eight publications and five successful hosted historical-snapshot jobs. This recheck asks which original claims can be traced to immutable sources, which have executable checks at the chosen archived revision, and what the older receipts attest. An identity mismatch falsifies the publication claim. A failed bounded replay narrows reproducibility on the observed environment. Neither can establish precisely which working tree and environment the original author used.

```mermaid
flowchart LR
    L["November publication ledger"] --> R["Verify published report blob and tree"]
    L --> S["Verify selected source blobs"]
    S --> A["Extract fresh archived source"]
    A --> X["Execute with recorded environment"]
    X --> O["Issue new replay receipt"]
    I["Original run or later CI receipt"] --> C["Compare claims and scope"]
    O --> C
```

The original execution and the fresh replay are different sources of evidence. The audit checks all eight manifest report blobs and publication trees plus 12 associated source blobs. It independently recomputes the Git blob ID from the retrieved bytes. Scenario 29 has separate introduction and selected executable source commits. A fresh UUID distinguishes each invocation that runs experiments. The archived sources and existing fixture oracles are shared with previous studies.

## Findings

| Case | What the publication supports | Fresh check and boundary |
| --- | --- | --- |
| Scenario 98 | The report describes 128 generated Boolean valuations and eight structural paths. The archived source includes the recursive, small-step and path-model checks. | One focused test passed and compares the models across the fixture. It shares their source-language assumptions. |
| Scenario 103 | The report states Python 3.12.14, SymPy 1.14.0 and POSIX process behavior. It describes four tests and host-dependent timeout observations. | Four worker tests passed and exercise timeout and result behavior. Their outcomes do not independently certify UNSAT or reconstruct the original deadline timing. |
| Scenario 118 | The report gives a base revision plus additional scenario files and identifies Python 3.12.14. | Seven bounded tests passed and include the independent global-order interleaving oracle. The original full working-tree state and general weak-memory correspondence remain open. |
| Scenario 133 | The first publication tree contains the generator and Rust runtime. The report identifies Rust 1.85.1, LLVM 19.1.7 and a Linux x86-64 toolchain. | All 125,952 native observations agreed with the Python model, covering 10,496 rows per fixture and optimization combination across 12 combinations. Rust 1.85.1 and LLVM 19.1.7 match the stated versions. The [new macOS arm64 receipt](HISTORICAL-PROVENANCE-2026-12-18/macos-rust.json) uses the first publication tree and a different target from the [later Linux CI run](RT-00-C-SCENARIO-133-CURRENT-MAIN-REPLAY-2026-11-25.md). |
| RT-04 | The initial architectural alternatives survey predates the RT-04-01 prototype. Its conclusions are comparative design reasoning. | Source-only review. Later RT-04-01 test records cannot identify the initial survey's evidence. |
| RT-11 | The source and report preserve a synthetic C cache benchmark. The original report names Apple Clang 21.0.0 on arm64. | All 12 phases agreed with clean builds. The implementation edit compiled 12 exact-linkage callers and 4 separately linked callers. Both linked and verified 12. Cold and edited output vectors changed from (10, 11, 10, 11) to (11, 12, 11, 12) with the same compile-input digest in this receipt. |
| Scenario 29 | The initial report explicitly leaves a Logos proof run open. The later selected snapshot contains a process adapter and its fixture executables. | Fifteen adapter tests passed. They establish fixture result and timeout handling within their modeled protocol. |
| Scenario 134 | The first report cites Protobuf documentation, Avro 1.12.0 and RFC 8949 for its compatibility comparison. It explicitly scopes its conclusions to a standards reading. | Source-only review. Runtime interoperability requires a distinct codec experiment. The later [ADR-030](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/030-per-table-package-dumps.md) has a specific package-dump scope. |

The new [Python and C receipt](HISTORICAL-PROVENANCE-2026-12-18/macos-python-and-c.json) records macOS 27.0.1 on arm64, CPython 3.12.12, Apple Clang 21.0.0, mpmath 1.3.0 and SymPy 1.14.0. The prior hosted run used CPython 3.12.14 and Linux. RT-11 uses the same compiler version and target label as its original publication. The interpreter version and full original host identity differ or remain unknown.

The dated November [hosted rerun receipts](../../quality-audit/2026-11-23-historical-rerun-observations.json) are evidence for their five named jobs, and the later Scenario 133 CI receipt covers a newer source tree. The exact historical original-run source/environment linkage remains unknown for the six executable cases. The two survey cases have no executable result to reconstruct. An original execution receipt would need to identify the complete source state, the toolchain and the actual output for the named claim.

## Reproduction and quality review

Run from the repository root. The static audit uses Git 2.54.0 and Python 3.9 or later. For the fresh cases use Python 3.12, `mpmath==1.3.0`, `sympy==1.14.0`, a C compiler at `/usr/bin/cc`, and Rust 1.85.1 for Scenario 133. The receipt records the actual versions and target. The original CI environment differed. The table reports exact fixture and action counts. Per-test wall time was incidental and is preserved in the raw logs.

```sh
study=research/research-management/RT-00/HISTORICAL-PROVENANCE-2026-12-18
out=$(mktemp -d)
python3 -B "$study/run.py" > "$out/publication.json"
cmp "$study/publication.json" "$out/publication.json"
PYTHONHASHSEED=0 python3 -B "$study/run.py" --replay > "$out/fresh.json"
```

The publication audit reproduces byte for byte. A new invocation assigns a new identity and records new process output. Compare test counts, witness values and native agreement rather than UUID, timestamps or elapsed seconds. Q1–Q2 cover recorded bounds and inputs. Q3 covers the independently computed object identities, existing fixture oracles and comparison to independent hosted receipts. Q4 keeps publication, original observations and reruns distinct. Q5 has no specification transfer. The Mermaid source was checked as text.
