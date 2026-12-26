# Cost of validating inputs to local derivation caches

Linux baseline `4cc7585f604fb19f3a420ac03952d43e871c449c`.
Candidate `67e04b3c2693895fcb074965ca0f0b98e00d5f79`.
Optimized development binaries had SHA-256 digests
`4ffd81768ee05a953aca3fc82c7305bd0021380de4341d72d749bc1c8682282e`
and `be1ba5e707addc0e716b3d63094921a3bc70cb2bd74ae39321930e3bc583dcd1`
respectively.

## Where the time went

Both stores use the same bounded, integrity-checked local files for derived
data. There is no SQLite generation index to bypass. Across the whole
baseline workflow the 752 receipt reads took 16–25 ms and 477 decodes
took 4–10 ms, including other receipt families. The full sequence, selected
provider and record-result request timers together covered 238–304 ms
per baseline run, including generation, selection projection, key hashing,
cache lookup, receipt I/O and copies. Function validation alone took
3.9–5.5 seconds. Timers nest and cannot be added to total request time.

The shared prototype path repeatedly serialized a named row and resolved
signature for a request-local success lookup. In 48,499 lookups only 900
needed a check. The candidate locates by source spelling then compares both
complete JSON values, including sidecars. Successful inserts still serialize
for size accounting. The existing 512 entries and 2 MiB logical budget
include the additional locator bytes. A ninth distinct pair under one
spelling falls back to a fresh check. All runtime, target and dependency
selection, key checks and graph admission stay live. The separate receipt
change hashes borrowed tuples with the original JSON array preimage,
avoiding a deep clone before serialization. The on-disk key, integrity
digest, Protobuf and derivation schemas stay unchanged.

| Order and store | Original named pair encoding ms | Candidate lookup and equality ms |
| --- | ---: | ---: |
| AB File | 827.8 | 275.6 |
| BA File | 818.8 | 435.1 |
| AB SQLite | 881.5 | 442.2 |
| BA SQLite | 831.1 | 440.1 |

These measure real request work. The original timer excluded set lookup.
Both exclude insertion and eligibility checks, so these reductions do
not measure the complete cache or total verification latency.

## Paired replay

Each run used a fresh state directory and 31 ordinary MCP requests including
imports, apply, verify, commit and daemon restart. AB ran baseline first,
BA ran candidate first. Four pairs ran concurrently on CPUs 0–3 during
a separate Rust unit-test build. Values are elapsed / daemon CPU seconds.
Phase columns combine stdlib and bootstrap_spg_framing. Totals also include
the control packages and setup. CPU excludes child solver processes.

| Pair/store/build | Cold | Warm | Commit | Restart | All requests |
| --- | ---: | ---: | ---: | ---: | ---: |
| ab/file/after | 8.91 / 6.9 | 7.63 / 6.23 | 11.67 / 9.15 | 12.32 / 8.61 | 65.06 / 48.66 |
| ab/file/before | 12.39 / 7.41 | 9.59 / 6.93 | 15.14 / 10.64 | 10.37 / 8.28 | 86.67 / 51.44 |
| ab/sqlite/after | 18.43 / 10.09 | 13.87 / 9.78 | 15.51 / 13.94 | 10.56 / 10.41 | 90.54 / 66.92 |
| ab/sqlite/before | 13.63 / 9.69 | 12.06 / 9.21 | 16.93 / 13.13 | 13.69 / 10.95 | 95.48 / 65.41 |
| ba/file/after | 14.66 / 9.11 | 11.02 / 8.06 | 16.94 / 12.34 | 13.43 / 10.55 | 106.19 / 63.01 |
| ba/file/before | 14.19 / 10.39 | 11.19 / 10.11 | 14.19 / 13.47 | 8.48 / 8.34 | 87.37 / 66.29 |
| ba/sqlite/after | 17.4 / 10.97 | 13.68 / 10.87 | 22.66 / 16.55 | 15.13 / 11.98 | 116.26 / 76.74 |
| ba/sqlite/before | 11.39 / 9.59 | 7.5 / 6.72 | 13.07 / 12.39 | 12.04 / 11.93 | 82.32 / 66.44 |

