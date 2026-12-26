# U135 fixed grammar work during package authentication

The [paired request trace](implementation-073-075-grammar.csv) compares
`8b8f30117b38cb94888be67a058db3ea6fc66c3f` (the preceding report used
the same executable) with `9b8c6370a68e049011a108ede909916b1770f385` on Linux x86-64.
Use the [record checks workload and commands](implementation-073-075-record-checks.md)
with this checkout's comparison script. Rust 1.85.1, release optimization
level 1, 256 codegen units. Binary SHA-256 digests were

* BASE `ee0c157bec0d9f4a94df234b6bea7cf7635296e57ad48dce854b15d245e7f035`
* CANDIDATE `25e5282cb866199e48f27556ef2f6407cf724176dc893b1480b0eabe704f7dab`

The same reconstructed stdlib, bootstrap_spg_framing and libc publications
cover 89/274 maintained functions and 86/262 implementations. Builtin and
syscalls are prerequisites. This sample excludes the unavailable full
composed store. The [libm UNKNOWN](implementation-073-075-maintained-cache.md#paired-libm-checkpoint)
stands without another retry.

## Scope

Checking a named signature can try many large, fixed source templates.
The candidate tokenizes each distinct built-in template on first use in
one synchronous request. Both matching and rendering clone tokens keyed
by the entire static template string. Only finite grammar constants can
enter this map. The caller's text is parsed every time. Each attempted
match has fresh captures and each render uses its own bindings. A nested
request gets a separate scope. Outside the scope templates parse as before.

No package bytes, selected projections, signature checks, match outcomes,
receipt interpretations or proof decisions are added to the cache. Every
live read, digest comparison, membership walk, toolchain, premise and
evidence check and pre-commit replacement check remains in place.

## Measurements

One simultaneous pair in fresh directories per store, SQLite then File.
All times below are seconds. CPU is server CPU at 10 ms resolution and
excludes child solvers. Load is inclusive load-package-tables wall time.
Imports, opens and pin reapplications precede the first verify. Restart
means verify after a new daemon and reopen. Package totals sum first and
warm verify, commit and restart. All includes prerequisites, opens,
reopens and apply. Daemon startup and inventory inspections are untimed.

| Store | Sample | Base wall | New wall | Base CPU | New CPU | Base load | New load |
|---|---|---:|---:|---:|---:|---:|---:|
| sqlite | framing apply | 7.75 | 5.28 | 7.71 | 5.27 | 1.50 | 1.23 |
| sqlite | framing cold | 15.74 | 10.53 | 15.44 | 10.19 | 1.78 | 1.18 |
| sqlite | framing warm | 15.17 | 9.30 | 15.06 | 9.26 | 2.09 | 1.10 |
| sqlite | framing commit | 16.92 | 11.77 | 16.87 | 11.72 | 2.78 | 2.11 |
| sqlite | framing restart | 14.11 | 7.95 | 14.03 | 7.90 | 1.25 | 0.91 |
| sqlite | framing reopen | 2.05 | 1.76 | 2.02 | 1.75 | 1.54 | 1.00 |
| sqlite | stdlib | 15.75 | 10.42 | 15.58 | 10.22 | 0.53 | 0.43 |
| sqlite | bootstrap_spg_framing | 61.94 | 39.55 | 61.40 | 39.07 | 7.90 | 5.29 |
| sqlite | libc | 5.46 | 6.80 | 4.15 | 5.06 | 0.10 | 0.18 |
| sqlite | total | 83.15 | 56.77 | 81.13 | 54.35 | 8.53 | 5.90 |
| sqlite | apply only | 9.18 | 6.64 | 9.13 | 6.62 | 1.62 | 1.35 |
| sqlite | all | 123.91 | 88.43 | 120.86 | 84.97 | 16.57 | 13.05 |
| file | framing apply | 8.47 | 5.58 | 8.43 | 5.55 | 1.59 | 1.12 |
| file | framing cold | 15.02 | 11.38 | 14.59 | 11.06 | 1.40 | 1.53 |
| file | framing warm | 18.83 | 8.39 | 18.74 | 8.36 | 2.16 | 1.25 |
| file | framing commit | 25.70 | 12.05 | 25.53 | 11.99 | 3.88 | 2.70 |
| file | framing restart | 17.10 | 13.03 | 17.04 | 12.99 | 1.54 | 2.22 |
| file | framing reopen | 2.80 | 2.50 | 2.78 | 2.48 | 2.20 | 1.52 |
| file | stdlib | 16.25 | 11.56 | 15.92 | 11.21 | 0.49 | 0.36 |
| file | bootstrap_spg_framing | 76.65 | 44.84 | 75.90 | 44.40 | 8.99 | 7.69 |
| file | libc | 7.08 | 8.20 | 5.47 | 5.40 | 0.11 | 0.13 |
| file | total | 99.98 | 64.60 | 97.29 | 61.01 | 9.59 | 8.18 |
| file | apply only | 10.33 | 6.63 | 10.26 | 6.59 | 1.94 | 1.21 |
| file | all | 148.09 | 100.19 | 144.21 | 95.43 | 18.72 | 15.15 |

The summed server CPU fell 29.7% on SQLite and 33.8% on File. Most of
the change occurs in framing, which used 329,891 of 388,074 template
lookups per store. Warm framing alone used 46,690 lookups and 45 parses.
Warm stdlib used 7,011 and 45. Warm libc used **zero**. Across all
requests per store, 790 template parses left 387,284 hits. The baseline
parsed at every replaced call site. It lacks the seven new timers, so
zeros there in the CSV mean unavailable. Inclusive wall times overlap.

| Operation | Calls per store | SQLite base → new (s) | File base → new (s) |
|---|---:|---:|---:|
| Dump scan | 1,224 | 7.739 → 6.732 | 8.750 → 7.778 |
| Stored graph | 72 | 6.650 → 4.208 | 7.721 → 5.086 |
| Read index | 1,224 | 0.049 → 0.114 | 0.056 → 0.063 |
| Read receipt | 577 | 0.019 → 0.024 | 0.016 → 0.020 |
| Decode receipt | 433 | 0.005 → 0.005 | 0.005 → 0.007 |
| Derive selected manifest | 505 | — → 0.234 | — → 0.243 |
| Parse selected manifest | 622 | — → 0.149 | — → 0.151 |
| Parse signature | 110,041 | — → 1.969 | — → 2.254 |
| Check named signature | 49,151 | — → 13.928 | — → 16.387 |
| Parse named form | 13,575 | — → 5.762 | — → 6.618 |
| Lookup template | 388,074 | — → 0.152 | — → 0.158 |
| Parse template | 790 | — → 0.123 | — → 0.096 |

All 13 pre-existing storage event counts match request by request,
including 72 manifest reads, 104,525 logical content digests, 1,248
function validations and 20,452 exact function reuses per store.
Checking named signatures, including deserialization, remains a much
larger measured cost than interpreting receipts or selected manifests.

## Regressions and shorter control

All four libc phase wall times rose on both stores. SQLite warm libc
rose from 0.998 to 1.454 s and File from 1.061 to 1.461 s. File libc CPU
was nearly flat in aggregate. Other adverse observations include File
stdlib reopen (0.941 to 1.665 s), SQLite stdlib reopen (0.572 to 0.598 s)
and SQLite framing open (3.086 to 3.277 s). File framing restart load
increased despite lower end-to-end time.

For the [shorter control](implementation-073-075-grammar-control.csv),
run the same commands in new directories with `--reapply stdlib libc`
and launch CANDIDATE first in each simultaneous pair. Keep BASE first
in the comparator. This drops framing from the catalog and changes the
relative scheduling of libc. Compare within each pair.

| Store | Sample | Base wall | New wall | Base CPU | New CPU | Base load | New load |
|---|---|---:|---:|---:|---:|---:|---:|
| sqlite | stdlib | 16.04 | 12.25 | 15.83 | 11.86 | 0.61 | 0.45 |
| sqlite | libc | 4.24 | 4.20 | 2.25 | 2.18 | 0.12 | 0.09 |
| sqlite | total | 20.28 | 16.45 | 18.08 | 14.04 | 0.73 | 0.54 |
| sqlite | apply only | 1.61 | 1.12 | 1.60 | 1.11 | 0.15 | 0.13 |
| sqlite | all | 29.06 | 23.56 | 25.80 | 20.05 | 1.51 | 1.10 |
| file | stdlib | 13.46 | 8.23 | 13.23 | 8.04 | 0.60 | 0.32 |
| file | libc | 4.29 | 3.76 | 2.47 | 2.10 | 0.17 | 0.12 |
| file | total | 17.76 | 11.99 | 15.70 | 10.14 | 0.77 | 0.44 |
| file | apply only | 1.33 | 0.59 | 1.33 | 0.59 | 0.15 | 0.09 |
| file | all | 26.92 | 17.28 | 23.54 | 14.67 | 1.51 | 0.92 |

The shorter control again favors stdlib. Libc is nearly flat on SQLite
and faster on File here. These single pairs share machine resources,
and the two arms can reach different phases at different times. They
do not establish a consistent libc improvement or isolate the cause of
the primary regression. In the control each arm per store used 11 direct
Z3 starts at import and three plus one Boogie batch on first verify.
Warm, commit and restart each recorded 38 verdict hits without misses
or solver starts. Restart used nine disk generation hits.

## Checks and proof work

The comparator found identical recorded semantic fields, statuses, versions,
projection and dependency digests, cache statistics and journal solver starts
between arms and stores. Verification remained PARTIALLY_VERIFIED.
Per arm per store in the three-package run, imports used 11 direct Z3 starts.
Apply had none. Counts for the other phases across the three packages were

| Phase | Generation hit/miss | Disk hit/miss | Verdict hit/miss | Local rows | Direct Z3 | Boogie batches |
|---|---:|---:|---:|---:|---:|---:|
| First verify | 15/8 | 0/5 | 54/58 | 0 | 55 | 1 |
| Warm verify | 20/0 | 0/0 | 112/0 | 52 | 0 | 0 |
| Commit | 20/0 | 0/0 | 112/0 | 52 | 0 | 0 |
| Restart verify | 14/9 | 11/0 | 115/0 | 52 | 0 | 0 |

There were no package rows or certificate rechecks in this workload.
The separate package certificate control observed two package hits and
18 sequence solver checks in cold stdlib.

The candidate passed 423 library unit tests, 38 graph, 11 persistence,
41 unified profile and 78 focused server tests, including concurrent
import and commit against the same predecessor. The new grammar test
changes captured names, rejects an altered operator, retries valid input
and checks two independent scopes. The six public scripts for generation,
reuse, certificates, package certificates, guards and reachability passed.
The selected repin platforms control passed on both stores with matching
refinement context and three stale cases each, including coverage for
provider changes, damaged or missing dumps, index mutation and invalid
receipts. On both arms and both stores the reopened evidence control
observed 1 direct Z3 start cold, 0 with damaged ordinary proof and valid
local evidence, 1 after damaging both and 1 after removing both despite
the retained VERIFIED row.
