# Small-edit timing after request-local graph reuse

The [earlier timing pair](implementation-069-transaction-cost.md) showed
a SQLite first provider commit moving from 836 to 2573 ms. The four new
paired changes in milliseconds were −144, −76, −46 and +61. File's original
15-request scenario changed by −278, +300, −158 and +165 ms. Neither
result establishes a repeatable regression caused by graph reuse. Keep
the import optimization and existing backend freshness checks.

## Matched runs

Compared `13494ae970c4fe7a2abe7b98df29693d69689a9d` (A) and
`05b0ae96706328bd5c330d932c23e9998dba267f` (B) with the same Linux
binaries and build settings as the previous report. SHA-256 digests are
`8a365c162292675271583762182823866255d622916b0216a6466d9b5d78a5f2`
and `b8866556dc8da6a2a4f23fdf04b3f1f5ce7ad06ee1c5d14ef57201ed9a6aa340`.
Each store ran AB, BA, BA, AB with fresh directories. Daemons were pinned
to one CPU per store. No runs were discarded. Wall includes HTTP and
solver subprocesses. CPU measures daemon process time at 10 ms resolution.
Four pairs are descriptive and do not rule out a small regression.

[Raw pairs](implementation-069-small-edit-pairs.json) are in run order,
each as [A, B]. Durations are milliseconds and keys starting with # are
counts. Below are per-side medians of summed request times. First is the
cold provider commit. Original includes that commit, caller creation and
the body edit with repin. Contract strengthens only the provided guarantee
from result >= 1 to result >= 2, retaining the body and public contract.
Restart and warm both put the exact same provider pin, verify and commit
in the reopened daemon. Rows overlap.

| Store and phase | A wall | B wall | A CPU | B CPU |
|---|---:|---:|---:|---:|
| file original | 3515.2 | 3534.6 | 460.0 | 455.0 |
| file first | 1101.1 | 979.1 | 160.0 | 140.0 |
| file body | 1418.5 | 1485.4 | 150.0 | 155.0 |
| file contract | 1426.8 | 1552.1 | 160.0 | 175.0 |
| file restart | 733.2 | 747.9 | 270.0 | 285.0 |
| file warm | 537.4 | 526.5 | 100.0 | 95.0 |
| file all | 6170.8 | 6279.8 | 985.0 | 1000.0 |
| sqlite original | 3047.2 | 2935.3 | 430.0 | 420.0 |
| sqlite first | 920.0 | 874.8 | 130.0 | 140.0 |
| sqlite body | 1264.8 | 1184.6 | 145.0 | 135.0 |
| sqlite contract | 1241.5 | 1259.3 | 140.0 | 150.0 |
| sqlite restart | 676.3 | 620.9 | 255.0 | 235.0 |
| sqlite warm | 451.9 | 469.8 | 75.0 | 85.0 |
| sqlite all | 5415.6 | 5293.0 | 895.0 | 885.0 |

## Attribution and controls

The first SQLite commit had one Boogie batch in every run. Median batch
wall fell from 565 to 528 ms, version probing rose from 161 to 180 ms and
probe input validation fell from 95 to 94 ms. Median owner graph time
fell from 1.04 to 0.98 ms. Each side built two owner graphs and fully
validated one function. B built one function object and reused it five
times. Median key encoding took 0.036 ms.

The extended File workload still showed slower body and contract medians.
In the slowest File pair, wall rose 1534 ms across 31 requests. Twelve
Boogie version probes took 1137 ms longer while owner graphs took 7 ms
longer and all graph key encoding took 1.95 ms. Across the four File pairs
version probe deltas ranged from −590 to +1137 ms. The timers include
nested phases and should not be summed as independent costs. No evidence
supports avoiding fresh probe checks or changing the graph lifetime.

Each 31-request run built 38 owner graphs and validated 71 functions.
B built 69 function objects and reused 132. Every request with a hit also
built an object within that request. Both changed bindings required fresh
proof and stale callers failed before repin. Each run started four Boogie
batches, zero direct Z3 checks and zero additional batches on restart or
warm replay. Across 496 requests, all 192 journal records matched within
pairs on cache counters and history misses. All 560 trace events were
retained. Obligations, decisions, outcomes and batch contexts matched.
Toolchain hashes and binary-bound receipt contexts changed as expected.
The 70 publication file digests after each repin matched across runs,
excluding timestamped verification_runs dumps and their indexes.

Both stores also passed the existing Boogie controls on B. Missing backend
verification and commit failed, changed executable and environment forced
fresh checks, damaged generation data regenerated and damaged receipts
required a new batch.

## Reproduction

Run from draft/build/server/tests with absolute executable paths and a
fresh output directory. The comparison script retains individual request
timings, count maps and hashed proof journals under each store.

```sh
taskset -c 0 python3 -B verification_small_edit_pairs.py "$base" "$candidate" "$out" file &
taskset -c 2 python3 -B verification_small_edit_pairs.py "$base" "$candidate" "$out" sqlite &
wait
for s in file sqlite
do
  python3 -B -c 'from verification_boogie_preparation import controls
from pathlib import Path
import sys
controls(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3])' "$candidate" "$out/negative-$s" "$s"
done
```
