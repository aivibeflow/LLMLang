# U135 nested publication graphs

The [primary pairs](implementation-073-075-nested.csv) compare
`5cdb9582606a32d7315549219ff3d3506434f5c6` and
`23a374fb453e3859cfa20ac729fa304dd0343566`. New runs of the
[prior experiment](implementation-073-075-admission.md) used the same
reconstructed stdlib, bootstrap_spg_framing and libc archives with builtin
and syscalls as imported prerequisites. The verified subset remains 89/274
functions and 86/262 bound implementations. No full composed store, full
target replay or new libm run. The earlier UNKNOWN evidence stands.

## Work and validity

The outer verification already shared the pruned owner graph. Ordinary
nested verification helpers rebuilt it for the same snapshot even when
selecting just one body. During one synchronous revision check or one
import dependency check, those walkers can now access the same graph
map. The scope borrows the candidate and server. It compares addresses
without dereferencing stored pointers. Only the exact root or exact
catalog object for its unified slot qualifies. Separate keys distinguish
the staged and active forms of one owner. A temporary replacement cannot
hit by name, version or equal rows. The private guard restores an outer
scope on exit. No worker thread or later request inherits the graph.

Graph creation includes copying the owner's manifest and tables,
pruning external evidence and checking the named package. Only successful
graphs enter the map. Each walker still derives selected members, target
scope, contract compatibility and lifecycle independently. Live files,
proof inputs, receipts, toolchain and final stamped rows still go through
their checks. The owner graph is target independent. No new persisted
state or verification authority was added.

Both stores reported the same counts. Warm stdlib built 3 graphs instead
of 209, with 4 nested candidate hits and 202 nested snapshot hits.
First framing verify built 4 instead of 210. Warm framing built 4
instead of 180, with 2 nested candidate hits and 174 nested snapshot
hits. Commit built 5 instead of 181. Restart built 4 instead of 210.
Each framing verify still derived 54 unified callee identities and 53
owner contracts, reusing 84 and 85 respectively. Its 136 dependency
checks used 4 provider packages with 132 reuses. Import also benefits
from sharing graphs through its dependency gate, reducing framing builds
from 198 to 51. Independent validation outside that gate still builds
graphs.

## Primary measurements

Seconds per request or sum. The four individual phases are for framing.
Each package row sums first verify after import, warm verify, commit
and verify after reopening on a new daemon. Total covers those 12
calls. All covers 23 timed requests per arm including import and open.
Upgrade is nested wall time within verify_revision. CPU is server
process time with 10 ms resolution and excludes solver children.
Builds, tests and other work overlapped the staggered primary runs.
The two focused timing controls below retain the adverse observations.

| Store | Request or package | Base wall | New wall | Base CPU | New CPU | Base upgrade | New upgrade |
|---|---|---:|---:|---:|---:|---:|---:|
| sqlite | stdlib | 33.64 | 34.35 | 29.53 | 25.82 | 16.73 | 15.56 |
| sqlite | cold | 97.65 | 42.32 | 48.94 | 24.46 | 14.38 | 5.63 |
| sqlite | warm | 110.23 | 47.05 | 50.54 | 31.49 | 19.37 | 7.52 |
| sqlite | commit | 104.32 | 56.46 | 59.69 | 45.57 | 10.63 | 7.45 |
| sqlite | restart | 63.94 | 32.73 | 30.01 | 27.08 | 17.58 | 4.34 |
| sqlite | bootstrap_spg_framing | 376.14 | 178.56 | 189.18 | 128.60 | 61.96 | 24.93 |
| sqlite | libc | 23.18 | 14.61 | 9.96 | 7.69 | 2.17 | 1.13 |
| sqlite | total | 432.96 | 227.51 | 228.67 | 162.11 | 80.86 | 41.61 |
| sqlite | all | 579.51 | 361.07 | 351.22 | 242.14 | 80.86 | 41.61 |
| file | stdlib | 76.06 | 35.40 | 37.43 | 25.39 | 37.15 | 16.86 |
| file | cold | 38.54 | 60.63 | 28.75 | 34.57 | 6.30 | 7.64 |
| file | warm | 30.48 | 42.76 | 24.83 | 29.78 | 5.30 | 5.97 |
| file | commit | 45.75 | 53.59 | 34.98 | 41.81 | 5.38 | 5.93 |
| file | restart | 68.75 | 26.06 | 38.31 | 25.81 | 13.65 | 4.18 |
| file | bootstrap_spg_framing | 183.53 | 183.04 | 126.87 | 131.97 | 30.63 | 23.72 |
| file | libc | 20.05 | 13.92 | 7.02 | 6.81 | 2.45 | 1.40 |
| file | total | 279.64 | 232.36 | 171.32 | 164.17 | 70.24 | 41.98 |
| file | all | 563.78 | 351.82 | 304.04 | 235.36 | 70.24 | 41.98 |

SQLite stdlib wall time again rose slightly, by 0.71 seconds. File
framing CPU increased 5.10 seconds overall and its first three requests
all slowed. For example, first File framing graph construction fell
from 7.02 to 5.78 seconds while live input reads and checks rose from
5.48 to 13.17 seconds and revision validation from 10.10 to 19.15.
First SQLite framing graph construction fell from 19.92 to 2.49
seconds. Whole-request changes cannot be attributed solely to graph
reuse. The individual timers overlap.

