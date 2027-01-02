# ADR-073/074/075 large-SPG scale measurements (2026-12-15)

**Study:** `unified-spg-scale`

Experiment **LARGE-SPG-SCALE-01** covers plan item 135 ("Test large SPGs") at base revision `9e34bcd4` on `implement/adr-073-075-bigspg`.

The registry preserves the historical measurements and leaves the broader stage-memory criterion open. The [stage RSS protocol](LARGE-SPG-SCALE-01/protocol.md) defines the read-only follow-up and its limits.

Status: bounded measurements, each campaign on one host. The study supplies scale evidence for plan item 135.

## Problem and objective

Plan item 135 requires scale evidence for five large-SPG surfaces: building and rebuilding the BodyIndex, computing the VersionHash, the dependency closure, migration, and package snapshot resolution, with time and memory results saved as machine-readable data. Before this study every suite ran small fixtures (one to three functions per package) and nothing measured time or memory over a large SPG.

The objective is a reproducible measurement harness over one deterministic parameterized fixture generator, one measured run per scale point per surface, and machine-readable saved results with a chart script — assertions on correctness at scale, never on time (a time assert would be a flake by construction).

## Scope and mechanism

The five surfaces split by crate boundary:

| Surface | Entry point | Suite |
|---|---|---|
| BodyIndex build and rebuild | `llmlang_spg::semantic_identity::FunctionIndex::rebuild` over the N admitted function rows | library |
| VersionHash | `llmlang_spg::selected_manifest::SelectedManifest::version_hash` over the projected N-member publication | library |
| Dependency closure | graph admission (`Graph::from_named_package`), the worklist membership projection (`selected_manifest_from_graph`) and its validation (`validate_membership_closure`) | library |
| Package snapshots | `llmlang_spg::save` / `llmlang_spg::load` plus `unified_snapshot_id` re-derivation | library |
| Migration | the production offline migrator `llmlang_server::Server::migrate_unified_copy` over a published legacy package with N functions | server (e2e) |

The migration lives in the server crate. It authors a legacy-profile package with N functions through the public workspace API, calls workspace verification with the configured verifier toolchain, publishes the binding version, then runs the production migrator offline.

The fixture generator is deterministic by construction: bodies, contracts, interfaces and pins derive from the index and the seed through exact integer formatting; no random source participates. Two calls with one `(N, seed)` pair author the same package bit for bit (`fixture_generation_is_deterministic_per_seed`). The unified fixture is one call chain: the selected entry direct-calls its successor through the exact reference with the callee's provided contract as the required contract, the last function returns a seeded literal, and the package carries one interface, one exact structure revision, one static variable over it and one native-package import slot. The closure from the single entry root must therefore reach all N implementations and all N contracts — completeness is the assert, not an assumption.

```mermaid
flowchart LR
    subgraph generator["Deterministic fixture generator (seed, N)"]
        F["large_unified_fixture<br/>(library test)"]
        L["author_legacy_package<br/>(server test)"]
    end
    subgraph library["Library suite (large_spg_scale.rs)"]
        F --> G["Graph admission"]
        G --> P["Closure projection"]
        P --> V["Closure validation"]
        P --> H["VersionHash"]
        F --> B["BodyIndex rebuild ×2"]
        F --> S["Snapshot save"]
        S --> LD["Snapshot load + identity"]
    end
    subgraph server["Migration suite (large_spg_migration.rs, e2e)"]
        L --> W["verify_workspace"]
        W --> C["commit_workspace"]
        C --> M["Server::migrate_unified_copy"]
        M --> ML["Migrated package load + identity"]
    end
    library --> J["JSON Lines records<br/>(stages_ns, peak RSS)"]
    server --> J
    J --> A["large_spg_scale.py<br/>aggregation + machine info"]
    A --> D["samples.json"]
    D --> P2["plot.py"]
    P2 --> CH["scale.png"]
```

The measurement pipeline: both Rust suites journal one JSON Lines record per run (stage timings and the process peak RSS); the Python harness runs each suite at every scale point, wraps each run into the existing `LLMLANG_TIMING_JOURNAL` diagnostics, aggregates the records with the machine description, the source revision, the tool versions and the exact commands into `samples.json`, and the colocated `plot.py` renders the committed chart.

## Artifacts and reproduction

| Artifact | Path |
|---|---|
| Library suite and fixture generator | `draft/build/library/tests/large_spg_scale.rs` |
| Migration suite | `draft/build/server/tests/large_spg_migration.rs` |
| Harness (runs + aggregation) | `draft/build/server/tests/large_spg_scale.py` |
| Machine-readable data (committed) | `research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01/samples.json` |
| Chart script | `research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01/plot.py` |
| Chart (committed) | `research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01/scale.png` |

