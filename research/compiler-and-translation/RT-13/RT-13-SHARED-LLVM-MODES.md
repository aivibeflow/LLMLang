# RT-13 — Shared LLVM code generation and mode-specific JITs

PLAN §6.3 asks whether a common backend can support low-optimization development, optimized release and JIT execution, and where a different backend is justified. This bounded x86-64 comparison uses three operations from [Scenario 96A](RESEARCH-SCENARIO-96A-LLVM-INTEGER-PRESERVATION.md). It checks signed addition, signed division and left shift. Each source model includes a skipped branch and an ordered callback trace. Inputs include extrema, zero divisors, and shift counts near and beyond the 32-bit boundary.

```mermaid
flowchart LR
    S["Pinned source-model input"] --> I["Shared typed LLVM IR"]
    I --> A["Optimize, emit object and link"]
    I --> J["Optimize and link bitcode for ORC"]
    A --> R["Independent value, error, slot and trace checks"]
    J --> R
    S --> C["Separate checked-add Cranelift path"]
    C --> V["Check the same checked-add observations"]
```

For the shared route, O0 and O3 each use the same generated IR and independent source evaluator. AOT creates an executable with the fixed C consumer. ORC uses `lli` and a separately linked bitcode copy of that consumer. O0 is a low-optimization mode, with source-level debug fidelity outside this fixture. The alternate JIT path uses separately compiled ORC and Cranelift drivers of the common checked-add operation. The two process workloads have different call counts and initialization scope.

## Common LLVM observations

Each of three workloads has 1,234 independently evaluated inputs. Each execution checks eight passes, for 9,872 observations. Thirty shuffled trials per workload and mode yield 360 executed artifacts and 3,553,920 checked calls. Each observation includes status, output-slot bits and exact effect sequence. All preserving routes agree, including skipped operations. All four modes reject the checked-add mutant that reverses ordered effects. This is a deliberately well-formed, refuted IR module.

| Workload | AOT compile/link median O0 / O3, ms | Bitcode preparation median O0 / O3, ms | AOT process median O0 / O3, ms | ORC process median O0 / O3, ms |
| --- | ---: | ---: | ---: | ---: |
| Checked addition | 98.9 / 105.1 | 46.3 / 50.6 | 3.02 / 3.10 | 41.25 / 47.78 |
| Checked division | 93.9 / 111.3 | 44.6 / 52.2 | 3.08 / 3.00 | 42.30 / 46.35 |
| Checked shift | 96.8 / 103.3 | 47.7 / 51.6 | 3.06 / 2.91 | 43.84 / 43.47 |

Bitcode preparation excludes materialization. The ORC process observation includes driver startup, parsing, JIT, reading inputs and validation. The AOT process includes startup and the same input and validation work. The two fixed consumers are prebuilt outside measured compilation. AOT artifact sizes are 16,592 bytes. Linked ORC bitcode occupies 7,108–7,256 bytes and depends on the separately available JIT process and libraries. Exact sizes of the two artifact kinds describe different costs. Check loops take medians of about 0.047–0.064 ms for the full 9,872 calls, including the independent C checks. The measurements include both computation and validation. [Raw observations](SHARED-LLVM-MODES-01/evidence.json)

## Alternative host JIT

The [shared reference and mutant suite](RT-13-SHARED-JIT-CONFORMANCE-2026-11-25.md) reproduces byte for byte after rebuilding both tool paths. A separate rerun of the [fresh-process benchmark](RT-13-JIT-FRESH-PROCESS-2026-11-25.md) checks 120 processes with four independent observations each. Median process durations are 23.73 ms for the ORC O0 driver, 25.38 ms for ORC O3, 1.86 ms for Cranelift `none` and 1.89 ms for Cranelift `speed`. These apply to the exact host probes. [Raw rerun and executable metadata](SHARED-LLVM-MODES-01/jit-fresh-process/)

![Distributions of LLVM AOT and ORC process times and the separate host JIT driver study](SHARED-LLVM-MODES-01/process.svg)

Each plotted route has 30 process samples. Both panels use milliseconds on a logarithmic scale. The first uses the checked-add workload with 9,872 calls per process. The second uses the independent four-call driver boundary. Different load and startup paths limit comparisons between the two panels.

Within this bounded native profile, retaining shared typed lowering and a matched oracle for both AOT intents is a reasonable initial backend experiment. Keep the Rust bootstrap baseline under [ADR-016](../../../draft/adr/016-compiler-bootstrap.md). An optional Cranelift JIT warrants evaluation for small host tasks dominated by startup once it meets the same semantics, proof obligations and ABI boundaries. Use the qualified native route as a fallback or refuse the unsupported operation. Revisit this choice when full target and debug mappings, representative edits, larger modules, memory ownership and effectful workloads can be compared through the real LLMLang frontend.

## Reproduction

Use CPython 3.12.14 and Debian LLVM and Clang 19.1.7 (package version 1:19.1.7-3+b1), targeting Linux x86-64. The timed host was an Intel Xeon Platinum 8370C under Linux 6.18.64 restricted to CPU 4. Other research builds shared the host. Use the [main runner](SHARED-LLVM-MODES-01/run.py) and the [archived host-driver commands](RT-13-JIT-FRESH-PROCESS-2026-11-25.md#reproduction) with the same toolchain. The fresh-process rerun uses 30 batches and seed 37. The ledgers retain tool and source digests and exact control dispositions. To replot, use Matplotlib 3.10.8 and the checked-in samples. The chart parses as SVG. The Mermaid diagram was checked against both pipeline paths. GitHub rendering remains unverified.

```sh
fixture=research/compiler-and-translation/RT-13/SHARED-LLVM-MODES-01
taskset -c 4 python3 -B "$fixture/run.py" --clang /path/to/clang-19 \
  --opt /path/to/opt-19 --llc /path/to/llc-19 --link /path/to/llvm-link-19 \
  --lli /path/to/lli-19 > llvm-modes.json
python3 -B "$fixture/chart.py" llvm-modes.json "$fixture/jit-fresh-process/samples.csv" process.svg
```
