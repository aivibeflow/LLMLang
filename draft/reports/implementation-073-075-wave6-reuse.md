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