For both historical suites, use the [two-suite driver](https://github.com/aivibeflow/LLMLang/blob/56f98bdf50dc4c5d5bcbc06c9cf83b4a736cf30a/draft/build/server/tests/large_spg_scale.py)
at `56f98bdf5`. Keep new samples and charts outside the published study.
The harness sets `DOTNET_ROOT` and `BOOGIE` defaults for verification.

```sh
out=$(mktemp -d)
python3 draft/build/server/tests/large_spg_scale.py --out "$out/samples.json"
cp research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01/plot.py "$out/"
python3 "$out/plot.py"
```

The committed `samples.json` records: revision `9e34bcd4`, seed `0`, run profile `cargo test --locked --release`, host `1.vm-adtech.yurial-dev.rc.adcld.ru` (kernel 6.8.0-94-generic), CPU Intel Xeon Gold 6338 @ 2.00 GHz, 32 logical CPUs, ~121.8 GiB memory, rustc/cargo 1.95.0, Python 3.12.3, and the exact cargo command per sample. Verification used Boogie from `~/.dotnet/tools/boogie` with `DOTNET_ROOT=~/.dotnet` and system Z3 4.8.12 on `PATH`.

### Stage RSS observation harness

The test-only [marker recorder](../../../draft/build/library/tests/support/large_spg_markers.rs)
records Linux monotonic boundaries and optionally copies the saved package after the last stage.
The [observer](LARGE-SPG-SCALE-01/observe_stage_rss.py) reads the test process and eligible verifier
processes through `/proc`. The separate [checker](LARGE-SPG-SCALE-01/check_stage_rss.py)
reassigns raw reads by bracket and the [package audit](https://github.com/aivibeflow/LLMLang/blob/56f98bdf50dc4c5d5bcbc06c9cf83b4a736cf30a/draft/build/library/tests/large_spg_package_audit.rs)
reads back the persisted fixture in its own process. The [roster runner](LARGE-SPG-SCALE-01/run_stage_rss.py)
gates collection on checked controls, pairs the saved package identities, and retains raw journals.
The protocol records the scope and budgets. The harness was published at `17c5cb57…` before workload collection.

```sh
# Use a fresh directory, the published harness revision, and its release test executables.
python3 -B "$harness/stage_rss_controls.py" --collect --output "$work/controls.json"
python3 -B "$harness/check_stage_rss.py" --controls "$work/controls.json"
python3 -B "$harness/run_stage_rss.py" --harness-revision "$harness_revision" \
  --library "$library_exe" --migration "$migration_exe" --audit "$audit_exe" \
  --observer "$harness/observe_stage_rss.py" --checker "$harness/check_stage_rss.py" \
  --scratch "$work" --controls "$work/controls.json" --out "$work/campaign"
```

### Stage RSS observations on Linux x86-64

On 2026-12-20, the registered protocol `d8022779…` ran three paired rounds
at each of the six fixture sizes. The workload binaries used the locked
implementation `a5f28110…` and harness `17c5cb57…`. The campaign driver was
`82f2fe4c…`. The environment exposed five logical CPUs of an AMD EPYC 9V74,
a 16 GiB memory limit, 4 KiB pages, and Linux 6.18.64. The build used
Rust and Cargo 1.85.1. The verifier environment resolved Boogie 3.5.5.0
with .NET 8.0.34, and Z3 4.13.3. The raw run headers carry executable
digests and the exact commands and sampling intervals.

All 36 fixture invocations and independent package audits succeeded. The
audits agreed on table counts, selected VersionHash and entry identity
within all 18 pairs. The runner initially expected the audit prefix at
the beginning of its output line. Rust's test harness prefixed the line
with the test name. The raw archive retains those initial parser failures.
The replay reads the same successful audit lines, checks artifact digests,
and recomputes read attribution and pair status. No measurement was repeated.

The controls observed a 65,544 KiB increase during the first allocation
and 8,192 KiB in the second. The helper increased by 49,160 KiB with a
zero increase in its parent. The pulse created an independently observed
16,384 KiB increase between two samples that missed it. The checker
rejected both a reading carried forward from the earlier stage and a
bracket crossing a stage boundary.

| Suite and generated functions | Stage with highest median sampled RSS | Sampled maximum, median [observed range] (KiB) | Control process HWM, median [observed range] (KiB) |
| --- | --- | ---: | ---: |
| Library, 100 | Package load | 12,876 [12,556–13,188] | 12,916 [12,868–13,348] |
| Library, 1,000 | Package load | 58,372 [58,332–58,488] | 58,040 [57,900–58,316] |
| Library, 5,000 | Package load | 259,648 [259,164–259,656] | 259,652 [259,608–259,656] |
| Migration, 100 | Migrated load | 30,904 [30,764–31,360] | 31,044 [30,888–31,788] |
| Migration, 2,000 | Migration | 191,856 [191,496–191,952] | 191,444 [190,816–191,476] |
| Migration, 5,000 | Migration | 445,544 [445,304–445,836] | 446,184 [445,828–446,900] |

The table uses three observations per cell. Sampled maxima are lower
bounds on process RSS as reported by Linux during the marked interval.
The control high-water mark is a separate whole-process metric. Of the
54 stage-and-size cells, 46 were sampled in all three attempts, one in
two, four in one, and three in none. The unsampled cells were closure
projection, VersionHash and package equality at library size 100. The
[aggregate](LARGE-SPG-SCALE-01/stage-rss-data/stage-rss.json) includes
every stage, sample counts, and the maximum gaps between observations.

The environment returned `ENOENT` for `/proc/<pid>/task/<tid>/children`,
including for a separate live-process check. The migration observations
therefore have zero attributed Boogie or Z3 samples. The helper control
used a known PID. Its result establishes isolation for attributed reads
and leaves helper discovery in this environment unresolved. Study
criterion `c1` remains open for those helpers and uncovered stages.
The [helper discovery amendment](LARGE-SPG-SCALE-01/helper-discovery-protocol.md)
specifies a bounded read-only process ancestry fallback for a follow-up.
The protocol separately limits the inference about allocations, other
graph shapes, full rescans, stores and concurrent work.

[Library](LARGE-SPG-SCALE-01/stage-rss-data/stage-rss-library.png) and
[migration](LARGE-SPG-SCALE-01/stage-rss-data/stage-rss-migration.png)
charts show the first sample and sampled maximum for each stage. Whiskers
span observed min–max. The count below each size gives coverage out of
three. A diamond in a separate panel shows the original control metric.

Replay the committed [raw archive](LARGE-SPG-SCALE-01/stage-rss-data/campaign.tar.gz)
and regenerate the aggregate and charts with Python 3.12 and Matplotlib 3.10.8.
The raw archive contains the original campaign journal and compressed
controls, fixture logs, package audits, marker journals and read brackets.

```sh
harness=research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01
work=$(mktemp -d)
tar -xzf "$harness/stage-rss-data/campaign.tar.gz" -C "$work"
python3 -B "$harness/recheck_stage_rss.py" "$work/campaign/campaign.jsonl" --output "$work/rechecked.jsonl"
python3 -B "$harness/summarize_stage_rss.py" "$work/rechecked.jsonl" \
  --output "$work/stage-rss.json" --charts "$work"
cmp "$work/stage-rss.json" "$harness/stage-rss-data/stage-rss.json"
```

### Follow-up verifier process discovery

The migration-only follow-up used the amended limits at `47367616…`
and the separate observer implementation `4008cb17…`. The [original
failed control](LARGE-SPG-SCALE-01/stage-rss-data/helper-initial-controls.json)
retains the first attempt with its smaller limits. The amended controls
found the indirect helper, excluded its identical off-tree decoy, and
rejected stale ancestry, changed roles and crossing read brackets. The
observed 49,160 KiB helper increase agreed with the independent live read.
Its parent increased by 4 KiB.

All nine pairs completed and passed the saved-package and stage checks
using the same binary and verifier tool identities as the first campaign.
In 8,398 discovery sweeps the checker found zero candidate verifier
processes and attributed zero readings to Boogie or Z3. The controls
exercise the discovery mechanism. The workload outcome describes the
observed subset and leaves the underlying invocation census unresolved.

An independent source trace at the exact implementation revision explains
the expected workload route. The migration fixture authors literal I64
returns under one empty contract, with zero call obligations and no other
verification jobs. Its entry point bypasses the portable provider fast
path. The ordinary planner sees no ruled contract, refinement, dependency,
legacy total scalar wrapper, unified package call or proof narrowing that
would create a solver job. It returns `NO_OBLIGATIONS` before invoking a
solver backend, and `commit_workspace` repeats that verification path.
The saved package audits also record zero contract rules, obligations and
verification runs. The campaign probes tool identities before measurement.
The source trace explains the expected lack of solver calls independently of
the sampled process observations. [Fixture](https://github.com/aivibeflow/LLMLang/blob/a5f281104e367bb13d2d644b0a1e0d1b3d683dce/draft/build/server/tests/large_spg_migration.rs#L84-L128)
· [Job planning](https://github.com/aivibeflow/LLMLang/blob/a5f281104e367bb13d2d644b0a1e0d1b3d683dce/draft/src/server/lib.rs#L3038-L3119)
· [Early return](https://github.com/aivibeflow/LLMLang/blob/a5f281104e367bb13d2d644b0a1e0d1b3d683dce/draft/src/server/lib.rs#L3330-L3367)

| Generated functions | Checked pairs | Sweeps | Sweeps limited | Missed helper deadlines | Missed test-PID deadlines |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 3 | 99 | 0 | 0 | 116 |
| 2,000 | 3 | 2,309 | 20 | 58 | 3,859 |
| 5,000 | 3 | 5,990 | 23 | 57 | 8,264 |

The [discovery summary](LARGE-SPG-SCALE-01/stage-rss-data/helpers/helper-rss.json)
records zero covered attempts for each role and stage, with the scheduler,
limit and omission counts. The [separate parent RSS aggregate](LARGE-SPG-SCALE-01/stage-rss-data/helpers/parent-rss.json)
preserves the results obtained with the changed discovery overhead. The
original parent measurements retain their original scope. A table conveys
the missing helper coverage without plotting an RSS series at zero.

Replay the [follow-up raw archive](LARGE-SPG-SCALE-01/stage-rss-data/helpers/campaign.tar.gz)
with the same checker used above. In the aggregation step supply
`--output "$work/parent-rss.json" --helpers "$work/helper-rss.json"`
to regenerate both committed JSON files. The archive includes the control
record and the serialized matched attempts. Study criterion `c1` remains
open for helper RSS in a fixture that generates solver jobs and for the
original uncovered parent stages.

## Historical whole-process measurements

Single-run wall-clock observations, one run per point, release profile; times are milliseconds, RSS is the test process high-water mark. These are measured values; no value below is an estimate or interpolation.

Library suite (unified fixture, N functions):

| N | BodyIndex build | BodyIndex rebuild | VersionHash | Graph admission | Closure projection | Closure validation | Snapshot save | Snapshot load + identity | Peak RSS (MiB) |
|---|---|---|---|---|---|---|---|---|---|
| 100 | 7.0 | 8.8 | 0.4 | 9.2 | 0.2 | 2.0 | 18.4 | 32.1 | 10 |
| 1000 | 80.5 | 89.1 | 3.7 | 93.5 | 3.4 | 16.6 | 178.0 | 262.7 | 45 |
| 5000 | 477.2 | 403.8 | 24.5 | 429.1 | 23.0 | 78.0 | 680.8 | 1091.7 | 203 |

Migration suite (legacy package with N functions + 1 parameterless entry, e2e):

| N | Legacy authoring (change set) | Verification (Boogie/Z3) | `migrate_unified_copy` | Migrated load + identity | Peak RSS (MiB) |
|---|---|---|---|---|---|
| 100 | 50.6 | 26.9 | 211.5 | 16.0 | 23 |
| 2000 | 1119.9 | 567.4 | 6205.3 | 343.7 | 146 |
| 5000 | 2680.3 | 1429.3 | 35648.4 | 613.0 | 340 |

![Measured stage time against fixture scale](LARGE-SPG-SCALE-01/scale.png)

The chart plots every measured point; both panels are log-log. Reading: all library surfaces scale near-linearly in N (approximately parallel lines through two decades); the migration stage grows slightly super-linearly (about N·log N work over the staged tree copy, the per-function conversion and the staged reload); the Boogie/Z3 verification stage stays under 1.5 s even at 5000 distinct trivial obligations because one `verify_workspace` lowers the whole program into one Boogie run. The full committed suite run (six points plus builds) takes about one minute, inside the suite budget.

Correctness at scale (asserted every run, never time):

- BodyIndex rebuild equality: two `FunctionIndex::rebuild` calls over the same N rows produce identical indexes, and every implementation stays a candidate under its own body hash.
- Closure completeness: the single entry root reaches all N implementations and all N contracts; the re-projected manifest equals the stamped publication projection.
- VersionHash stability: the hash re-derives from the projection and is invariant under reversing every member list (order independence).
- Snapshot identity: the loaded tables equal the saved tables and `unified_snapshot_id` re-derives; the migrated snapshot carries all N+1 functions with their seeded literals and its identity re-derives from the stored tables.

## Measured format boundary

While pushing the fixture scale the study hit a hard storage boundary, not a performance one: the stored publication's self-verifying VERSIONS row carries the full selected-manifest projection, and one SPG record is capped at 1 MiB (`MAX_RECORD`, `draft/src/library/spg.rs`). With this fixture shape the save refuses between N=5900 (saves) and N=6000 (record exceeds byte limit) functions. This is a measured property of the current unified storage layout at this fixture shape, not a general membership limit: a publication with more members needs either a changed record layout or a projection that does not inline the whole manifest into one row. The measurement points stay inside the limit; the boundary is recorded here so the next scale increment starts from it.

## Limitations

- Single-run observations on one shared machine: no repetition statistics (median/p10/p90) are recorded, so run-to-run variance is not bounded by this study. The near-linear two-decade curves make gross regressions visible; percent-level claims need repeats.
- The fixture shape is one call chain with one contract per function, one interface, one structure and one static variable. Wider shapes (many interfaces, deep contract rule trees, many static variables, dependency graphs across packages) are not measured.
- Memory is the whole-process VmHWM at the end of a run, coarse by design; per-stage memory attribution would need allocator instrumentation.
- The migration verification stage covers trivial scalar obligations only; heavy verification bodies would dominate and are out of scope for a scale fixture.
- Debug-profile numbers are deliberately not reported: the committed data is release-profile only.

## Binary snapshot text projection follow-up

The preceding repeated library measurements found that snapshot save and
load accounted for more time than the two BodyIndex passes on the measured
chain. Both binary operations built a Protobuf JSON value for every row
even with text export disabled. The implementation now requests that
projection only from an enabled text writer. The same laziness applies to
the raw record path used by indexed lookups, index rebuilds and graph
loading. The row codecs, semantic checks, record hashes and index
verification run on every relevant path. When text is requested, the
writer still uses the original projection and row order.

```mermaid
flowchart LR
    R["Logical row or binary frame"] --> V["Validate row and process record"]
    V --> B["Binary package or logical row"]
    V -->|"Text dump enabled"| T["Project to Protobuf JSON"]
    T --> W["Write staged text dump"]
```

The diagram shows the conditional projection. Binary readers can skip the
text branch because the binary codecs already validate the row schema.
The unified persistence test compares the manifest, dump and index bytes
from both save modes and compares every exported JSON table byte for byte.
The historical persistence suite exercises the same modes. The release
boundary test at seed 4 admitted a 1,048,576-byte version record and
rejected the 1,048,577-byte successor. Its three storage-boundary results
and exact command are in the raw records.

The [raw records](LARGE-SPG-SCALE-01/package-text-samples.json) contain
three release-profile trials at each size and variant. They pin baseline
`d12c4dc46e2d58e547073580b3d3dc49bf496fda` and the changed source blobs
for the candidate. The sequential runs used seed 4 on the same Linux
x86-64 machine, with five CPUs visible on an AMD EPYC 9V74, Rust and
Cargo 1.85.1, and Python 3.12.14. The table gives medians in milliseconds.
RSS is the median of whole-test-process high-water marks in MiB.

| Functions | Save baseline | Save candidate | Load baseline | Load candidate | RSS baseline | RSS candidate |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 13.52 | 11.79 | 11.41 | 11.19 | 12.12 | 12.13 |
| 1,000 | 111.67 | 103.49 | 118.36 | 131.19 | 56.04 | 56.07 |
| 5,000 | 685.41 | 671.47 | 729.91 | 716.74 | 252.66 | 252.65 |

![Binary SPG save and load timings for baseline and candidate](LARGE-SPG-SCALE-01/package-text-scale.png)

The chart shows the medians and full observed ranges on logarithmic
axes. Each pair of ranges overlaps. In particular, the candidate's
1,000-function load took 103 to 429 ms. Additional trials are needed
to estimate repeatable changes in wall time or process peak RSS.
This workload exercises one binary-only chain.
Text export time, migration and per-stage memory remain outside this
follow-up.

Run the following at each revision, using the source blobs in the
sample file to identify the candidate and different output directories
for the two sets. The chart script reads the committed combined data
and uses Matplotlib 3.10.8.

```sh
export RUSTUP_TOOLCHAIN=1.85.1
out=$(mktemp -d)
for run in 1 2 3
do
  python3 -B draft/build/server/tests/large_spg_scale.py --library 100 1000 5000 --seed 4 --skip-migration --out "$out/run-$run.json"
done
python3 -B research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01/plot-package-text.py
```

## Unresolved questions

- Does the 1 MiB per-record limit deserve a layout change for large publications (split version rows, or a referenced projection), or is the ~6000-function ceiling acceptable for the unified profile's intended packages? This is an owner decision; the study only records the boundary.
- Should the harness grow repetition statistics and more scale points (the harness takes arbitrary `--library`/`--migration` point lists already)?
- The remaining plan-135 memory-use surface: per-stage memory attribution is open; the current data records the process peak only.