Both pairs on both stores passed exact checks on 140 publication files
per comparison (excluding run rows), ordered request identities, per-request
validation and rendering counts and all cache counters in 17 journals.
The bounded trace compared 205 sampled events per run, including decisions,
outcomes, obligations and contexts. The four Boogie receipt contexts
correctly differed with the renderer fingerprint. These checks compare
identity within the supported scope, without claiming full trace coverage.

Each replay rendered 51 of 472 closed conditions, six of 63 provider
conditions and one of six record results. The restart needed zero new
renders for these families. Overall hits/misses were 552/76 for generation,
68/62 on disk and 406/73 for verdicts. Each run started 80 direct Z3
checks and one Boogie batch including controls. Local history supplied
156 rows. Package rows and certificate rechecks were zero.

Both stores rejected a changed live stdlib manifest. Separate paired
provider and invariant drivers each ran 26 verifications per store across
both binaries. Controls covered changed bodies, consumed contract,
compatible and failing replacements, target, ABI, nominal shape,
countermodels, rejected commit, rotated slots, corruption, loss,
environment and renderer. The altered prover environment repeated seven
provider solver checks and four record checks with zero new derivations.
A changed executable regenerated four provider and three record queries.

## Isolated verification with timing journals disabled

Whole replay CPU decreased for File and increased for SQLite. Wall moved
in opposite directions by run order on both stores. To isolate the warm
path after compilation, I ran one store at a time, with both daemons on
CPU 0 and independent copies of the AB publications. The first verification
of stdlib started 13 direct checks in each build in the changed process
environment. I excluded that setup pair from warm measurements. The
following six pairs per store alternated which build went first. All
24 warm verifications started zero direct Z3 or Boogie checks. Every pair
had equal cache counters.

| Store | Baseline median wall / CPU ms | Candidate median wall / CPU ms | Median within-pair change wall / CPU ms | Lower wall and CPU |
| --- | ---: | ---: | ---: | ---: |
| File | 3158.3 / 3120 | 3188.8 / 3130 | −31.6 / −15 | 4 of 6 |
| SQLite | 3264.7 / 3210 | 3218.7 / 3175 | −46.0 / −35 | 4 of 6 |

The median of paired differences can differ from the difference of
medians. File mean wall / CPU went from 3187.3 / 3130 to 3152.9 / 3098.3 ms.
SQLite means went from 3310.3 / 3273.3 to 3221.8 / 3186.7 ms.
I retained the bounded lookup change because the key step improved in
all four measured workloads and warm paired changes favored it on both
stores. The small samples and variance do not establish a general
end-to-end improvement. Receipt copy avoidance has no isolated speed
claim. Given the small measured cost of I/O, no batch index, new key
format, cross-request trust or additional durable cache was added.

Seven library validation tests, two receipt tests and three generation
store tests passed, including compatibility with the previous digest and
wire material, same spelling with different sidecars, bounded retention,
nested scopes, eviction, failed generation, collision and corruption.

## Reproduction

Use the optimized development settings in the [sequence report](implementation-069-sequence-generation.md)
for both revisions. Set base and candidate to absolute paths. From
draft/build/server run the following on Linux.

```sh
work=$(mktemp -d)
for s in file sqlite; do
  python3 -Bu tests/verification_generation_overhead.py "$base" "$candidate" "$work/ab" "$s" || exit 1
  python3 -Bu tests/verification_generation_overhead.py "$base" "$candidate" "$work/ba" "$s" --reverse || exit 1
  python3 -Bu tests/verification_provider_generation.py "$base" "$candidate" "$work/provider" "$s" || exit 1
  python3 -Bu tests/verification_record_generation.py "$base" "$candidate" "$work/record" "$s" || exit 1
  taskset -c 0 python3 -Bu tests/verification_generation_overhead.py "$base" "$candidate" "$work/ab" "$s" --warm-only || exit 1
done
cargo test --locked --features unified-conformance --lib -- proof_receipts:: proof_derivations::
(cd ../library && cargo test --locked --lib record_checks::)
```

This sequence avoids compilation during measurement. The concurrent
run above used CPU 0 for File AB, 1 for File BA, 2 for SQLite AB and 3
for SQLite BA. No full CI, floating optimization or certificate campaign
was run.
