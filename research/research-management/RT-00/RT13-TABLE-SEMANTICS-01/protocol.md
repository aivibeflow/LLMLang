# RT-00 RT13-TABLE-SEMANTICS-01 · Do distribution comparisons survive pairing?

[corpus-claim-evidence](../../registry/stage-0.json), Stage 0, prospective.
No measurements, normative changes or backend decision. The unit of
scope is the entire compiler-and-translation/RT-13 table cell of the
[frozen partition](../ARCHIVE-SEMANTICS-01/queues.tsv). Both criteria
stay open outside the cell.

* c3. Inventory the remaining claims across the pinned corpus, including reports without structural warnings.
* c4. For each claim, verify the source and record the evidence class, reproduction outcome, limits, falsifier and affected decisions.

## Population and question

Use 6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9, RT-13 tree
6393b81ebe53e38323cb3589cb5e18ae90c06952. The partition and baseline
[compiler ledger](../COMPILER-RESIDUAL-01/ledger.json) are read at
8dcafcc7ec42254cb58fc9852db5fe880ae87335. The [pins](pins.json)
bind all eight paths, blob IDs and byte sizes (436,198 bytes). No
warning, outlier, favorable sign or timing filter. Input preparation
read headers, path identities, published reports, configuration and
producer sources only. Earlier groups 52, 68 and 69 describe workload
validation and timing boundaries. A marginal median cannot establish a
paired advantage. The [previous archive study](../ARCHIVE-SEMANTICS-01/REPORT.md)
looked at linked provider behavior. This cell instead tests whether
timing and memory comparisons hold for the same trial, batch or module
ordinal. This matters when choosing a dispatch path or a JIT profile
for repeated LLMLang tasks.

|Source, input key and producer|Frozen roster|Recorded fields beyond coordinates|
|---|---|---|
|[Dispatch](../../../compiler-and-translation/RT-13/DISPATCH-TIMING-01/run.py), d|7 trials × 2 workloads × 5 adapters, seed 316, 70 intervals|524,288 calls, elapsed ns, checksum|
|[Fresh](../../../compiler-and-translation/RT-13/JIT-FRESH-PROCESS-01/measure.py), f37 and f75|2 seeds × 30 batches × 4 profiles, 240 children|process ns, JIT ns, child peak KiB|
|[Modules](../../../compiler-and-translation/RT-13/JIT-MATERIALIZATION-01/run.py), m followed by seed|Builds paused 20261125 and 31261125, concurrent 20261124 and 31261124, each 24 batches × 4 profiles × 31 modules, 11,904 timings|elapsed ns|
|[Shared rerun](../../../compiler-and-translation/RT-13/SHARED-LLVM-MODES-01/jit-fresh-process/config.json), s|Seed 37, 30 batches × 4 profiles, 120 children, fresh producer|process ns, JIT ns, child peak KiB|

This is 12,334 input rows. They provide repeated observations of
specific propositions. One row has no independent decision status.
All schedule fields are assertions about experimental membership.
Use the [design](design.py) to recover physical order, seeded
permutations, fixed calls and sample indices. Pair within a file only,
across profiles at the same ordinal. Exact membership IDs are file key
and trial (1–7), batch (0–29) or 31 × batch + sample, padded to four
digits after a slash. No cross-host, cross-seed or cross-condition
pairing. Preserve headers and reject extraneous or missing rows.

~~~mermaid
flowchart LR
  P[Eight CSV blobs] --> A[Schedule and column checks]
  A --> B[Marginal distributions]
  A --> C[Matched profile differences]
  P --> D[Independent SQLite joins and ranks]
  D --> E[Full evidence comparison]
  B --> E
  C --> E
  F[Four published reports] --> G[Check printed numbers and scope]
  E --> G
~~~

The independent route reconstructs membership before comparing numbers.
Printed values never supply missing observations.

## Registered semantic ledger

The following rules instantiate every subject and falsifier before
measurement. Record outcomes for every ID, including ties and failures.
Keep group, profile, metric, direction, domain, cited source, evidence
class, limits and affected decision in the result ledger. A source
alias reuses its ID. If a material table assertion escapes these rules,
record it as an uncovered gap and keep the cell open.

* R/file. Each file has its exact identity, schema and seeded physical
  schedule. A duplicate, omission, wrong seed, wrong position, wrong
  profile, wrong repetition count or extra column defeats provenance.
  Report every such failure before using any timing comparison.
* V/file/field. Every elapsed time and RSS value is positive. For fresh
  and shared children, process exceeds JIT time in every row. Report
  process minus JIT separately as outside, without assigning that
  residual to a library. Nonpositive observations defeat the relevant
  timing interpretation. Row order cannot prove actual scheduler order.
