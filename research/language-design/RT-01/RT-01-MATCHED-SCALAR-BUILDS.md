# RT-01 — Matched native T04 scalar builds in four languages

PLAN §7.1 calls for the same behavioral checks across LLMLang, C++, Rust and Go. This pilot uses the existing [T04 rebate and quote workload](RT-01-T04-NATIVE-QUALIFICATION.md). The task has an independently enumerable input domain, a shared provider, exact scalar semantics and a small edit that changes a declared business rule. The study compares a baseline offering an ordinary rebate of 100 cents with a variant offering 105 cents. In each variant, the member rebate is the greater of the ordinary rebate and integer division of gross cents by 12 capped at 250 cents. The ordinary rebate applies from gross cents 1,000. Quote subtracts the rebate from gross. The helper and quote both expose the same C ABI in all four builds.

```mermaid
flowchart LR
    T["T04 workload and exact rate"] --> L["Author and verify LLMLang package"]
    T --> S["Instantiate C++, Rust and Go fixtures"]
    L --> B["Build native shared object"]
    S --> B
    B --> H["Run same C ABI consumer and value oracle"]
    H --> E["Record behavior, build time and artifact size"]
```

The LLMLang route pins its helper in the quote and commits a proved helper contract with the variant's exact postconditions. The other three routes use their normal native compilers and the same external behavioral checks. The C consumer uses a separate piecewise oracle and a fresh process per artifact. Independently computed Python sums provide a second check on its aggregate outputs. Each artifact is checked over both finite input domains three times, for 480,126 calls per sample. All 56 samples, across seven runs of each profile and rate, agree on every checked value. The combined total is 26,887,056 calls.

## Measurements

Each route outputs a shared object without extra size-stripping steps. The timed build boundary starts with the compiler command or Toolchain `build_package` request and stops when it returns. The LLMLang authoring and verify-and-commit phases are separately recorded. The expected build and runtime costs differ by toolchain and link surface. Calls from C into Go enter the Go runtime through cgo. Every runtime figure includes C oracle and loop work and excludes library load. The data therefore measure the chosen ABI path and build configuration.

| Build route | Median build time over both rates | Median checked time per C call | Shared object bytes at median |
| --- | ---: | ---: | ---: |
| LLMLang release shared object | 277.8 ms | 2.91 ns | 3,550,496 |
| C++17, GCC `-O2` | 135.0 ms | 3.60 ns | 15,152 |
| Rust cdylib, opt-level 2 | 123.6 ms | 2.49 ns | 3,554,336 |
| Go c-shared, compiler defaults | 968.0 ms | 63.05 ns | 2,030,492 |

The first Go build on an empty task-local compiled-package cache took 11.76 s as one observed warm-up. Subsequent measured builds share that task-local Go cache. For LLMLang the medians of the separate author and verify-and-commit stages were 43.0 ms and 379.5 ms. The ordinary-rate edit changes the independently validated behavior and the helper contract. The fixtures rebuild both rates separately. They do not measure incremental recompilation or module migration in a real project.

![Distributions of measured native build and checked-call times](MATCHED-SCALAR-BUILDS-01/measurements.svg)

Each box contains the middle half of 14 observations for a route, with the median line and individual outliers. Both axes are logarithmic. Run order alternates the rate and rotates the toolchain order. All processes are confined to CPU 4 on a Linux x86-64 host with an Intel Xeon Platinum 8370C. A separate proof build was active on the host. The [raw ledger](MATCHED-SCALAR-BUILDS-01/evidence.json) retains each observation, artifact hash and size, and distinct LLMLang publication receipt. The first warm-up is separate from the 56 measured builds. The small sample and single workload limit conclusions about general latency and throughput.

The study supports the shared behavioral harness and an initial cost comparison for this workload. Wider §7.1 work needs actual project histories, explicit incremental edits and migration, additional contract and runtime classes, and repeated measurements across independent runners.

## Reproduction

Use the locked LLMLang server at the revision in the ledger, Rust 1.85.1, Boogie 3.5.5, Z3 4.13.3-1, GCC/G++ 14.2.0, Go 1.27.5 and CPython 3.12.14. The Go tool archive SHA-256 is `174b28eaedab04ef98bf14ee72d24122d14f66fcde618c76028b61d9f88fff91`. Prepare the server environment as in the [T04 qualification](RT-01-T04-NATIVE-QUALIFICATION.md). Use Matplotlib 3.10.8 for the chart. The [runner](MATCHED-SCALAR-BUILDS-01/run.py) records the exact template, source, and server digests. Timing, dynamic build output hashes and publication IDs may vary. The oracle counts and checksums should agree.

```sh
fixture=research/language-design/RT-01/MATCHED-SCALAR-BUILDS-01
PYTHONHASHSEED=7 taskset -c 4 python3 -B "$fixture/run.py" \
  --server "$LLMLANG_SERVER" --cc /usr/bin/gcc --cxx /usr/bin/g++ \
  --rustc /path/to/rustc --go /path/to/go > matched-builds.json
python3 -B "$fixture/chart.py" matched-builds.json measurements.svg
```

The chart was regenerated from the recorded samples and parsed as SVG. The Mermaid diagram was checked against the test paths. GitHub rendering remains unverified.
