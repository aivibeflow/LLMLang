# RT-13 Cranelift and LLVM modes through the same warm-loop driver

- **Study** `backend-mode-alternatives/c3`
- **Experiment** `RT13-CRANELIFT-MATCHED-WARM-LOOP-01`
- **Baseline** `3db116db5686e213c15240465a4b10269ee97a28`
- **Evidence** Offline target availability and matched native x86-64 phase measurements
- **Updated** 2026-12-20

## Question and target boundary

The [earlier checked-add study](RT-13-CRANELIFT-CHECKED-ADD-2026-11-24.md) compared Cranelift and LLVM outputs and code size. The later [matched warm-loop experiment](RT-13-MODE-WARM-LOOP.md) used one compiled C driver for LLVM Debug/O0, Release/O3 and ORC JIT/O3. Its open comparison was whether a separate Cranelift JIT could use that exact driver and how its costs compare at the same call boundary. The current [protocol](CRANELIFT-MATCHED-WARM-LOOP-01/protocol.json) first probes the prior AArch64 guest setup and selects the x86-64 cross-engine experiment if the offline Rust target is unavailable.

The Rust 1.85.1 installation has an x86-64 standard library and a Thumb bare-metal target. The [minimal Rust metadata probe](CRANELIFT-MATCHED-WARM-LOOP-01/metadata.rs) succeeds for the native x86-64 target. The same invocation for `aarch64-unknown-linux-gnu` fails with `E0463` for the missing `std` crate. The cached guest interpreter and libc have an AArch64 ELF machine field and exact recorded digests, and QEMU identifies as 10.0.13. The [previous LLVM AArch64 result](RT-13-MODE-AARCH64-PORTABILITY.md) remains a real guest execution for its LLVM subjects. This follow-up uses the cached host Rust and Cranelift crates and performs the x86-64 experiment. An AArch64 Cranelift guest driver remains unbuilt.

## Matched execution and preparation

The input is the same checked I32 addition with an output slot, status and ordered callback values. The [runner](CRANELIFT-MATCHED-WARM-LOOP-01/run.py) loads the pinned earlier runner's oracle and LLVM preparation paths. It compiles the same C driver object and passes it to all four launchers. Each mode first checks all 4,596 status, slot and ordered callback observations. The reversed-order controls all report 3,661 mismatches and exit before timing. The returned Cranelift CLIF hash and all 174 finalized machine bytes exactly reproduce the archived speed-profile result.

The [Rust launcher](CRANELIFT-MATCHED-WARM-LOOP-01/launcher.rs.in) keeps the archived `make_entry` function byte for byte and calls the C driver's existing `bench` function with the finalized function pointer while the JIT module is alive. The five direct Cranelift archives match the historical Cargo dependency fingerprints, and their binary hashes are retained. This adds a host launch adapter with the same native callback and slot ABI. It reuses native targets, object loading and verification from the LLVM side without requiring a new driver or oracle.

```mermaid
flowchart LR
  O["Independent oracle and exact C driver object"] --> V["Check 4,596 rows and refuse reversed callbacks"]
  D["LLVM Debug and Release AOT"] --> V
  J["LLVM ORC JIT"] --> V
  C["Cranelift archived lowering and C adapter"] --> V
  V --> B["500 warm-up and 1,000 timed repetitions"]
  B --> M["Separate warm, process and preparation clocks"]
```

The warm interval is measured by the same C code using `CLOCK_MONOTONIC_RAW`. It contains the indirect entry, callback recording, output updates and checksum. Input, correctness validation and output occur outside it. Host preparation happens before the randomized timed launches. JIT materialization is measured inside each JIT process before the driver call. The full process interval includes launch, materialization where applicable, input, validation, warm-up and output, and is timed separately.

## Results

The two independent build roots and seven randomized batches per seed produce 56 launches, 14 per mode. Each launch makes 2,298,000 warm-up and 4,596,000 timed calls, for 257,376,000 timed calls in total. Runs were pinned to CPU 4 on Intel Xeon Platinum 8370C, Linux 6.18.64, with LLVM 19.1.7, GCC/G++ 14.2.0, Rust 1.85.1 and Cranelift 0.116.1. Each mode's executable and other listed launch inputs match byte for byte across roots. Each receipt records exact artifact digests, loaded dependency identities and every sample. [Seed 37](CRANELIFT-MATCHED-WARM-LOOP-01/37.json) · [Seed 91](CRANELIFT-MATCHED-WARM-LOOP-01/91.json)

