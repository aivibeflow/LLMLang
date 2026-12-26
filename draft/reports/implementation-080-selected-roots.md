# Wide square roots on the selected libm graph

Starting at `2f2777061656309ac4e0e7a3d452cd4a17a23c70`, the
[previous ledger](implementation-080-selected-groups.md) had ten open
IDs. This [record](implementation-080-selected-roots.json) measures two
five-implementation closures against unchanged linux-core libm
`a8d5a70d86c5d6d0570a61fd490a5e162ecbf9cfc1adb94796917dffa4313a27`.
Each run retains all 388 obligation IDs. Every job outside the selected
closure stays deferred. All positive workspace reports remain UNKNOWN.
There is no cross-request proof import, package verdict or commit.

## Which premises changed

The [isolated F64 exercise](implementation-080-modular-sqrt.md) used
the same body `f90f7f390f`, provided contract `bb0af53b53` and public
relation `2dd95ba8e0`. The four direct compatibility rows match exactly.
Their v1 context in `server/obligations.rs` covers language and registry,
both provided contracts and the direct dependency selection. The edge
itself pins caller, callee and required contract.

Floating body and public IDs also use the full v2 projection in
`server/verification_runs.rs`. It includes manifest, selected tables,
call graph, provider inputs and target. Replacing the small graph and
its forwarding caller with the publication changes the body ID from
`22114c52ef` to `6b8c1434e1` and the public ID from `c55b3608e7` to
two interface-specific rows `19181053cc` and `a78d94c6eb`. The
toolchain digest also changed from `65f5cb113d` to `3b53f2fe93`.
No isolated result supplied evidence here. Thirteen of the fourteen
current F64 check rows match the isolated proof diagnostics, including
the four direct summaries. The additional alias requires another public
check. This compares recorded premises and results, not SMT byte streams.

Both closures prove helper bodies before using their summaries. The
eight required contracts equal the respective helper guarantees and
each has its own call refinement check. Seven calls also require
proof of the argument domain. F64 requires positive finite input for
normalization and the two exponent masks for the normalized helpers.
The reconstruction helper has no input requirement. F80 normalization
and exponent extraction exclude negative, exceptional and zero inputs.
The two normalized helpers require sign-exponent words 0x3fff and
0x4000 respectively. The report includes all seven predicates. The 88
F64 and 98 F80 body guarantees remain separate from the five and six
public guarantees for the two pairs of aliases.

## Measurements

The two stores ran concurrently per width. Timings are verify wall
seconds excluding import. Direct Z3 starts include the full selected
closure and other mandatory checks. Receipt lookups include individual
dense guards. No timeout or solver scheduling change was made.

| Scope | File wall / starts | SQLite wall / starts |
|---|---:|---:|
| F64 fresh | 208.604 / 632 | 208.513 / 632 |
| F80 initial fresh | 246.966 / 492 | 248.018 / 503 |
| F80 continuation | 245.651 / 262 | 245.233 / 249 |
| F80 separate launcher | 248.689 / 467 | 248.132 / 436 |
| F80 fixed environment fresh | 247.055 / 451 | 247.612 / 451 |
| F80 fixed environment second | 245.591 / 248 | 245.783 / 258 |
| F80 fixed environment final | 117.641 / 337 | 123.456 / 330 |

The F64 closure completed 14 selected jobs and 11 current IDs,
including the five open ones, per store. No prior verdict hit was
needed. The first F80 requests checked both public aliases and all four
helpers but exhausted the 240 s family limit on different guarded
subnormal result clauses (`5ded996678` and `6207c06614`). Eight later
jobs lacked budget. They represent four edges since each needs both
refinement and precondition. The first continuation hit 140 and 149
receipts and reached the last two rule hashes (`fc30bd6a3b` on File,
`fc20d0ba69` on SQLite). Reopening separately hit zero receipts,
missed 404 and 381 respectively, and exhausted the deadline earlier.

For the fixed environment run, each store kept one daemon and one
unchanged revision. The driver permits at most two additional requests
on a timed body, stopping on a repeated pending rule or a continuation
with no hits. The server revalidates summaries and exact guard keys.
A receipt for a guarded conjunct is useful only for its exact assertions.
The driver never combines partial sets of guards itself.

