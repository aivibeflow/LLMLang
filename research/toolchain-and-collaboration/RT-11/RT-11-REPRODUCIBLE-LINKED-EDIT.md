# Exact linked delivery across a consumed crate edit

**Study** `compiler-invalidation/c2` · **Experiment** `REPRODUCIBLE-LINKED-EDIT-01` · **Updated** 2026-12-20

**Status** Partial.

**Baseline** `6a87c588821c7daa4be01480b8787709132f947e`.

## Problem and prior evidence

The [original cross-crate replay](RT-11-CROSS-CRATE-CONSUMED-EDIT.md) retained three quarters of its compiler work products after replacing an actually consumed crate. The resulting default executable ran correctly and had exact code bytes compared with a fresh build. Its original complete bytes differed. A comparison of edited copies found equality after stripping symbols and removing the GNU build-ID note. This follow-up asks whether stock Rust and linker options can emit an exact original delivery executable while retaining compiler work, and whether a distinct normal split-debug artifact tier has the same identity boundary. [Preregistration](REPRODUCIBLE-LINKED-EDIT-01/protocol.json)

## Scope, profile alternatives and method

Use the exact earlier ordinary Toolchain v1 and v2 producer archives, the same revision-specific bridge archives and the same unchanged downstream Rust source. The earlier ordinary producer changed a consumed state contract. The bridge preserves the stable execution API and separately exposes a changed revision marker and the removed v1-only Rust API. The pinned checks reproduce the earlier archives and bridge digests before measurements. The compiler builds four code-generation units under all three profiles. Each profile holds the physical input and output paths and all compilation options fixed while replacing the selected dependency bytes.

~~~mermaid
flowchart LR
    A["Exact ordinary v1 and v2 producer archives"] --> B["Pinned bridge archives"]
    B --> C["Unchanged consumer with retained cache"]
    B --> D["Unchanged consumer with empty cache"]
    C --> E["Original linked output and cache products"]
    D --> F["Original linked output and split DWARF, where present"]
    E --> G["Compare complete artifacts, sections, runtime and invalidation"]
    F --> G
~~~

The default profile uses `-C opt-level=3`. The delivery profile adds `-C strip=symbols -C link-arg=-Wl,--build-id=none` before compilation. The split-debug profile instead adds `-C debuginfo=2 -C split-debuginfo=packed` and observes the emitted `consumer.dwp`. This file holds packed portions of DWARF, linked by split compilation-unit IDs to records in the executable. The experiment hashes the stock compiler's raw output in place and reads ELF sections independently with GNU readelf. Each profile primes v1, repeats v1, builds the first and repeated v2 with a retained cache, then deletes the cache and builds v2 again. The cache inventory holds prior files open and matches name, device, inode, modification time, size and digest to distinguish physically retained work from byte similarity or inode recycling.

## Results and independent checks

| Profile | First edited and empty-cache whole executable | First edited and empty-cache `.text` | Separate packed DWARF | First edited/empty-cache elapsed, seed 37 and 91 |
| --- | --- | --- | --- | --- |
| Default | Different, both 3,980,592 bytes | Equal | No packed output requested | 231.06/184.67 ms · 188.63/172.33 ms |
| Delivery | Equal, 366,992 bytes | Equal | No packed output requested | 189.63/191.40 ms · 123.80/269.19 ms |
| Packed split debug | Different, 3,986,080 and 3,986,088 bytes respectively | Equal | Exact 16,240-byte companion | 210.03/179.51 ms · 164.45/273.55 ms |

All 30 stock compiler invocations succeeded. Each run verifies the same five ordered state triples in every executable. Every edited invocation reports revision 2. The v1-only API compiled and executed in all six v1 controls, and the identical probe refused with `E0425` in all twelve first-edited and empty-cache controls. Both warm exact repeats retained four of four objects and four of four pre-LTO products in every profile and seed. The first edit retained three of four objects and three of four pre-LTO products in each of the six independent profile trials. The disappearing old object and pre-LTO product are counted separately from the two new files. This is physical file invalidation and reuse at the observed product boundaries. It leaves compiler query-level work and downstream link or debug-package internal work unmeasured. [Seed 37](REPRODUCIBLE-LINKED-EDIT-01/replay-37.json) · [Seed 91](REPRODUCIBLE-LINKED-EDIT-01/replay-91.json) · [Independent comparator](REPRODUCIBLE-LINKED-EDIT-01/compare.py) · [Derived evidence](REPRODUCIBLE-LINKED-EDIT-01/evidence.json)

