# RT-13 warm-loop costs under matched Debug, Release and JIT boundaries

- **Study** `backend-mode-alternatives` · criterion c3
- **Experiment** RT13-MODE-WARM-LOOP-01
- **Applicability revision** `341e984f3976185cbcd00f98bedc462025aeb7d9`
- **Evidence** Native LLVM AOT and ORC measurements from one shared host driver

The [fresh-process comparison](RT-13-MATCHED-BACKEND-MODES.md) used different
drivers for AOT and the two prepared JIT engines. Its elapsed times include
launch, input, materialization and output. The
[preregistered warm-loop comparison](MODE-WARM-LOOP-01/protocol.json) measures
three LLVM profiles with the same native caller, after preparing code and
checking every selected outcome. This separates the cost of repeatedly
calling an already available artifact from the cost of entering its execution
environment.

All three profiles use the same bounded source and 4,596 checked-add cases
from the earlier comparison. The AOT profiles optimize and link the same
location-bearing LLVM IR at O0 and O3. The ORC path materializes that IR at
O3 and passes the callable entry to the same exact C driver object. Every
process checks status, output slot and ordered callback payloads against the
archived independent source oracle. Every reversed-order control reaches the
driver and fails on exactly 3,661 cases before timing. Each preserving
process then completes 2,298,000 warm-up calls and times 4,596,000 calls.
The timing interval contains the calls, callback recording and checksum
accumulation. Input, validation and output occur outside that interval.

```mermaid
flowchart LR
    S["One pinned checked-add source and case set"] --> A["AOT O0 and O3 linked artifacts"]
    S --> J["ORC O3 materialization"]
    A --> V["Shared C driver checks full results"]
    J --> V
    V --> W["Untimed warm-up then timed call loop"]
    W --> M["Separate warm, preparation and launch clocks"]
```

The driver object, both native AOT executables, the prepared ORC
executable and its IR input matched byte for byte across build roots.
Two randomized seven-batch preparations produced 42 launch samples and
193,032,000 timed calls. Runs were pinned to logical CPU 4 on Intel Xeon
Platinum 8370C, Linux 6.18.64, using LLVM 19.1.7 and GCC/G++ 14.2.0.

| Mode | Warm min / median / max, ns per call | Whole process min / median / max, ms |
| --- | ---: | ---: |
| LLVM AOT O0 | 6.43 / 6.71 / 7.72 | 48.99 / 51.36 / 57.57 |
| LLVM AOT O3 | 5.89 / 6.29 / 9.49 | 45.21 / 48.90 / 76.84 |
| LLVM ORC O3 | 6.52 / 6.96 / 12.23 | 74.38 / 77.76 / 107.63 |

![Measured warm-loop ranges and medians for the three LLVM modes](MODE-WARM-LOOP-01/warm-ranges.svg)

The warm ranges overlap. These samples support a narrower distinction
between prepared calls and fresh launches on this host. They provide no
stable ranking across varied machines, workloads or other JIT engines.
ORC's separate materialization clock observed 7.07 / 7.81 / 12.44 ms
across 14 launches. AOT compiler and linker preparations occurred offline,
with two observations of 114.97–122.86 ms at O0 and 80.55–85.36 ms at O3.
These preparation figures describe different work and time boundaries.

## Reproduction and remaining work

Use the [runner](MODE-WARM-LOOP-01/run.py), [shared driver](MODE-WARM-LOOP-01/driver.c),
both raw ledgers [37](MODE-WARM-LOOP-01/37.json) and [91](MODE-WARM-LOOP-01/91.json),
and the [comparison receipt](MODE-WARM-LOOP-01/summary.json).
The cached LLVM headers and tools pair with the exact system
`libLLVM.so.19.1` recorded in the receipt. The cached development library
symlink was unavailable, so the runner receives the matching system
library as a direct linker input. The comparison independently checks
the shuffled batch rosters, exact identities and timing boundaries, then
recomputes the units, extrema and chart.

```sh
study=research/compiler-and-translation/RT-13/MODE-WARM-LOOP-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" taskset -c 4 python3 -B "$study/run.py" --checkout "$PWD" \
    --llvm-bin "$LLVM19_BIN" --llvm-library "$LLVM19_LIBRARY" --seed "$seed" \
    > "$out/$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" --chart "$out/warm-ranges.svg"
python3 -B "$study/compare.py" "$study/37.json" "$study/91.json" --chart "$out/archived.svg" \
  | cmp "$study/summary.json" -
cmp "$study/warm-ranges.svg" "$out/archived.svg"
```

Fresh timing values vary. A comparable second target, Cranelift under the
same shared driver, and maintained JIT source registration remain open.
This leaves c3 open for portability and maintenance across the modes.
The SVG parses locally. Hosted Mermaid rendering was outside the check.
