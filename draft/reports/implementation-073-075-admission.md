# U135 revision admission on maintained packages

Compare `ac07552d384a4bc2433bd14a9e22d2cc4529353e` with
`8b7245b926f411127e6cb2d19d68651b58744135` on Linux x86-64.
The [previous evidence](implementation-073-075-maintained-cache.md) stands,
including the libm UNKNOWN results. This narrower sample reuses the
[reconstructed archives](implementation-073-075-maintained-cache.md#reproduction)
for stdlib (25 functions and 25 distinct bound implementations),
bootstrap_spg_framing (55 and 55) and libc (9 and 6). Builtin and syscalls
are imported prerequisites. The three verified packages cover 89/274
functions and 86/262 distinct implementations. The complete original
composed store was unavailable. No full target replay or libm retry.

## What changed

A verification holds immutable borrows of its server catalog and candidate.
A unified publication graph can be shared only for that exact root or
the exact active snapshot for its name on this server. The lifetime ends
within verify_revision. A replacement with identical name and version
cannot borrow the old graph. The graph contains all owner rows after
the existing pruning. Each target still selects its own roots, bindings,
effects and lifecycle. The combined graph, live inputs and final stamped
publication are checked separately. This creates no durable evidence and
caches no verdicts. A new request starts fresh even on the same revision.

Each dependency owner check also retains the selected package by slot
for signature checks. Call admission deduplicates successful exact
requirements and caches successful contract and unified callee identity
derivations within one authorized snapshot. Caller scope and individual
pin checks still run. Proof keys, premises, receipt verification, toolchain
checks and foreign and hardware admission are unchanged.

## Observations

The [paired CSV](implementation-073-075-admission.csv) records wall and
server process CPU milliseconds, solver starts, cache and receipt counts,
versions, projection and dependency digests, and candidate journal events.
CPU excludes solver children and has 10 ms resolution. Timers overlap.
Counts named build_owner_graph include uncached helper calls outside
the shared scope. Import and commit retain independent validation.
The first verify follows import and open in a fresh store. Restart uses
a new daemon with the committed store. The same binary handled all
phases of a given arm. This is a single pass per store with concurrent
builds and benchmarks and variable CPU contention. Treat timings as
observations, not a stable speed ratio. Do not compare these optimized
binaries directly with the earlier debug measurements.

The table shows seconds. Cold, warm, commit and restart are individual
framing requests. Package rows sum those four phases per package.
Total sums the 12 verify and commit requests. All adds imports and
workspace opens for 23 requests per arm. Upgrade is the nested
verify_revision dependency gate only.

| Store | Request or package | Base wall | New wall | Base CPU | New CPU | Base upgrade | New upgrade |
|---|---|---:|---:|---:|---:|---:|---:|
| sqlite | stdlib | 54.57 | 55.57 | 39.19 | 31.75 | 27.50 | 23.58 |
| sqlite | cold | 119.07 | 64.13 | 54.45 | 32.59 | 54.72 | 12.70 |
| sqlite | warm | 212.74 | 54.40 | 90.01 | 37.06 | 124.99 | 7.96 |
| sqlite | commit | 172.75 | 62.99 | 92.37 | 45.83 | 83.03 | 8.59 |
| sqlite | restart | 96.15 | 24.56 | 71.05 | 24.42 | 48.88 | 3.49 |
| sqlite | bootstrap_spg_framing | 600.71 | 206.07 | 307.88 | 139.90 | 311.63 | 32.75 |
| sqlite | libc | 20.85 | 9.83 | 8.31 | 6.53 | 2.30 | 1.08 |
| sqlite | total | 676.14 | 271.47 | 355.38 | 178.18 | 341.43 | 57.41 |
| sqlite | all | 855.70 | 399.26 | 465.11 | 251.15 | 341.43 | 57.41 |
| file | stdlib | 65.87 | 61.61 | 43.85 | 30.72 | 35.46 | 30.49 |
| file | cold | 194.50 | 66.13 | 84.43 | 40.23 | 92.26 | 7.66 |
| file | warm | 149.30 | 49.51 | 68.12 | 33.95 | 88.06 | 7.08 |
| file | commit | 209.47 | 56.47 | 109.88 | 45.41 | 93.36 | 7.03 |
| file | restart | 85.89 | 25.88 | 70.73 | 25.80 | 42.57 | 3.23 |
| file | bootstrap_spg_framing | 639.15 | 197.98 | 333.16 | 145.39 | 316.26 | 25.00 |
| file | libc | 15.08 | 7.78 | 7.78 | 5.76 | 2.60 | 1.06 |
| file | total | 720.11 | 267.37 | 384.79 | 181.87 | 354.32 | 56.54 |
| file | all | 890.75 | 458.71 | 471.52 | 290.80 | 354.32 | 56.54 |

Framing dominates the saving. SQLite stdlib wall time rose from 54.57
to 55.57 seconds despite lower CPU. SQLite libc first verify CPU also
rose from 1.6 to 1.8 seconds. No blanket latency improvement is implied.

* Each framing verification and commit constructed four provider packages
  and reused them 132 times. The gate retained 136 checks on each verify.
  Each request reused 23 graphs, 84 callee identities and 85 contracts.
  SQLite first verify still spent 10.62 seconds validating the revision,
  7.23 checking live inputs and 12.70 in dependency upgrade, including
  1.02 in lifecycle. The 210 graph builds recorded in that request include
  smaller nested verification walks without a shared view. Warm still
  built 180. Further work remains in those walks and live input reads.
* The four traces matched by request on package, operation, phase, status,
  success, recorded projection and dependency report digests, versions,
  all cache statistics and solver starts. Each verify returned
  PARTIALLY_VERIFIED. The driver checked imports and published function
  and binding identities separately. On restart stdlib had 136 checks
  compared with 27 initially as the catalog now included framing.
  Comparison is across arms at each phase, never a requirement to reuse
  an earlier dependency result. Commit records version and cache stats.
* Each arm started 11 direct Z3 checks during imports. First verifies
  started 55 direct Z3 checks and one Boogie batch, including 52 direct
  starts on framing. The first verifies had 54 verdict hits and 58 misses.
  Warm, commit and restart started zero solvers with respectively 112,
  112 and 115 verdict hits and zero misses. Each of those phases included
  52 local run hits and 12 run misses across the three packages. The 52
  avoided checks belong to framing and are already in the verdict counts.
  Restart recorded 11 generation disk hits and no disk misses, including
  two hits on framing. These measured requests recorded no package run
  hits, certificate generation, replays or rechecks. Certificate behavior
  is tested separately.

## Checks and reproduction

78 focused Rust tests passed, including same-name replacement, damaged
rows, stale rules, stronger preconditions, changed effects, missing
interfaces, missing non-host bindings, corrupt receipts, transitive
invalidation and recovery. Seven public scripts passed against the
candidate. These include generation and verdict invalidation, certificate
damage and loss, and selected provider repinning. The separate package
certificate control reported two package hits and 18 sequence solver
checks on its stdlib cold case.

The first candidate SQLite attempt stopped on stdlib import after
eight direct Z3 journal events. Sequence checks reported verification
time limit and the required C-string provider lacked an exact body
proof. The server rejected the import. The paired run used a new empty
directory with unchanged binaries and deadlines after stopping the
extra diagnostic profiler. The failed attempt contributes no successful
rows to the table.

Use the [tool setup](implementation-073-075-cache.md#reproduction),
Rust 1.85.1 and the same reconstructed archives as before, including
the [framing recipe](implementation-073-075-maintained-cache.md#framing).
Build each revision in its own checkout. Retain each binary separately.
SHA-256 values here were
`f0d96bfeefabb26a473118be1d003ffec082a64dba7d1bb94c2008bf923aeee9`
and `1d54e0f36af657a2b036b17f2a789c8c7accf46c671880a94730631dad84045d`.
Run both binaries through the candidate checkout's driver. Use absolute
paths for BASE, CANDIDATE and ARCHIVES, and fresh output directories.

```sh
export CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=256
export CARGO_PROFILE_RELEASE_INCREMENTAL=true
cargo build -j4 --locked --release --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --bin llmlang-server

tests=draft/build/server/tests
export PYTHONPATH="$PWD/$tests:$PWD/tools/bootstrap:$PWD/tools"
for store in sqlite file; do
  for arm in BASE CANDIDATE; do
    python "$tests/verification_maintained_cache.py" "${!arm}" "$ARCHIVES" \
      "$arm-$store" --store "$store" stdlib bootstrap_spg_framing libc
  done
done
python "$tests/verification_admission_compare.py" BASE-sqlite CANDIDATE-sqlite \
  BASE-file CANDIDATE-file > admission.csv

cargo test --locked --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --lib -- publication::tests:: dependency_upgrade::tests:: \
  graph_validation::tests:: transaction_tests:: cache_stats:: proof_receipts:: \
  verification_runs:: unified_replacement_invalidates_verified_and_replayed_transitive_inputs
scale=research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01
for test in "$tests"/{verification_generation_target,verification_reuse_target,verification_certificate_target,package_certificates_target,unified_selected_repin_e2e}.py \
  "$scale/probes-fad805c6/guards.py" "$scale/reachable-1fdbc716/controls.py"; do
  python "$test" "$CANDIDATE"
done
```