* K/workload/adapter. All seven timed checksums match the expected
  modular sum. Rebuild the two 256-case inputs from the original
  generator, including mixed seed 331. Invoke the [C receiver](../../../compiler-and-translation/RT-30/SHARED-C-RUNTIME-01/runtime.c)
  once per case and scale the packed sum by 2,048 modulo 2^64. Independently
  evaluate capability selection, rejection priority, signed update,
  state and event packing in Python. One differing checksum refutes
  aggregate preservation. Collisions remain possible. No individual
  adapter trace, warmup, process callback or hidden timing validity
  follows from this table.
* M/group/profile. Reconstruct all 58 distributions in 14 groups.
  Dispatch uses all-success and mixed-status. Fresh and shared each
  use process, jit, rss and outside. Builds-paused and concurrent
  each use first (sample zero) and later (samples 1–30). Pool both
  same-condition seeds only. Return n and ten times minimum, p10,
  median, p90 and maximum in the raw unit. Interpolate at
  (n−1) × percentile. A missing or different statistic defeats the
  corresponding descriptive summary. Preserve integer tenths until
  display. These bounds describe samples, not population uncertainty.
* P/group/left/right. Use every unordered profile pair in each group,
  lexicographically smaller label first. For 20 dispatch, 48 child
  and 24 module comparisons report the complete signed left minus
  right distribution summary and ordered negative, zero and positive
  memberships. Compare the sign of marginal median difference with the
  sign of paired median difference. A disagreement defeats transfer of
  median direction. Separately test strict dominance in that marginal
  direction. A tie or reversal defeats strict dominance. Equal marginal
  medians imply no predicted winner. Give the first counterexample and
  exact counts per comparison. There are 140 dispatch, 2,160 child and
  17,856 module comparisons, with repeated measures nested in processes.
  These are descriptive finite contrasts, without significance tests,
  independent-trial assumptions, throughput or causal claims.
* T/report/profile/metric/statistic. [review.py](review.py) joins the
  results to every table-derived numeric cell in the [dispatch](../../../compiler-and-translation/RT-13/RT-13-DISPATCH-TIMING-2026-11-25.md),
  [fresh](../../../compiler-and-translation/RT-13/RT-13-JIT-FRESH-PROCESS-2026-11-25.md),
  [materialization](../../../compiler-and-translation/RT-13/RT-13-JIT-MATERIALIZATION-LATENCY-2026-11-24.md)
  and [shared rerun](../../../compiler-and-translation/RT-13/RT-13-SHARED-LLVM-MODES.md)
  reports. Check 30 + 36 + 24 + 4 printed statistics in 34 cells
  (median and endpoints, or median only for shared). Divide by calls,
  1,000,000 ns/ms, 1,000 ns/µs or 1,024 KiB/MiB. Refute beyond half
  the last displayed unit, retaining exact differences at ties.
* I/interpretation. Separately test C, C++ and Rust absolute median
  gaps at most 1 ns/call versus direct and Go slower than direct for
  both workloads. For fresh process and RSS compare each Cranelift
  p90 with each ORC p10 for strict separation. For each phase compare
  both Cranelift profiles with both ORC profiles at each paused p10,
  median and p90 and each concurrent median. A non-strict ordering
  refutes the corresponding advantage. Do not attribute any difference
  to background load or generalize to another runtime.

Standalone SVGs, executable validation, JSON-only AOT and bitcode
observations and generator internals belong to different queues.
Compare relevant charts visually to the underlying tables where possible
and disclose missing rendering. This cell concerns recoverable CSV
propositions. It cannot verify unrecorded activity or close c3/c4.

## Execution and stopping

From a clean Linux checkout with the pins and Python 3.12, SQLite, Git
and a C17 compiler. These preparation commands exercise synthetic full
shapes and an unrelated direct C call, with no registered CSV reads.

~~~sh
D=research/research-management/RT-00/RT13-TABLE-SEMANTICS-01
python3 -B "$D/design.py" | cmp - "$D/pins.json"
python3 -B "$D/dev.py"
~~~

Only after verification of the published protocol SHA, record the shared
ref, clean revision, host and tool versions. Run once in order with
unused output paths. Preserve commands, wall time, stderr, stdout and
exit status even on failure. No network, retries or new timing trials.

~~~sh
timeout 120 python3 -B "$D/run.py" registered > tables.json
timeout 120 python3 -B "$D/check.py" registered tables.json > checks.txt
timeout 120 python3 -B "$D/review.py" registered tables.json > printed.json
~~~

[run.py](run.py) uses Python CSV, native dispatch, sorted integer
interpolation and keyed differences. [check.py](check.py) independently
reads Git blob IDs, parses flat ASCII, derives permutations by rejection
sampling, joins SQL rows and evaluates inclusive deciles. Shared
dependencies include Python's random generator, fixed profile order,
input records and Git. Require equality on the complete result and
rejection of missing, stale, renamed, altered median, duplicated,
reclassified sign and changed checksum controls. [dev.py](dev.py)
also corrupts the physical order and checks rounding controls. A checker
disagreement, malformed input, failed control or expired budget blocks
credit. Stop at the first failed command, preserve its diagnostic and
publish amendments before repeating. A valid reversal or discrepancy
is evidence against the specific claim and does not justify a rerun.