| Mode | Warm min / median / max, ns per call | Whole process min / median / max, ms | JIT materialization min / median / max, ms | Loader dependencies including interpreter |
| --- | ---: | ---: | ---: | ---: |
| LLVM AOT O0 | 6.278 / 6.485 / 7.699 | 49.450 / 50.174 / 55.672 | — | 2 |
| LLVM AOT O3 | 5.862 / 6.046 / 6.371 | 45.735 / 47.464 / 49.615 | — | 2 |
| LLVM ORC O3 | 6.318 / 6.616 / 7.199 | 73.405 / 75.007 / 83.638 | 6.748 / 7.244 / 9.466 | 16 |
| Cranelift JIT speed | 5.725 / 5.911 / 6.909 | 45.658 / 47.212 / 53.828 | 0.359 / 0.390 / 0.578 | 4 |

![Observed warm-call ranges and medians by mode](CRANELIFT-MATCHED-WARM-LOOP-01/warm-ranges.svg)

The warm ranges overlap. In this exact workload, Cranelift and the shared LLVM driver use the same warm execution boundary. The JIT preparation measurements cover engine-specific work. ORC's interval includes parsing, verification, optimization, target setup, linking and lookup. Cranelift's includes translating the already authored frontend, JIT definition and finalization, and checking the finalized bytes. Those measurements compare the implemented paths for this workload.

The Cranelift launcher incorporates the Rust and Cranelift archive dependencies and has an on-disk executable size of 6,875,656 bytes. The LLVM ORC launcher is 53,016 bytes and relies on a loaded LLVM library and its transitive closure. The AOT launchers are 17,112 and 17,104 bytes. Launch image size, loader dependencies and toolchain rebuild obligations are different costs. Across the two roots, preparing the Cranelift launcher with already cached Rust crates takes 1.366–1.417 seconds. Preparing the ORC launcher using the existing LLVM library takes 10.125–10.716 seconds. AOT optimization, code generation and link take 69.562–114.895 ms across profiles and roots. These are observed local preparation paths. Full dependency builds, engineering effort and onboarding are outside these timings.

## Remaining scope and reproduction

The x86-64 comparison advances [backend-mode alternatives c3](../../research-management/registry/stage-6.json) by adding the separate Cranelift engine to the same call loop and exposing its concrete launch, materialization, runtime and dependency costs. Physical AArch64 measurements, an AArch64 Rust JIT guest, maintained debugger/source registration and a representative multi-workload maintenance comparison remain open. Once matching Rust target libraries are available, the target test should cross-build the exact locked crate graph against the chosen guest ABI, check the executable's AArch64 ELF identity and loader closure, and repeat the full oracle and reversal control before any timed claims.

Run each seed with the pinned tools and the exact cached Cargo release dependency directory. The Rust launcher is built in a temporary directory and the prior cached dependencies are read without modification. No packages were acquired for this study.

```sh
out=$(mktemp -d)
for seed in 37 91; do
  taskset -c 4 python3 -B "$study/run.py" --checkout "$PWD" \
    --rustc "$RUSTC" --dependencies "$RELEASE_DEPS" --llvm-bin "$LLVM19_BIN" \
    --llvm-library "$LLVM19_LIBRARY" --c-sysroot "$CROSS_SYSROOT" \
    --qemu "$QEMU_AARCH64" --seed "$seed" > "$out/$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" --chart "$out/fresh.svg"
python3 -B "$study/compare.py" "$study/37.json" "$study/91.json" --chart "$out/archived.svg" \
  | cmp - "$study/summary.json"
cmp "$out/archived.svg" "$study/warm-ranges.svg"
```

The [comparison program](CRANELIFT-MATCHED-WARM-LOOP-01/compare.py) recomputes the [summary](CRANELIFT-MATCHED-WARM-LOOP-01/summary.json), validates all batch rosters, and regenerates the chart from the two raw ledgers. Fresh measurements will vary. The report and figures were self-reviewed for scope, correctness controls, units and traceability. The SVG was parsed locally. Hosted Mermaid rendering and independent technical review remain pending.
