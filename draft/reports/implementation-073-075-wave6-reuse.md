# U135 verified reuse in a composed Linux catalog

[Integrated observations](implementation-073-075-wave6-reuse.json) on
Linux x86-64, using the same [release flags](implementation-073-075-record-checks.md)
and Rust 1.85.1. This benchmark is independent of CI journal totals.

* BASE is Wave 6 `5e35ab9b9db305417198a07f1ad69ccdbc43894c`,
  server SHA-256 `740bc2b08305d90f021f500c68d571833c3a995d65fea076ca7505d3507c5e85`.
* CANDIDATE is `591ed64f3fea3c9741e58de46583bbc36b62e544`, the merge
  of `c8909094accadca394c7b9f695392cbeecd18df2` and BASE, server SHA-256
  `d2387500f3ad5aa62dd69595796e437b2ebf80be343d4b2f1e657100c1623c0a`.
  The dependency_upgrade.rs conflict keeps Wave 6's retained pointer
  implementation proof. The subsequent harness commit is
  `a5a04441c655e062572b38105ef843ac3c8108c9`.

## Selection and refusals

[Original catalog recovery](implementation-073-075-recovered.md) is a
separate measurement. Both integrated stores recovered all 13 packages
together after shutdown. Only the compiler differs from the original
13 entries in the inventory of versions, imports, function and binding
digests and counts. For this run the six [Wave 6](implementation-073-075-integration-wave6.md)
roots come directly from draft/packages, including the matching
profiles/linux-framing provider trio and all three products. Their 132
stored implementation pins agree with the Wave 6 inventory. The
current compiler is `316b7414f7158e8aa24baf338015e2122d25689f54409987a2faf3f59c1a6e8d`.
Its 35 bindings are checked against the publication fixture, including
contracts, bodies, named text and four source dump hashes. The full
functions projection was first measured in a separate SQLite compiler
probe and compared with each subsequent arm.

Two older consumers failed import. Both servers on both stores refused
libc after the initial five packages. Separate integrated controls also
refused 0001-hello-world. The diagnostic in both cases was ValidationFailed,
“call obligations disagree with the resolved source”. validate_sources
compares stored call_compatibility rows with current resolved obligations.
The errno adapter includes its derived query in the compatibility context.
The hosted stdio context includes both its evidence and native query hashes.
Identical version and body pins alone cannot replace these checks.

I used the private consumer authoring path and hosted author_hello with
its five process rules. Only the verification_obligations and
verification_runs dump/index pairs changed for each publication. The
[refresh driver](../build/server/tests/verification_composed_sources.py)
reproduced both obligation tables byte for byte. Fresh verification runs
varied. On both stores each stale import left the catalog unchanged and
the new publication passed with the exact original version and imports.
The JSON records the changed file hashes for the measured pair.
No evidence was copied between stores or edited to pass a gate.

## Matched measurements

The [170 matched pairs](implementation-073-075-wave6-reuse.csv) cover
340 timed requests. All four traces matched on every comparable field,
including exact archive bytes as measured by the input digests, semantic
outputs, cache statistics and measured starts. After the final restart
all four inventories agreed. The 85 requests in each arm comprise 13
imports and 12 each of open, first verify, repeat verify, commit, reopen
and restart verify. Numbers in the integrated sample below also apply
to BASE. Zeroes for instrumentation added after BASE mean unavailable
on BASE. Operation times are in seconds. Package rows sum only the four
verify and commit phases. Totals include imports, opens and reopens.

