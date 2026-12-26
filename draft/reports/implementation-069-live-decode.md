# Verified live table decoding during admission

Baseline `8c955357e70d2d75174509cecd8eda54cdc4cd6d`.
Implementation `33941e317776c61bb7395eecfaf9dc4547b1567a`.

## Boundary

The [previous paired replay](implementation-069-request-parsing.md)
performed 833 table scans, or 49 loads of 17 tables. The existing
request-local validator already avoided repeated validation of identical
typed functions in a single operation. Many fresh checks were caused by
decoding the active publication on each new operation.

The isolated base lacked the wire reader from `b211c00f3`. Commit
`6e270537bbe634cdcd4e519326c205792afff5a0` ports that reader and its
library test, preserving the base's admission timing. If integrating
with that work, keep a single UnifiedScan implementation. No parameter
discovery code was changed.

The [server cache](../src/server/live_decode.rs) belongs to a single
open store and holds only successful live table decodes and their
derived feature indexes. A package name locates a candidate. Admission
requires all of the following on every use.

1. Read package.pb, reject ambiguous metadata and check the exact name,
   selection and catalog key. Compare the entire decoded program with
   the active catalog, including manifests, tables and run rows.
2. Read the current supported manifest, check the closed table set,
   decode each canonical index and compare it to the index verified
   against the original scan. Check magic, size, every frame byte and
   EOF for every dump. The capture comes from the decoder's own reads.
3. Check the current feature sidecar under the existing optional-index
   rule. A malformed live input is an error. Different wire bytes that
   may represent a legitimate re-encoding require the full decoder and
   exact comparison again.

External import sources still use the full loader. Call membership,
active dependency resolution, target selection, current graph validation,
obligation generation and proof eligibility retain their original routes.
In particular, matching a stored verification run does not grant it any
authority. The cache is in memory only. Replacement clears it. At most
four entries and 8 MiB of compact serialized decoded data are retained,
plus up to 16 MiB of captured dump data per entry and the accompanying
validated indexes. These are logical limits, excluding allocator overhead.
Oversized captures fall back to validation without retention.

## Reproduction

Use the [same Linux build settings](implementation-069-same-store-admission.md)
for both commits. From `draft/build/server` with both binaries available
and the repository solver environment, run

```sh
work=$(mktemp -d)
taskset -c 0 python3 -Bu tests/verification_live_decode.py "$base" "$candidate" "$work" file &
fp=$!
taskset -c 2 python3 -Bu tests/verification_live_decode.py "$base" "$candidate" "$work" sqlite &
sp=$!
wait "$fp" && wait "$sp"
```

Each store runs two pairs in opposite order, with separate new directories
and pinned CPU affinity. Each run uses the same 31 HTTP MCP requests as
the parser replay, including all four imports, a framing same-pin edit,
F80 and scalar authoring, failed admission and a failed numerical commit,
cold and warm verifies, commits and new-daemon recovery. The additional
live corruption probes are outside the timings. Request wall includes HTTP
and child processes. CPU is per daemon and excludes solver children.

## Counts per run

| Request group | Table scans before → after | Validated functions before → after | Packages compared successfully |
| --- | ---: | ---: | ---: |
| Import | 170 → 153 | 148 → 148 | 1 |
| Apply | 68 → 0 | 93 → 93 | 4 |
| Open | 85 → 34 | 215 → 80 | 3 |
| Verify | 357 → 0 | 448 → 448 | 21 |
| Commit | 153 → 34 | 131 → 131 | 7 |
| Total | 833 → 221 | 1035 → 900 | 36 |

All 36 hits still checked each of 17 dump/index pairs. Each replaced
one stored graph reconstruction. A new daemon starts empty. Its recovery
reads can populate the cache before the timed reopen and verification.
No retained data crosses daemon restarts. Function validation fell on
open only. Edited and assembled graphs still require their own typed
validation. No additional solver avoidance is claimed.