![Paired first-edited and empty-cache compiler time by profile and seed](REPRODUCIBLE-LINKED-EDIT-01/latency.svg)

The elapsed measure covers stock compiler, linker and any packed debug generation under the selected flags. File inspection, cache inventory and execution are outside that interval. The first-edited delivery build's whole-file SHA-256 is `f9deeaad7df9581dec97d62dcc1e4a82c4d8eb5b68f5f2f296e6448f9bdf85e0` in both seeds and both selected cache states. The paired elapsed timings vary by seed and profile. Two ordered observations on one host do not establish a stable speedup.

### Negative outcomes and split-debug correspondence

Both default and packed split-debug executable pairs differ in the same three file-backed sections, `.note.gnu.build-id`, `.strtab` and `.symtab`. The delivery profile emits none of these three sections from the outset and preserves exact whole-file identity. This is an actual delivery result. The earlier post-build comparison remains diagnostic evidence for the original default binary.

The companion SHA-256 is `7caf401d83f8b1f5ec8670e28f1005730a46ed440cdeb5933108ca0901035ecf` in all ten split-debug phases. The ordinary executable varies across v1 and v2, so a companion digest alone does not identify an executable. GNU readelf locates four split-unit IDs in the edited executable's skeletons. They agree with the standalone companion's four compilation units and four index entries. The comparator independently bounds 16 offset/length contributions across four companion sections and checks that they cover their sections without overlaps. The executable provides `.debug_addr`. Reading the DWP in isolation emits 35 warnings requesting that context. These checks establish the structural relationship and exact companion equality, with debugger address resolution, stack/line lookup and stepping still unmeasured. [Debug inspection amendment](REPRODUCIBLE-LINKED-EDIT-01/debug-index-amendment.json)

## Decision boundary, limitations and traceability

The observed stock release profile supplies one exact linked delivery boundary for the consumed edit without giving up measured object reuse. Applications that need complete symbol metadata or a reproducible executable and companion together still face the default/debug byte differences. No stale native observation appeared in the tested executions and API controls. The study cannot classify all possible misses outside these eight work products. The upstream warm/clean ordinary archive discrepancy and admission of cached compiled results through the normal Toolchain build interface remain open. Criterion `compiler-invalidation/c2` retains those wider obligations. The next discriminators are a supported reproducible ordinary archive route and a paired debugger replay using the exact original split executable and its captured companion, with an independently known source-line oracle. [Stage 3 registry](../../research-management/registry/stage-3.json) · [Earlier archive difference](RT-11-ORDINARY-RUSTC-DECODED-METADATA.md)

## Reproduction and review

Use Linux x86-64, CPython 3.12.14, Rust 1.85.1 with LLVM 19.1.7, GNU ld/readelf 2.44, Boogie 3.5.5.0, Z3 4.13.3 and .NET 8.0.419. Use the exact prior server SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`. The earlier ordinary authoring checkout stays at `489f4f227125481d5ae194185a82c8ef04a6b109`. The runner pins relevant prior code, records compiler and binutils identities and compares all rebuilt bridge inputs to r11. Set the ordinary verifier tool environment, `BASELINE_CHECKOUT`, `LLMLANG_SERVER_RESEARCH` and `RUSTC_RESEARCH`.

```sh
study=research/toolchain-and-collaboration/RT-11/REPRODUCIBLE-LINKED-EDIT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" --checkout "$BASELINE_CHECKOUT" \
    --server "$LLMLANG_SERVER_RESEARCH" --rustc "$RUSTC_RESEARCH" > "$out/replay-$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/replay-37.json" "$out/replay-91.json" > "$out/evidence.json"
python3 -B "$study/compare.py" "$study/replay-37.json" "$study/replay-91.json" \
  --svg "$out/archived-latency.svg" | cmp "$study/evidence.json" -
cmp "$out/archived-latency.svg" "$study/latency.svg"
```

Both new raw captures and the independent comparator exited zero. Timing, authoring receipts and physical inode metadata are fresh observations in each replay. The original output and categorical invariants agree across seeds. Q1 traceability, Q2 method, Q3 evidence classification, Q4 negative controls and Q5 decision boundary pass in the bounded scope. The independent comparison shares the executed fixtures and parser output with the runner. The operation diagram and timing SVG were checked against the archived outputs. GitHub rendering and external debugger review remain pending. No draft change is proposed.
