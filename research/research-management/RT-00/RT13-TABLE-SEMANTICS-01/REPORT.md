# RT-00 paired timing and memory comparisons in all eight RT-13 tables

**RT13-TABLE-SEMANTICS-01 · [corpus-claim-evidence](../../registry/stage-0.json)**

The direction of the difference between profile medians agreed with the
median paired difference for **92 of 92** contrasts. Only **63 of 92**
kept that direction strictly at every matched coordinate. All 94 printed
statistics agreed within the registered rounding tolerance. These findings
complete the registered RT-13 table cell. Both global criteria remain open.
No backend selection or normative change follows.

## Why the difference matters

Consider later modules under concurrent builds. Cranelift speed took
less time than LLVM O0 at 1,431 of 1,440 matched coordinates, but more
at nine. Its paired median advantage was 736.762 microseconds.
Against LLVM O3 the split was 1,437 to three. The first reversal for
both comparisons was m20261124/0081 (batch 2, module 19, zero-based).
A smaller typical latency does not guarantee a faster invocation in
an LLMLang host. Dispatch also shows reversals. In the all-success
workload C took longer than C++ in five trials and less in two,
starting with a counterexample in trial one.

|Domain|Profile contrasts|Matching median signs|Strict throughout|
|---|---:|---:|---:|
|Dispatch, success and mixed|20|20|13|
|Fresh processes, four metrics|24|24|18|
|Shared rerun, four metrics|24|24|17|
|Paused builds, first and later|12|12|9|
|Concurrent builds, first and later|12|12|6|

The comparisons use 20,156 matched coordinates across metrics and pairs.
Samples share processes, modules, builds and hosts. No independence,
significance, general throughput, causal attribution or bound on future
performance is inferred. Pairing controls the recorded ordinal only.

~~~mermaid
flowchart LR
 A[Eight tables and 12334 rows] --> B[58 distributions]
 A --> C[92 paired contrasts]
 B --> D[92 matching median signs]
 C --> D
 D --> E[63 strictly ordered]
 D --> F[29 with exceptions]
 B --> G[94 printed statistics within tolerance]
~~~

The two median calculations use the same observations in different
orders of operations. The stricter test compares every paired observation.

## Material claims and limits

The [ledger](ledger.json) instantiates all seven families defined by the
[protocol](protocol.md#registered-semantic-ledger). Each key identifies a
subject and predicate family. Related statistics share a record. These
keys give coverage coordinates rather than a count of independent claims.
[Source pins](pins.json) and [producer and report links](protocol.md#population-and-question)
locate the original evidence at 6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9.
The ledger uses the protocol's units, decisions, counterexamples and
limits as follows.

|Family|Observation and source check|Decision boundary and falsifier|
|---|---|---|
|R, 8 files|All 12,334 rows matched both schedule reconstructions. Entries give row count and SHA-256.|Any missing, extra or misordered row defeats roster identity. No proof of execution chronology.|
|V, 17 file-field checks|Every recorded duration and RSS was positive. All 360 child durations exceeded inner JIT time. Entries give the checked denominator.|Zero or negative invalidates the timing interpretation. Outside time includes multiple stages.|
|K, 10 workload and adapter combinations|All 70 checksums matched C receiver execution and independent Python state and event packing. Entries give trials and expected integer.|A difference rejects aggregate preservation. Collisions and individual historical calls remain unchecked.|
|M, 58 distributions|Direct ranks matched independent inclusive quantiles for every profile.|A rank discrepancy defeats the associated descriptive comparison. No population estimate.|
|P, 92 contrasts|All median signs agreed. Each of 29 failed dominance claims has a first witness and exact negative, equal and positive counts.|One tie or reversal defeats strict dominance. No marginal median ties.|
|T, 94 statistics|Each printed value, recomputation and tolerance verdict is recorded. No rounding discrepancy.|An error beyond half the final unit would require report correction. Rounded labels cannot decide rank ties.|
|I, 48 interpretation tests|All eight dispatch tests, eight fresh separation tests, 24 paused percentile comparisons and eight concurrent median comparisons passed.|Larger gaps or failed order would narrow the corresponding performance recommendation. No target transfer.|

M and the [raw results](raw/tables.json) use count followed by minimum,
p10, median, p90 and maximum in tenths of ns or KiB. P subtracts the
right profile from the left. Its raw sign lists contain every member ID.
I stores signed differences in the same scaled units followed by verdict.
Dispatch compares adapter minus direct over 524,288 calls. C, C++ and
Rust each stayed within 1 ns/call of direct by median on both workloads.
Go was slower on both. For JIT the index suffixes 2, 3 and 4 mean p10,
median and p90. Each Cranelift p90 was below both ORC p10s for fresh
process duration and peak RSS. Each Cranelift profile was faster at the
three corresponding paused percentiles and concurrent medians in both
phases. These ranks allow individual reversals as shown above.

The [printed comparisons](raw/printed.json) cover 34 cells across four
reports. Visual inspection of the two archived JIT PNGs and the dispatch
and shared SVGs agreed on broad ordering and visible dispatch labels.
The SVG command-line delegate was unavailable, so the original SVGs
were rendered through librsvg. No pixel-level or boxplot whisker audit
was attempted. The shared chart's AOT panel draws from a different queue.

## Provenance, independent check and reproduction

[PR 1102](https://github.com/aivibeflow/LLMLang/pull/1102) matched the
clean local checkout at f4553436563820b2cc6cac5e64671a258b2ce10a, tree
575eb5966bb5622950c261432b1a829fcc62cdda, before observation.
[Execution record](raw/run.json) preserves the live ref, tool versions,
commands, start times, exits, costs and hashes. One pass per command,
120 s limit each, no amendment or retry. The producer took 2.220236906 s,
checker 2.133789552 s and printed review 0.829442061 s, together
5.183468519 s excluding setup and reporting. Each exited zero with empty
[producer](raw/run.stderr), [checker](raw/check.stderr) and
[review](raw/review.stderr) error streams.

The checker read blobs independently, reconstructed schedules, evaluated
receiver outcomes, joined matched keys in SQLite and checked complete
memberships and statistics. It [rejected seven mutations](raw/checks.txt).
Both methods depend on archived observations, Git, Python randomness and
the frozen profile definitions. The printed comparison uses those checked
values. The historical JITs and host adapters were not executed afresh.
The new C calls check packed receiver results only.

For a separate reproduction use the [registered commands](protocol.md#execution-and-stopping)
at the published protocol SHA. To reindex preserved outputs alone from
the repository root at this report revision, run

~~~sh
D=research/research-management/RT-00/RT13-TABLE-SEMANTICS-01
python3 -B "$D/ledger.py" | cmp - "$D/ledger.json"
~~~

**c3 and c4 remain open.** All CSV columns in this cell have a
disposition, including timing fields, checksums and experimental
coordinates. No further distinct in-scope table assertion was identified.
The review cannot establish unrecorded warmups, callback correctness,
actual scheduling, or historical machine provenance. The remaining cells
of the [partition](../ARCHIVE-SEMANTICS-01/queues.tsv) retain their
earlier scope. Next check the two optimized LLVM containers in the same
direction against their producers and original read-occurrence claims.
