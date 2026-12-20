# RT-13 fresh six-mode backend requalification

**Study:** `backend-mode-alternatives/c3`. **Experiment:**
`RT13-BACKEND-C3-REQUALIFICATION-01`. **Disposition:** fresh evidence
for the registered checked-add scope; candidate for criterion closure,
pending independent final review and registry integration. No compiler
or backend selection changed.

The [protocol](protocol.json), [runner](run.py), [audit](audit.py) and
[native launcher pins](pins.json) were reachable at
[`63e248fecec4675b17ab50a1decaac1ca3db002d`](https://github.com/aivibeflow/LLMLang/commit/63e248fecec4675b17ab50a1decaac1ca3db002d)
before the two executions. The baseline is the named
[#1090 research tree](https://github.com/aivibeflow/LLMLang/tree/b617cd30bd2c407cb17679585d8855d7b9f540eb/research/compiler-and-translation/RT-13),
not current production Toolchain. The
[retrospective comparison](https://github.com/aivibeflow/LLMLang/blob/b617cd30bd2c407cb17679585d8855d7b9f540eb/research/compiler-and-translation/RT-13/RT-13-MODE-COMPARISON-COMPLETION.md)
found useful older observations but could not establish the original
registration order. The new runs ask the same question: do the modes agree
on behavior, and what performance, portability and artifact maintenance
differences remain on that workload?

## Method and controls

Rebuild the same two native JIT probe sources and the same locked
Cranelift crate graph, neither claiming historical executable identity
nor changing the measured profiles. The native wrappers have fresh
pre-measurement pinned hashes; their archived hashes are separately
retained. The runner replaces only these two expected launcher hashes
in memory. Source, oracle, control, instruction lowering and artifact
diagnostic paths stay those of the archived entry points. The exact
GCC/LLVM tools, locked Debian AArch64 guest packages, QEMU 10.0.13 and
Rust 1.85.1 target support were prepared separately. The six guest modes
run with the same checked driver and guest loader; all guest results
are Linux-user emulation on one Linux x86-64 host.

```mermaid
flowchart LR
  A["Pinned checked-add reference and 4,596 cases"] --> B["Six native modes"]
  A --> C["Six modes in the AArch64 Linux-user guest"]
  B --> D["Fresh process; AOT preparation or ORC inner clock separately"]
  C --> E["Common warm loop; JIT materialization separately"]
  A --> F["Same origin-only edit and live ORC registration"]
  D --> G["Compare raw ledgers"]
  E --> G
  F --> G
```

Each good candidate agreed with all 4,596 reference cases on status,
output slot and ordered effects before usable timing observations. All
six native and all six guest reversal controls produced exactly 3,661
mismatches in each replay. At `(0,1,0)`, status and output still match
while `[0,1]` changes to `[1,0]`. Wrong Rust detached debug pairing
and unavailable origins without the sidecar also remained distinguishable.
The result audits compare the shared driver and loader hashes, the
reference corpus and checksums, complete sample rosters and actual
failure values. Both runs passed all six registered subprocess lanes
with no retries. The independent checks and all subprocess stdout hashes
are bound to the original raw JSON text in the two replay bundles.

## Comparisons

Values are minimum / median / maximum in milliseconds. The six native
rows each contain ten fresh processes (60 total, with 275,760 checked
calls in timed process samples). The guest rows each contain two warm
samples (12 total, 55,152,000 timed calls); the warm loop includes the
common caller and callback accumulation, not setup. AOT preparation rows
each contain two observations. These intervals are not interchangeable.

| Mode | Native whole process (10) | AArch64 emulated warm batch (2) | Native AOT preparation (2) |
| --- | ---: | ---: | ---: |
| LLVM AOT Debug O0 | 4.82 / 7.57 / 13.25 | 673.78 / 833.04 / 992.30 | 74.70 / 78.66 / 82.62 |
| LLVM AOT Release O3 | 5.05 / 7.44 / 8.39 | 583.94 / 644.36 / 704.78 | 88.98 / 109.14 / 129.30 |
| GNU C++ Debug Og | 5.23 / 7.99 / 18.26 | 716.97 / 806.75 / 896.53 | 60.89 / 72.70 / 84.51 |
| Rust Release O3 | 5.59 / 7.37 / 8.41 | 630.04 / 642.43 / 654.82 | 44.89 / 71.64 / 98.39 |
| LLVM ORC O3 | 35.14 / 48.86 / 151.65 | 604.04 / 695.65 / 787.26 | — |
| Cranelift Speed | 10.77 / 17.61 / 26.41 | 681.33 / 763.51 / 845.69 | — |

![Minima, medians and maxima for separate native and guest timing intervals](timings.svg)

Native ORC's inner materialization clock was **8.92 / 11.46 / 73.04 ms**
over ten launches. It does not include the entire process or every
preparatory action; the legacy probe reads its input IR before the inner
clock. The native Cranelift legacy six-mode driver does not expose an
equivalent inner clock, so its native value remains unavailable. Guest ORC
materialization was **1282.44 / 1306.11 / 1329.78 ms** and
guest Cranelift materialization was **161.37 / 165.70 / 170.03 ms**
(two observations each). Those timers bracket each engine's actual
preparation, not identical operations; guest ORC includes IR parsing,
optimization and target preparation. The same native process interval
includes different mode-specific work such as Cranelift machine-artifact
output. These observations do not isolate engine performance by
subtraction, do not rank physical AArch64 implementations, and do not
generalize to other programs. Native scheduling and load were not held
exclusive even though benchmark processes were restricted to CPU 4.

The unchanged-semantics origin edit changed seven native carrier
identities across the four AOT routes: two GNU, two LLVM Debug, three
LLVM Release and none for generated Rust. Rust reused the object, ELF and
sidecar after updating one origin-map row. The fresh live ORC observer
registered and removed both symbol images in each replay, changing
callback origin lines `2,7 → 2,9` while preserving the exact 61-byte
executable section. Each session independently matched 9,192 reference
cases and recorded four registration events. Cranelift emitted identical
fixed outputs on the origin edit; this fixture offers no linked origin
carrier for that alternative. Those observations measure concrete
artifact churn and an unavailable capability, not engineering labor or
debugger UI quality.

## Reproduce and review

Inputs: [seed 37](replay-37.json), [seed 91](replay-91.json),
[derived summary](summary.json) and [secondary checker outputs](secondary-checks.json).
The bundle values are the original runner JSON as text, retaining their
trailing line endings and exact hashes. Restore each value into its
named file. In an isolated checkout of the required research commit,
make the original archived commits named in [pins.json](pins.json)
available. Prepare two separately extracted guest roots using the pinned
package locks and the historical acquisition runners. Use the exact
LLVM tools and guest/tool layout expected by those runners, and build
the original native probes as specified in the pins. The two freshly
built native binaries contain build-path strings; independently building
in a different directory may require a separately registered manifest
of reconstructed launcher hashes. That is not evidence that the original
native binary identities match.

For fresh measurement, place the registered source and pins outside the
subject checkout. Supply the directory holding the prepared toolchain,
native probes (including the Cargo output), guest roots and Cranelift
guest builds as `ROOT`. The registered runner validates the exact
source checkout and launcher digests before executing:

```sh
for seed in 37 91; do
  taskset -c 4 python3 -B run.py --checkout "$SRC" --tools-root "$ROOT" \
    --pins pins.json --seed "$seed" --output "$OUT/$seed"
done
python3 -B audit.py "$OUT/37" "$OUT/91" --checkout "$SRC" > fresh-summary.json
python3 -B chart.py fresh-summary.json > fresh.svg
```

On the saved receipts, the same `audit.py` yields all-zero lane exit
codes and rederives the table. The old ORC comparator independently
parses the captured in-memory ELF symbol images and confirms section,
address, register/unregister and line-table relations. The original
guest Cranelift comparator also passes on the two fresh guest pairs,
and the origin-refresh summarizer rederives artifact-change counts.
The ORC-only comparator's `closed_c3: false` correctly means that
one subexperiment alone does not close c3. The SVG was parsed locally;
no hosted rendering or CI is asserted. Human/independent final review,
production LLMLang backends, physical AArch64 measurements, broader
workloads and interactive debugging remain separate.

```research-verdict
{
  "study": "backend-mode-alternatives",
  "criterion": "c3",
  "protocol": {
    "commit": "63e248fecec4675b17ab50a1decaac1ca3db002d",
    "path": "research/compiler-and-translation/RT-13/BACKEND-C3-REQUALIFICATION-01/protocol.json"
  },
  "observations": [
    "research/compiler-and-translation/RT-13/BACKEND-C3-REQUALIFICATION-01/replay-37.json",
    "research/compiler-and-translation/RT-13/BACKEND-C3-REQUALIFICATION-01/replay-91.json"
  ],
  "independent_check": "research/compiler-and-translation/RT-13/BACKEND-C3-REQUALIFICATION-01/audit.py",
  "controls": "Each mode first agrees with the 4,596-case checked-add reference, then rejects the reversed-effect control with 3,661 mismatches. The independent archive checkers also confirm the detached-debug and live ORC origin observations at their declared boundaries.",
  "paired_analysis": "Two registered seed runs cover the same six modes on native x86-64 and a common AArch64 Linux-user guest driver. The native process, native ORC inner, AOT preparation, guest warm and guest JIT materialization intervals are kept separate.",
  "cost": "Record process and artifact maintenance costs only within the measured workload and interval. Native Cranelift inner setup is unavailable and guest engines' materialization clocks include different engine-specific operations. No engineering-labor estimate or absolute launch-speed conclusion follows.",
  "outcome": "All 12 registered lanes passed the independent audit. The same checked-add workload supplies matched scoped performance and portability observations and origin-artifact maintenance observations across the three mode families.",
  "limitations": "The result covers one checked-add workload, one native host, and AArch64 Linux-user emulation. It does not establish physical AArch64 performance, interchangeable timers, interactive debugger behavior, or production LLMLang backend coverage."
}
```