The SHA-256 of the sorted JSON file-digest map was
`c5e31599619fa03e9f42a5d3da1773c7405d898693bee7258a79f6228cc64c59`.
The map includes 140 files across four publications, including metadata,
feature sidecars, functions, imports, contracts, obligations, bindings and
indexes. It excludes only verification_runs.dump and its index per package
because run timestamps and toolchain digests differ. Both files are still
authenticated live.

Per run the 17 journal entries reported 80 direct Z3 starts (including
10 for the deliberate mutant commit), one Boogie batch, 156 local history
hits and 96 history misses. Of the misses, 60 lacked candidates, 36 had
unadmitted candidates and 44 were satisfied by secondary receipts. The
selection reused zero package rows and rechecked zero certificates.
Generation hits/misses were 69/18, generation disk 6/4 and verdicts
406/73. Warm verify, commit and restart phases for both maintained roots
started zero solvers. The bounded trace compares obligation/context pairs
between executables, and exact sampled triplets including checker within
each run. It covers nine stdlib keys, 16 cold framing keys and 32 framing
keys in later phases.

## Timing

Milliseconds per run, before → after. Pair 0 ran baseline first, pair 1
ran candidate first. Stage times may overlap. Comparison includes the
catalog comparison and all table and index reads. Sidecar is the hit-path
feature check. Full request totals include misses and cache insertion.

| Store and pair | Wall | CPU | Scan dumps | Stored graph | Compare | Sidecar | Validate functions |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| file 0 | 56651 → 47095 | 51950 → 44360 | 5541 → 1854 | 2760 → 862 | 0 → 109 | 0 → 7 | 2912 → 2503 |
| file 1 | 53068 → 47235 | 50340 → 44620 | 5403 → 1977 | 2764 → 1053 | 0 → 125 | 0 → 8 | 2897 → 2567 |
| sqlite 0 | 59392 → 46698 | 56380 → 44370 | 5907 → 1821 | 3078 → 973 | 0 → 116 | 0 → 6 | 3182 → 2375 |
| sqlite 1 | 51831 → 45138 | 49260 → 42810 | 5739 → 1688 | 2545 → 722 | 0 → 116 | 0 → 6 | 3040 → 2423 |

The next table combines stdlib and framing request wall times.

| Store and pair | Cold verification | Warm verification | Commit | Restart verification |
| --- | ---: | ---: | ---: | ---: |
| file 0 | 7651 → 6743 | 6556 → 5948 | 8987 → 7874 | 9342 → 8524 |
| file 1 | 7633 → 7189 | 6708 → 5675 | 8725 → 7836 | 8480 → 7554 |
| sqlite 0 | 8183 → 7029 | 7034 → 5823 | 9444 → 7827 | 9459 → 7445 |
| sqlite 1 | 7393 → 6267 | 6195 → 5372 | 8636 → 7531 | 8326 → 8318 |

Mean full workload wall time fell 14.0% on File and 17.4% on SQLite.
All four full workloads used less wall and server CPU time. Individual
requests can still regress. Two pairs are a focused check, insufficient
to predict CI duration. Controls ran on CPU 3 during part of pair 0.

## Adversarial coverage

The library test `unified_scan_requires_every_live_frame_and_index`
checks changes to every dump and index plus an altered compressed body
under unchanged headers. The main driver corrupts the live stdlib manifest
after restart on both builds and requires verification to refuse it.

On each candidate backend a warmed daemon rejected seven same-size
edits with original mtimes restored (package metadata, manifest, function
index, functions, bindings, verification runs and features), a missing
bindings dump and a commit with a corrupted provider. Each restoration
allowed the next open. The final source map stayed unchanged.

The following candidate controls also passed.

* `verification_record_checks_target.py` observed direct checks 1, 0, 1,
  1 per store across receipt and provenance corruption.
* `verification_proof_trace.py --pairs 1` checked changed toolchain,
  provider rebind, changed premises, incompatible refinement and unchecked
  imports.
* `unified_lifecycle_repin_e2e.py` and `unified_selected_repin_e2e.py`
  checked successful replacement, stale inputs, conflicting commit,
  selection, effects and cleanup.

The remaining 221 scans include imports, first live opens and staged
publication checks. No broader CI matrix or solver campaign was run.