Both fixed-environment cold runs stopped at rule 32. The second requests
had 110 hits each and reached rules 87 and 89 respectively. The final
requests had 266 hits / 43 misses and 273 hits / 36 misses. Both
verified all 15 selected F80 jobs, including the body under all four
current summaries, and all 11 closure IDs. No package-history verdict
or certificate replay was credited. The three fixed-environment F80
requests total 1,036 starts in 610.287 s File and 1,039 in 616.851 s
SQLite. Counting the earlier incomplete F80 attempts as well gives
2,257 starts in 1,351.593 s and 2,227 in 1,358.234 s respectively.

**All ten remaining IDs now have matching checks on both stores.**
The two bodies and eight edges bring cumulative coverage to 388/388.
Each completed root request had only 44 VERIFIED and 344 UNKNOWN
records in its own report. This is separate evidence of complete
ID coverage, with no claim of a single successful cold verify.

## Why the restart missed

`floating_native::ReceiptCache` fingerprints the complete sorted process
environment, server, architecture, OS, Z3 and deadline settings before
hashing language, registry and job. Guard receipts further bind the
assertions and summary mode. Current summaries still have to pass the
premise check. The daemon removes its transport token before starting
worker threads. Equal verification-run toolchain digests alone do not
imply equal local receipt keys.

On the identical words workspace, three successive daemon launches
changed only the experiment marker A → B → A in the parent environment.
All 69 selected floating rows matched after excluding the reuse flag.
Both stores retained the original receipt files through the B launch.
Restoring A recovered 69 floating checks plus 11 local history hits
per store. Both A and B cold launches missed all 11 history lookups.
Package-supplied verdicts and certificate rechecks were zero throughout.

| Marker | File wall / starts | SQLite wall / starts | Hits / misses each |
|---|---:|---:|---:|
| A fresh | 24.366 / 303 | 23.209 / 303 | 0 / 80 |
| B restart | 25.821 / 303 | 20.326 / 303 | 0 / 80 |
| A restored | 6.681 / 0 | 7.389 / 0 | 80 / 0 |

This reproduces the earlier complete miss by changing receipt
eligibility alone. The earlier cold and restart diagnostics matched
and had the same toolchain. The earlier cold and restart scripts ran in separate command launches.
A non-secret diagnostic comparison confirmed this host changes
`CODEX_TOOL_CALL_ID` between launches. That alone changes the sorted
environment and excludes reuse even if every other field matches.
The original environment snapshots were not saved, so other differences
cannot be ruled out. No new cache
or relaxation of environment identity is proposed.

## Reproduction

Use a fresh OUT and the prior locked unified-conformance release server
(SHA-256 `99e7912380412743690827f24be57b9c6bed91ff7ad208697ed755ede845fc61`),
Z3 4.13.3 and the same toolchain. Keep assertions enabled. The comparison
checks the selected publication, all current IDs, digest, prerequisite
summaries, call refinements and argument domains. It rejects six offline
mutations per width and store covering the required contract, precondition,
summary, toolchain, body ID and body contract. Unified coverage passed.

```sh
export PYTHONPATH=draft/build/server/tests:tools/bootstrap:tools
for name in sqrt_f64 sqrt_f80
do
  for store in file sqlite
  do
    python -B tools/bootstrap/check_selected_float_roots.py \
      "$SERVER" "$OUT" "$store" "$name" &
  done
  wait
done
for store in file sqlite
do
  python -B tools/bootstrap/check_selected_float_restart.py \
    "$SERVER" "$OUT" "$store"
done
python -B tools/bootstrap/compare_selected_float_roots.py \
  "$OUT" "$OUT/file/sqrt_f64/tables.json" "$OUT/report.json"
```

The commands reproduce the bounded checks. The archived JSON additionally
retains the earlier interrupted F80 series under cold, resume and finish
(the separate launcher). The subsequent uninterrupted series is prefixed
with pinned_. The comparison reads this optional series under OUT/pinned.
The restart controls overlapped the F64 run. The separate-launch failure
overlapped the beginning of the fixed-environment F80 run.
Timings are observations on this host. The previous experimental
schedule, mixed corpus and full release matrix were not run.