The comparator checked all 92 primary rows for matching status, success,
recorded projection and dependency report digests, versions, cache
statistics and solver starts across stores and binaries at each phase.
The driver checked imports, function contents and binding identities
against the maintained inventory. All verifies stayed PARTIALLY_VERIFIED.
Each arm had 11 direct Z3 starts at import, then 55 direct Z3 starts and
one Boogie batch on first verifies. Warm, commit and restart each had
zero solver starts and 52 local receipt hits on framing, with 112, 112
and 115 total verdict hits respectively across the three packages.
Restart had 11 generation disk hits and zero disk misses. No package
receipt or certificate reuse was observed in these requests.

## Timing controls

The [control pairs](implementation-073-075-nested-controls.csv) add 82
requests after the builds and focused tests finished. AB ran SQLite
stdlib alone, baseline then candidate. BA ran candidate then baseline
in separate fresh stores. These runs have no later framing importer
on restart. File ran both three-package drivers together, one server
per binary. Each pair matched on the same outputs and counters as
the primary comparison. All timings below are seconds. Graph columns
are the summed build owner graph journal times within each group.

| Run | Package or group | Base wall | New wall | Base CPU | New CPU | Base graph | New graph |
|---|---|---:|---:|---:|---:|---:|---:|
| AB | stdlib | 20.48 | 15.79 | 20.25 | 15.45 | 4.28 | 0.49 |
| AB | all | 30.75 | 23.04 | 29.64 | 21.82 | 7.03 | 1.20 |
| BA | stdlib | 19.35 | 14.69 | 18.99 | 14.51 | 4.24 | 0.41 |
| BA | all | 27.69 | 21.32 | 26.47 | 20.19 | 6.60 | 1.07 |
| File | stdlib | 22.73 | 19.56 | 22.44 | 19.34 | 5.74 | 1.44 |
| File | bootstrap_spg_framing | 119.48 | 100.30 | 118.69 | 99.70 | 23.27 | 7.79 |
| File | libc | 6.61 | 7.03 | 4.75 | 5.33 | 0.42 | 0.15 |
| File | total | 148.83 | 126.89 | 145.88 | 124.37 | 29.43 | 9.37 |
| File | all | 215.00 | 175.18 | 210.77 | 171.48 | 53.89 | 17.07 |

Isolated SQLite stdlib improved in both orders. In the matched File
pair, framing CPU fell in all four phases. Warm framing graph builds
took 1.68 seconds versus 5.61 previously, with 5.18 seconds still in
live input validation and 1.34 in owner identity checks. File libc CPU
rose from 4.75 to 5.33 seconds for the four calls despite fewer graph
builds. This supports reusing immutable graphs within a request. The
sample does not establish a general latency bound or justify caching
live-file checks.

## Reproduction and checks

Use the [same build flags, archive recipes, tool setup and three-package
driver commands](implementation-073-075-admission.md#checks-and-reproduction)
on Linux x86-64, with BASE and CANDIDATE set to the two binaries above.
The baseline is the prior candidate binary. Its SHA-256 was
`1d54e0f36af657a2b036b17f2a789c8c7accf46c671880a94730631dad84045d`.
The new candidate SHA-256 was
`fe2ec01e408be0ad6620a6852afcd89bae2ea11de29edf89b9e9a5f5b8e4427d`.
Use this revision's comparison script. The new paired counters include
both baseline and candidate admission journal events.

The prior 78-test Rust filter passed, including nested scope restoration,
independent replacement checks, stale rules, missing snapshots and
corrupt receipts. The generation, reuse, certificate, package certificate,
guards and controls scripts passed. For selected graph coverage, the
platforms function from unified_selected_repin_e2e ran on each binary
and store. Its six packages include two target branches, two routing
providers, lifecycle storage and a client consuming a refinement through
a four-package path. The test executes the selected Linux build and
checks the non-host branch's projection. It flips a byte in the live
leaf function dump after verify, then removes it, requiring two failures
and successful verification after repair. Each run also checks a changed
provider under a stable intermediary version, obsolete expected inputs,
three absent/stale/forged refinement receipts, restart via fresh import
and stronger caller and effect rejection. The common selected refinement
context was `7a63f6aeaef87b0fc4bb2ebe9c11283750348eca6512088d6e3eb356229dd309`.

Additional commands with fresh output directories follow. The two-path
comparator uses the same checks within a store. The control CSV combines
the three paired outputs with a run column.

```bash
set -eu
tests=draft/build/server/tests
driver=$tests/verification_maintained_cache.py
compare=$tests/verification_admission_compare.py
export PYTHONPATH="$PWD/$tests:$PWD/tools/bootstrap:$PWD/tools"
python - "$BASE" "$CANDIDATE" <<'PY'
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from unified_selected_repin_e2e import platforms
for binary in sys.argv[1:]:
    for store in ("sqlite", "file"):
        with TemporaryDirectory() as work:
            print(platforms(Path(binary), Path(work), store)["current"]["refinement_contexts"])
PY
for run in A1 B1 B2 A2; do
  binary=$BASE
  if [[ $run == B* ]]; then binary=$CANDIDATE; fi
  python "$driver" "$binary" "$ARCHIVES" "$run" --store sqlite stdlib
done
python "$compare" A1 B1 > AB.csv
python "$compare" A2 B2 > BA.csv
python "$driver" "$BASE" "$ARCHIVES" FA --store file stdlib bootstrap_spg_framing libc &
a=$!
python "$driver" "$CANDIDATE" "$ARCHIVES" FB --store file stdlib bootstrap_spg_framing libc &
b=$!
wait "$a"
wait "$b"
python "$compare" FA FB > File.csv
```