| Store | Sample | Calls per arm | Base wall | Candidate wall | Base CPU | Candidate CPU |
|---|---|---:|---:|---:|---:|---:|
| sqlite | import | 13 | 237.31 | 124.06 | 209.82 | 82.02 |
| sqlite | open | 12 | 21.11 | 11.63 | 16.75 | 8.52 |
| sqlite | cold | 12 | 201.84 | 74.61 | 170.89 | 49.82 |
| sqlite | warm | 12 | 207.92 | 74.13 | 192.00 | 58.13 |
| sqlite | commit | 12 | 233.50 | 91.18 | 216.76 | 70.90 |
| sqlite | reopen | 12 | 24.33 | 21.18 | 24.18 | 19.31 |
| sqlite | restart | 12 | 192.71 | 67.01 | 190.80 | 61.33 |
| sqlite | all | 85 | 1118.71 | 463.80 | 1021.20 | 350.03 |
| sqlite | balance_ops | 4 | 5.48 | 5.51 | 2.56 | 2.13 |
| sqlite | calculator_ops | 4 | 3.89 | 4.48 | 1.22 | 1.22 |
| sqlite | linux_net | 4 | 2.74 | 4.13 | 1.11 | 2.10 |
| sqlite | builtin | 4 | 1.10 | 1.46 | 1.02 | 1.13 |
| sqlite | syscalls | 4 | 4.11 | 3.52 | 3.96 | 2.77 |
| sqlite | libc | 4 | 7.83 | 6.16 | 4.38 | 2.67 |
| sqlite | 0009-syscall-hello-world | 4 | 2.36 | 2.00 | 2.10 | 1.56 |
| sqlite | stdlib | 4 | 58.69 | 20.58 | 49.94 | 17.60 |
| sqlite | bootstrap_scalar_stdio | 4 | 32.20 | 13.32 | 25.57 | 10.96 |
| sqlite | 0001-hello-world | 4 | 49.26 | 22.01 | 34.97 | 12.97 |
| sqlite | bootstrap_spg_framing | 4 | 308.38 | 93.94 | 284.03 | 67.18 |
| sqlite | bootstrap_rust_compiller | 4 | 359.92 | 129.83 | 359.59 | 117.89 |
| file | import | 13 | 266.63 | 107.64 | 232.11 | 73.08 |
| file | open | 12 | 24.29 | 18.01 | 18.46 | 8.78 |
| file | cold | 12 | 220.70 | 76.24 | 191.27 | 48.48 |
| file | warm | 12 | 202.20 | 64.67 | 183.79 | 47.48 |
| file | commit | 12 | 208.79 | 79.87 | 199.05 | 64.75 |
| file | reopen | 12 | 23.33 | 19.89 | 23.24 | 19.05 |
| file | restart | 12 | 186.72 | 65.83 | 183.68 | 59.72 |
| file | all | 85 | 1132.68 | 432.15 | 1031.60 | 321.34 |
| file | balance_ops | 4 | 5.01 | 4.65 | 2.50 | 1.85 |
| file | calculator_ops | 4 | 4.20 | 3.48 | 1.19 | 0.80 |
| file | linux_net | 4 | 3.11 | 2.46 | 1.25 | 1.11 |
| file | builtin | 4 | 1.22 | 1.04 | 1.13 | 0.96 |
| file | syscalls | 4 | 3.76 | 2.97 | 3.60 | 2.43 |
| file | libc | 4 | 6.93 | 5.82 | 3.68 | 2.36 |
| file | 0009-syscall-hello-world | 4 | 1.67 | 1.54 | 1.50 | 1.20 |
| file | stdlib | 4 | 41.15 | 25.07 | 36.71 | 19.60 |
| file | bootstrap_scalar_stdio | 4 | 25.35 | 13.37 | 20.61 | 11.09 |
| file | 0001-hello-world | 4 | 43.05 | 17.73 | 27.60 | 11.82 |
| file | bootstrap_spg_framing | 4 | 323.47 | 74.34 | 299.49 | 55.41 |
| file | bootstrap_rust_compiller | 4 | 359.48 | 134.12 | 358.53 | 111.80 |

Total measured server CPU fell 65.7% on SQLite and 68.9% on File.
Summed request wall fell 58.5% and 61.8% respectively. Most CPU savings
came from framing and compiler operations. The same number of solver
starts was required in both arms. This comparison measures the integrated
cache changes since Wave 6's earlier cache merge, without attributing
the gain to a single change.

24 SQLite requests and 14 File requests took longer in elapsed time.
15 and 12 respectively used more CPU. SQLite linux_net restart rose from
0.954 to 2.401 seconds and File balance_ops reopen rose from 2.150 to
3.025 seconds. File libc restart rose from 1.357 to 1.858 seconds even
though libc's four-phase total improved on both stores. SQLite balance,
calculator, linux_net and builtin four-phase wall totals regressed.

These are single observations. Both binaries and both stores ran
concurrently on four shared cores. Some authoring, controls and the
separate historical recovery overlapped the timed series. The arms
reached later phases at different times, and the baseline finished
under lighter contention. Repetition is needed for per-package latency
estimates. The 25 completed calls in each initial stale-input attempt,
the compiler probe and diagnostic imports are excluded from all paired
totals. No final cross-product replay or libm verification was performed.

## Integrated sample

