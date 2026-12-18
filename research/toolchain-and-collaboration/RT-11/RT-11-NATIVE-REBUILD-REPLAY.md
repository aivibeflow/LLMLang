# Measure verification reuse and native rebuilding in the LLMLang server

[PLAN §3.4](../../../PLAN.md#34-quantify-compilation-speedup) calls for clean, warm and edited builds measured through the real pipeline. The earlier [C++ paired comparison](RT-11-PAIRED-CACHE-SPEEDUP-2026-11-25.md) compares a content-keyed object cache with forced and incremental Make builds. This study uses the LLMLang server through its standard MCP operations. It tests where prior work affects measured time, actions and outputs. A warm native compile that avoids compiler work would distinguish an artifact cache from verification reuse. A change that escapes rechecking or changes observed behavior between equivalent routes would invalidate the comparison.

## Workloads and comparison

- **Shipped Linux syscall example.** Import the checked-in `0009-syscall-hello-world` package with its builtin and syscall dependencies, open its workspace, verify it and produce the x86-64 executable. Check exit status, exact stdout bytes and empty stderr. The two scenarios are cold and identical warm builds.
- **Generated scalar packages.** Use the same profile and create packages exporting two or twelve distinct bounded integer functions at the System V C ABI. Function `i`, numbered from zero, adds `i + 1`. Check every admitted input through its compiled C ABI entry. The local edit swaps the constant and input operands in the first function. The shared-contract edit narrows the public domain of every function from 0–10 to 0–9 while preserving its provider domain and result bounds. These are scripted revisions of the same generated workload. They use a fresh workspace each time and do not exercise revision migration or editing the shipped package.

A fresh daemon starts each measurement route. In the history route, a warm shipped example gets a full earlier pass in that same daemon. A generated warm or edited package gets an earlier verification of the baseline in another workspace of the same daemon. This allows reuse of matching proof keys without creating a prior publication with the same package version. The cold control runs both routes without priming. The baseline route is a fresh local server state, which still uses normally available imported artifacts and may reuse proof work between verification and publication in the same measured pass. It does not flush the OS page cache.

```mermaid
flowchart LR
  G["Checked-in package or generated scalar workspace"] --> V["Verify exact subject"]
  H["Prior verification or full example pass"] --> V
  V --> P["Publish generated package, or use pinned imported snapshot"]
  P --> C["Run native build and compiler"]
  C --> X["Check executable output or exported scalar values"]
  P --> I["Compare semantic tables and stored proof history"]
  C --> B["Compare artifact digests and ELF sections"]
```

The timing ledger retains five paired observations per workload and scenario, 50 pairs in total, using seed 2189 for route and scenario order. Requests run serially at optimization level zero on x86-64 Linux 6.18.64, with five logical CPUs available on a shared host. Setup time is measured separately. Verification and build ratios below include the individual MCP requests, so a ratio above one means history reduced the sampled wall time. Publication is a separate recorded operation. Compiler and solver events are actual server journal entries. Counts distinguish lookup entries from individual invocations.

## Results

| Workload and scenario | Verification ratio, median [min, max] | Native build ratio, median [min, max] | Warm-route verdict hits / misses per verification request |
| --- | --- | --- | --- |
| Shipped cold | 1.00 [0.87, 1.45] | 1.01 [0.73, 1.16] | 0 / 0 |
| Shipped warm | 1.87 [1.72, 1.90] | 1.09 [0.97, 1.10] | 0 / 0 |
| Scalar 2 cold | 1.03 [0.90, 1.06] | 1.01 [0.94, 1.32] | 0 / 2 |
| Scalar 2 warm | 5.55 [3.91, 6.01] | 0.88 [0.70, 1.06] | 2 / 0 |
| Scalar 2 local body | 1.44 [1.39, 1.58] | 0.95 [0.82, 1.21] | 1 / 1 |
| Scalar 2 shared contract | 1.36 [1.29, 1.53] | 1.20 [0.98, 1.48] | 2 / 2 |
| Scalar 12 cold | 0.96 [0.90, 1.22] | 0.96 [0.78, 1.24] | 0 / 12 |
| Scalar 12 warm | 5.82 [5.74, 6.42] | 0.99 [0.93, 1.05] | 12 / 0 |
| Scalar 12 local body | 1.54 [1.42, 1.61] | 0.88 [0.65, 0.99] | 11 / 1 |
| Scalar 12 shared contract | 1.50 [1.42, 1.93] | 1.05 [0.80, 1.06] | 12 / 12 |

![Fresh and history route wall times by workload and scenario](NATIVE-BUILD-REPLAY-01/timings.svg)

The figure shows route medians and ranges of five sampled requests per point. Every observed generated cold, local-edit and contract-edit verification issues one Boogie/Z3 invocation. All ten generated warm verifications with history avoid it. After each shared-contract edit the number of misses doubles relative to the local body count on a fresh route because the narrowed public contract adds a separate refinement obligation. The history route retains the applicable body checks and recomputes public obligations for the two or twelve exports. The observable scalar outputs agree for all 6,020 generated route calls in the paired ledger. Every shipped executable prints the exact expected bytes and exits zero. Reported artifact and export checks apply only to those observations and the recorded verification scopes.

All 100 native build calls invoke Rust compilation. Each generated build records one compiler event. Each shipped build records three. In the fresh route, the measured Rust compiler events account for a median 79–94% of elapsed build time for the generated groups and 16–18% for the shipped groups. Solver events account for 45–53% of measured verification time across the fresh generated groups. These observed, workload-specific shares calibrate the measured pipeline and show why proof work and native compilation need different cost weights. The higher shipped verify ratio arises with zero verdict lookups and cannot be attributed to a proof-verdict cache. The ranges include noise from filesystem caching and shared-host contention.

## Output identity and applicability

The shipped exact semantic snapshot agrees across all pairs. Every generated pair agrees on each declared source table and its index. The stored `verification_runs.json` and its index differ, along with `package.json` and the recorded snapshot digest. This demonstrates that source table agreement, exact published snapshot agreement and evidence identity are separate observations on this build path. The run retains the per-table digests and checks that no other table differs. All 50 paired binary digests differ despite matching test observations. The [default ELF probe](NATIVE-BUILD-REPLAY-01/elf-default.json) replays five pairs from the shipped and two-function workloads. Their `.text` sections agree, while `.rodata` contains differing randomly generated `/tmp/.tmp…/package.rs` paths. The GNU build ID also differs. The shipped example differs additionally in the debug link. A [research-only compiler wrapper](NATIVE-BUILD-REPLAY-01/rustc_remap.py) remaps only the generated Rust package path to `/llmlang-generated`. In the [remapped ELF probe](NATIVE-BUILD-REPLAY-01/elf-remap.json) all five pairs have equal whole-file hashes and equal named sections, and the same bounded behavior checks pass. The result isolates one reproducibility input. It leaves cross-machine builds, complete debug artifacts and deterministic evidence-history publication open.

The evidence favors describing the measured acceleration as local reuse of verified obligations. An artifact action cache would need a distinct action key covering resolved bindings, target, compiler and runtime dependencies, semantic input closure and any declared reproducibility options. Reuse is acceptable only with independently checked output correspondence under that profile. Larger projects, workloads edited from existing packages, full source-derived dependency closure, native artifact reuse and an unshared benchmark host remain open. No caching policy or source identity rule is selected.

## Reproduce

Use CPython 3.12.14, rustc and Cargo 1.85.1, Boogie 3.5.5 on .NET SDK 8.0.419, and Debian Z3 4.13.3-1. Build the server from `1e8a41d298b7e4a1d50a118007d559d8570b8b7e` with the pinned Cargo lockfile and expose `BOOGIE`, `Z3`, and `rustc` in the same environment. The runner records exact server and tool executable digests. Matplotlib 3.10.8 renders the chart. Timing, proof history and artifact paths are fresh observations on each run.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml
fixture=research/toolchain-and-collaboration/RT-11/NATIVE-BUILD-REPLAY-01
server=draft/build/server/target/debug/llmlang-server
PYTHONHASHSEED=1 python3 -B "$fixture/run.py" "$server" > /tmp/llmlang-native-rebuild.json
PYTHONHASHSEED=1 python3 -B "$fixture/artifact_probe.py" "$server" > /tmp/llmlang-native-elf.json
PYTHONHASHSEED=1 python3 -B "$fixture/artifact_probe.py" "$server" --remap > /tmp/llmlang-native-elf-remap.json
MPLCONFIGDIR=/tmp/llmlang-build-plot python3 -B "$fixture/chart.py" "$fixture/evidence.json" /tmp/llmlang-native-rebuild.svg
cmp "$fixture/timings.svg" /tmp/llmlang-native-rebuild.svg
```

[Raw timing and work ledger](NATIVE-BUILD-REPLAY-01/evidence.json)
