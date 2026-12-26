# U135 function validation during live authentication

Compare the published nested-graph checkpoint
`bc67ccd9437e9b79df336c3a0dd898dd6cf209bc` with
`b040e1475f1b8a41cf0131d109ec2a823b07da87` on Linux x86-64.
The [paired trace](implementation-073-075-record-checks.csv) adds ordinary
apply to the [previous three-package workload](implementation-073-075-nested.md).
Each apply repeats all selected native import pins in a new change set
and advances the revision. The driver checks the response digest over
revision, identities, affected functions and diagnostics. Provider changes
are tested separately. The measured sample still covers 89/274 maintained
functions and 86/262 bound implementations in stdlib, bootstrap_spg_framing
and libc. Builtin and syscalls are imported prerequisites. These are the
same reconstructed publications, checked after import and commit against
the [maintained identities](implementation-073-075-live-named.json).
The full composed store was unavailable. No full replay or libm retry.
The previous [libm UNKNOWN evidence](implementation-073-075-maintained-cache.md#paired-libm-checkpoint)
is unchanged.

## Repeated work and admission boundary

Reading an authenticated function frame, validating local rows and building
the stored graph each validate the same function. Repeated validation also
occurs during in-memory graph construction, projection and publication.
The pure SemanticFunction check re-encodes the body, derives its body and
implementation hashes, checks named scope and projects named source back
to its canonical body. The check now borrows the body instead of cloning
it to build another function. Logical content hashing emits the same
canonical sorted envelope around the borrowed row. Every digest is still
calculated and compared where required.

A fresh synchronous Server::call scope retains only successful function
checks. The implementation hash locates one candidate. Equality of the
entire typed function is required, including the AST, named source and
references, hashes, signature, contract, architecture and OS. Limits
are 512 entries and 8 MiB of logical serialized rows per scope. A nested
call gets a separate scope. No object survives into the next request.
This pure identity calculation has no external owner, manifest, provider
selection, solver or receipt inputs. Their checks remain independent.
The cache does not decide whether a function is admissible in a particular
owner, selected graph or proof. It cannot turn a stored verdict into proof.

Live publication checks still reread manifests, indexes and frames, derive
the feature index and compare the restored program. Commit repeats its
own checks. No metadata freshness rule, persistent cache or change to
catalog locking, proof admission, target scope or certificate replay.
The timing journal aggregates library operations within one call to avoid
per-frame I/O. Storage counts cover actual attempts, including receipt
misses. Times overlap. Aggregate durations have the operation's start
time as a common origin, not the position of each individual check.
Only the new binary emits the detailed storage events. Both binaries
emit the original load, apply, graph and solver events.

## Measurements

The two binaries ran concurrently in separate fresh stores, SQLite
first and File second, after builds and tests finished. This is one
matched observation per store. Wall and server CPU times are seconds.
CPU excludes solver children and has 10 ms resolution. Load is the
nested load-package-tables wall timer. Cold follows import, open and
apply in this store. Restart is verify after starting a fresh daemon
and reopening the package. Reopen measures open_workspace alone.
Daemon startup and the inventory inspections are outside the timers.

Package and total rows sum cold, warm, commit and restart. Apply only
sums three change sets. All includes the 26 timed requests per arm.

| Store | Request or package | Base wall | New wall | Base CPU | New CPU | Base load | New load |
|---|---|---:|---:|---:|---:|---:|---:|
| sqlite | framing apply | 12.89 | 10.17 | 12.82 | 10.15 | 3.47 | 2.04 |
| sqlite | framing cold | 18.57 | 15.37 | 18.16 | 14.94 | 3.32 | 1.46 |
| sqlite | framing warm | 17.73 | 12.71 | 17.67 | 12.67 | 3.58 | 1.54 |
| sqlite | framing commit | 24.96 | 16.33 | 24.81 | 16.30 | 5.74 | 2.64 |
| sqlite | framing restart | 17.45 | 13.09 | 17.32 | 13.06 | 2.76 | 1.22 |
| sqlite | framing reopen | 3.11 | 2.11 | 3.05 | 2.10 | 2.57 | 1.47 |
| sqlite | stdlib | 15.94 | 13.92 | 15.80 | 13.77 | 1.22 | 0.43 |
| sqlite | bootstrap_spg_framing | 78.71 | 57.50 | 77.96 | 56.97 | 15.40 | 6.86 |
| sqlite | libc | 5.63 | 5.30 | 4.32 | 4.11 | 0.19 | 0.10 |
| sqlite | total | 100.28 | 76.72 | 98.08 | 74.85 | 16.81 | 7.39 |
| sqlite | apply only | 14.38 | 11.40 | 14.30 | 11.38 | 3.78 | 2.14 |
| sqlite | all | 160.05 | 118.38 | 156.93 | 115.34 | 30.28 | 14.85 |
| file | framing apply | 12.85 | 8.71 | 12.81 | 8.70 | 3.56 | 1.77 |
| file | framing cold | 19.34 | 13.93 | 18.91 | 13.59 | 3.42 | 1.48 |
| file | framing warm | 20.28 | 12.60 | 20.18 | 12.53 | 3.82 | 1.54 |
| file | framing commit | 26.28 | 16.40 | 26.20 | 16.30 | 6.77 | 2.67 |
| file | framing restart | 18.08 | 14.58 | 17.98 | 14.53 | 2.81 | 1.24 |
| file | framing reopen | 2.98 | 2.02 | 2.95 | 2.01 | 2.38 | 1.42 |
| file | stdlib | 17.74 | 14.37 | 17.41 | 14.20 | 1.42 | 0.42 |
| file | bootstrap_spg_framing | 83.98 | 57.51 | 83.27 | 56.95 | 16.83 | 6.94 |
| file | libc | 6.23 | 5.31 | 4.96 | 3.92 | 0.20 | 0.09 |
| file | total | 107.94 | 77.19 | 105.64 | 75.07 | 18.45 | 7.45 |
| file | apply only | 14.63 | 9.91 | 14.58 | 9.90 | 3.97 | 1.87 |
| file | all | 170.87 | 122.04 | 167.59 | 118.43 | 31.82 | 14.93 |

Both stores improved in the four-call aggregate for all three packages.
Some individual requests slowed. SQLite libc apply CPU grew from 0.44 to
0.47 seconds and first verify from 1.02 to 1.31. File libc apply grew
from 0.45 to 0.47. File libc first verify wall grew from 1.701 to 1.731
despite slightly lower CPU. Stdlib reopen CPU rose from 0.65 to 0.86 on
SQLite and 0.67 to 0.92 on File. SQLite stdlib restart grew by 0.02
CPU seconds. The CSV retains smaller differences including builtin
import. Timings do not establish a universal speed guarantee.

### What the journal counted

All four traces matched at each phase on the recorded status, success,
apply outputs, versions, publication projection and dependency digests,
cache counters and solver starts. All verifies were PARTIALLY_VERIFIED.
The paired baseline and candidate load counts matched on every row.
Counts below are per candidate store across all 26 requests. Timing
columns are aggregate wall seconds, with nested operations included.

| Operation | Count | SQLite | File |
|---|---:|---:|---:|
| Read manifest | 72 | 0.048 | 0.053 |
| Read index | 1,224 | 0.057 | 0.047 |
| Scan dump | 1,224 | 6.601 | 6.588 |
| Stored graph | 72 | 6.315 | 6.553 |
| Derive features | 72 | 1.060 | 1.111 |
| Logical content digest | 104,525 | 0.910 | 0.959 |
| Compare function | 21,700 | 0.860 | 0.952 |
| Validate function | 1,248 | 3.988 | 4.116 |
| Read receipt | 577 | 0.019 | 0.015 |
| Decode receipt | 433 | 0.004 | 0.005 |

20,452 comparisons per store reused a successful function check.
SQLite framing warm performed 93 validations and 1,566 reuses while
reading 4 manifests, 68 indexes and 68 dumps. Commit read 5 manifests
and 85 each of indexes and dumps. Receipt I/O and parsing were small
relative to scanning and stored graph construction. No receipt read
was removed. Durations do not separately isolate every source of the
end-to-end gain.

Imports started 11 direct Z3 checks per arm. Apply started none.
First verifies started 55 direct checks and one Boogie batch, with
54 verdict hits and 58 misses. Warm, commit and restart each started
zero solvers and avoided 52 checks via 52 local run hits on framing.
Those hits are included in 112, 112 and 115 verdict hits respectively.
Restart had 11 disk generation hits and zero disk misses. No package
run hits or certificate rechecks occurred in these measured requests.

## Correctness controls and reproduction

512 library tests passed (422 unit, 38 graph, 11 persistence and 41
unified profile) plus the prior 78-test server filter. This includes the
File and SQLite concurrent import/commit predecessor race. A unit test
changes the AST, named text, target, contract and body hash under the
same implementation key, repeats each failure and checks nested scope
isolation. Another compares the logical content digest to the previous
canonical preimage with escaped keys and nested values.

The [selected graph control](../build/server/tests/unified_selected_repin_e2e.py)
ran on both stores. It still rejects damaged or absent provider function
frames and now changes the companion index after successful verification.
Both verify and commit refuse the damaged index. Repair restores the
same projection. Changed provider versions, a stable intermediary version
with different imports, stale build inputs and missing, stale or forged
refinement receipts remain covered.

The [receipt control](../build/server/tests/verification_record_checks_target.py)
ran on each binary and store. Actual Z3 starts were 1 cold, 0 with the
ordinary proof damaged and valid independent local run provenance, 1
with both damaged and 1 after removing both. Each case reopened the
store, retaining the raw VERIFIED run. Six additional public scripts
passed for generation, verdicts, certificates, package certificates,
guards and reachability. The separate package certificate script observed
two package hits and 18 sequence solver checks on its stdlib cold case.

Use the [prior archive setup, release flags and server test filter](implementation-073-075-admission.md#checks-and-reproduction).
Rust 1.85.1 with optimization level 1 and 256 codegen units produced the
following binary SHA-256 digests.

* BASE `fe2ec01e408be0ad6620a6852afcd89bae2ea11de29edf89b9e9a5f5b8e4427d`
* CANDIDATE `ee0c157bec0d9f4a94df234b6bea7cf7635296e57ad48dce854b15d245e7f035`

Run the candidate checkout's drivers with absolute binary and archive
paths and fresh output directories. Use the [previous platforms command](implementation-073-075-nested.md#reproduction-and-checks)
on CANDIDATE for both stores. Run the six scripts listed above with
the previous commands, in addition to the following.

```bash
set -eu
tests=draft/build/server/tests
export PYTHONPATH="$PWD/$tests:$PWD/tools/bootstrap:$PWD/tools"
cargo test -j2 --locked --manifest-path draft/build/library/Cargo.toml \
  --target-dir draft/build/server/target --lib --test persistence --test unified_profile --test graph
for binary in "$BASE" "$CANDIDATE"; do
  python "$tests/verification_record_checks_target.py" "$binary"
done
for store in sqlite file; do
  python "$tests/verification_maintained_cache.py" "$BASE" "$ARCHIVES" "base-$store" \
    --store "$store" --reapply stdlib bootstrap_spg_framing libc &
  a=$!
  python "$tests/verification_maintained_cache.py" "$CANDIDATE" "$ARCHIVES" "candidate-$store" \
    --store "$store" --reapply stdlib bootstrap_spg_framing libc &
  b=$!
  wait "$a"
  wait "$b"
done
python "$tests/verification_admission_compare.py" base-sqlite candidate-sqlite \
  base-file candidate-file > record-checks.csv
```