Both stores matched on 85 requests per store, including server-reported
cache counters, independent journal solver starts, statuses, projections,
dependency checks, archive and identity digests. The request digest in
the JSON uses the comparator's comparable fields in trace order. Imports
are interleaved with workspace operations. Each package is opened and
verified once after import, verified again without edits, and committed.
The next daemon reopens and verifies all twelve. Only then is libm
imported. A third daemon lists the exact 13 selections and inspects each
full functions and binding projection. CPU covers the daemon at 10 ms
resolution excluding children. Wall includes child waits. Neither includes
startup, inventory checks or process shutdown.

The 12 workspace targets cover 153 functions and 149 selected implementations.
The 13 imports cover 274 and 262. These are counts per owner, not proof
counts. The earlier [libm UNKNOWN](implementation-073-075-maintained-cache.md#paired-libm-checkpoint)
stands for its 121 rows and 113 selected pins. There was no libm workspace
request, solver deadline retry or preloaded verifier state.

| Phase | Generation hit/miss | Disk hit/miss | Verdict hit/miss | Run hit/miss | Direct Z3 | Boogie batches |
|---|---:|---:|---:|---:|---:|---:|
| Import | | | | | 12 | 1 |
| First verify | 51/26 | 0/14 | 98/68 | 0/65 | 57 | 3 |
| Warm verify | 66/0 | 0/0 | 166/0 | 52/13 | 0 | 0 |
| Commit | 66/0 | 0/0 | 166/0 | 52/13 | 0 | 0 |
| Restart verify | 50/29 | 39/0 | 180/0 | 52/13 | 0 | 0 |

The 52 local run hits on each repeated phase are framing checks already
included in verdict totals. Each avoided a solver check. The 14 additional
restart hits occur in syscalls (10) and stdlib (4) after the other packages
have been committed. No package rows or certificate rechecks occurred in
this sample. The current compiler used 22 verdict hits and zero starts
in each of the four workspace phases, including its first verify.

Balance, calculator and linux_net were VERIFIED. Builtin, syscalls,
syscall hello and scalar stdio recorded assumptions. Hosted hello was
TESTED_WITH_ASSUMPTIONS. Libc, stdlib, framing and the compiler were
PARTIALLY_VERIFIED. These observations do not change target, foreign,
hardware, native or proof admission.

## Independent controls

82 focused server tests passed on the merge, including concurrent
replacement. The selected repin platforms control passed on both stores,
with three stale cases each and matching refinement context. Generation
and changed-input reuse controls passed. Both binaries passed
verification_record_checks_target, verification_certificate_target and
package_certificates_target. With raw VERIFIED rows retained on both
stores the local evidence test recorded 1, 0, 1, 1 Z3 starts for cold,
ordinary proof damaged with independent evidence intact, both damaged
and both removed. The package certificate test recorded two package hits
and 18 independent sequence checks. Its damaged and swapped certificate
controls still reached the solver.

## Reproduction

Use a fresh output directory and the [earlier archive setup](implementation-073-075-recovered.md).
PREVIOUS contains the pre-Wave 6 reconstructed inputs. Use the same
absolute ARCHIVES directory for all four arms. The original measurement
used fresh libc and hosted hello publications prepared before the
same recipes were assembled into the refresh driver. Regenerated run
bytes may differ from the recorded input digests.

```bash
set -eu
tests=draft/build/server/tests
export PYTHONPATH="$PWD/$tests:$PWD/tools/bootstrap:$PWD/tools"
python -B "$tests/verification_composed_sources.py" "$CANDIDATE" "$PREVIOUS" "$WORK/refresh"
ARCHIVES="$WORK/refresh/archives"
set -- balance_ops calculator_ops linux_net builtin syscalls libc \
  0009-syscall-hello-world stdlib bootstrap_scalar_stdio 0001-hello-world \
  bootstrap_spg_framing bootstrap_rust_compiller
pids=()
for store in sqlite file; do
  for arm in BASE CANDIDATE; do
    python -B "$tests/verification_maintained_cache.py" "${!arm}" "$ARCHIVES" \
      "$WORK/$arm-$store" --store "$store" --wave6 --import-libm "$@" &
    pids+=("$!")
  done
done
for pid in "${pids[@]}"; do wait "$pid"; done
python -B "$tests/verification_admission_compare.py" \
  "$WORK/BASE-sqlite" "$WORK/CANDIDATE-sqlite" "$WORK/BASE-file" "$WORK/CANDIDATE-file" > paired.csv
```
