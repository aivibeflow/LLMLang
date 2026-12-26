# U135 cold package evidence on Linux x86-64

A fresh framing workspace saved **two direct Z3 checks out of 52** on
each store. The matching providers still needed ten direct checks during
import. No consumer acquired a producer's private cache. No proof status
changed. [Machine observations](implementation-073-075-package-replay.json)
include query digests, projections, server hashes and import inventory.

## What the CI counts measure

The [Required job for run 51928078449](https://github.com/aivibeflow/LLMLang/actions/runs/51928078449/job/160555265941)
summarized ten journals separately from this experiment. It reported
2,708 operations, 5,510 direct Z3 starts, 31/427 history hits, ten
package saves, 21 local saves and 17 certificate rechecks. Rechecks can
overlap the saves. The numeric suite alone started 2,774 checks without
a history lookup. ABI had 1,105 starts and 0/21 hits. Authoring had
9/160 hits (six package) and syscall packages 22/241 (four package).
Those two suites accounted for all 31 hits.

History lookup applies to eligible sequence and typed construction
obligations after deriving the current candidate. A numeric solver
request, a provider check or a fresh negative example need not even
have a corresponding history candidate. Numeric tests include fresh
narrowing and floating-point obligations. Authoring deliberately swaps
and corrupts proofs and edits a body under the same rule. Aggregate
journals omit exact pins, per-query miss reasons and test identities.
They cannot tell us how many starts are avoidable. No CI delta is claimed.

## Why archive size misleads

At `f70c69099edc6f33e90726429f1d2c62c51ca356` the original
[Wave 6 set](implementation-073-075-wave6-reuse.md) had 13 roots,
274 functions and 262 selected bindings. A fresh SQLite import and
`inspect_spg` census matched every earlier archive digest, version, import
map and functions and binding digest. Count the values in
`tables.verification_runs` by status and by optional certificate format.
Of 6,029 rows, 4,710 were VERIFIED, 1,246 UNKNOWN, 54 conditional, ten
PASSED, five NOT_RUN and four ASSUMED. **None carried a certificate.**
The older stdlib with two portable witnesses is a different publication.
Libm alone had 5,300 rows. It was imported and inspected only. Its prior
UNKNOWN workspace result stands.

Under ADR 069 a solver-only result requires an owner-private marker
binding the complete row to the exact current proof key and toolchain.
An imported status cannot mint that marker. The independent alternative
is to replay a certificate against the current query and current premises.
The historical projection still filters candidates. Provider compatibility,
platform scope, selected content and dependency evidence stay on their
existing paths.

## One publication, four fresh consumers

The original framing publication had 540 history rows, 536 VERIFIED.
An ordinary SQLite `commit_workspace` at
`48a34885c8fa3e841bc89d427803c34c0282aedf` ran 52 direct checks and
issued two certificates. The checked-in active publication uses its
complete history dump and index. All 540 prior rows survive among 836
rows. Every other binary table is byte-identical. The history files
grew by 92,282 bytes combined. The VersionHash remains
`f405fb9312b8637d040472a7d3029a339282185fac11d32959e3cc652bca1f0a`.

The existing complete-valuation checker now evaluates a narrow class
of atoms in the original wire. It handles literal range, greater-than
and equality tests and binary distinctness between literals or choices
of two literals guarded by a declared Boolean. It accepts only canonical
signed i64 literals. It has no integer variables, arithmetic evaluation
or solver model. The existing bound of eight Boolean inputs, exact wire
and language digest, and one independently checked false assertion per
valuation remain. The two body checks are `ordering_trit(result)` (one
valuation) and `selected_record_writes()` (two). A malformed witness or
unsupported query falls back to the ordinary proof route.

Both servers consumed that same publication and the Linux builtin,
syscalls and stdlib providers, 93 functions and 93 bindings total.
BASE uses the prior integrated server from `591ed64f`, unchanged in
f70c6909. CHECKER is 48a34885. Each row applies separately to File
and SQLite. Import counts come from the solver journal. Workspace
counters agree with journal counts. A start counts a direct check,
not necessarily a distinct OS process. Neither arm started Boogie.

| Arm and phase | Z3 | History hits / lookups | Package saves | Local saves | Cert rechecks | Verdict hits / misses |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Both, all four imports | 10 | — | — | — | — | — |
| BASE first verify | 52 | 0/54 | 0 | 0 | 0 | 22/52 |
| CHECKER first verify | 50 | 2/54 | 2 | 0 | 2 | 22/50 |
| BASE warm, commit, restart each | 0 | 52/54 | 0 | 52 | 0 | 74/0 |
| CHECKER warm, commit, restart each | 0 | 52/54 | 2 | 50 | 2 | 72/0 |

Both restart arms had two disk generation hits. The certificate path
accounts for two fewer verdict lookups. No raw package verdict was
accepted. Repeated phases already avoided all starts, so only the
first verify saves new work. All twelve verification responses agreed
on projection, check-status digest, two query digests and
PARTIALLY_VERIFIED. The ten import starts all came from stdlib. Its
captured queries include sequences, arrays and quantified assertions.
Generalizing the gain would need independently checkable proof support
for more routes or a separate decision about trusted provenance.
Neither change is included.

## Reproduction

Use the [same environment and release flags](implementation-073-075-record-checks.md)
with `unified-conformance`, Rust 1.85.1, Z3 and Boogie. Set BASE and
CHECKER to absolute server paths built at f70c6909 and 48a34885
respectively. Run in the repository root with assertions enabled.
Output must go to fresh directories. A publication can have new run IDs
and timestamps. Always compare the two readers on the same producer
output. The producer compares every prior history row and all other
binary files. Using the active package directly skips the producer step.

```sh
set -eu
work=$(mktemp -d)
t=draft/build/server/tests/framing_certificates_target.py
git archive f70c69099edc6f33e90726429f1d2c62c51ca356 draft/packages/bootstrap_spg_framing |
    tar -x -C "$work"
python3 -B "$t" publish "$CHECKER" "$work/pub" "$work/draft/packages/bootstrap_spg_framing"
source_path=$(cat "$work/pub/source")
for store in file sqlite
do
    python3 -B "$t" baseline "$BASE" "$work/$store-old" "$source_path" --store "$store"
    python3 -B "$t" consume "$CHECKER" "$work/$store-new" "$source_path" --store "$store"
done
```

Each consumer records all counters and verifies the existing package
certificate against the exact response payload and run ID on a hit.
Compare `projection`, `status`, `queries` and `checks` across all
verify rows in `observations.json`. Only the checked run can account
for each advertised package save. The history-bearing graph still has
the two historical misses per repeated phase.

## Reasserting the current import pin

The additional SQLite CHECKER run exposed a loss before history lookup.
`apply_change_set` erased both verification tables on every ordinary edit,
including a new revision reasserting the identical stdlib import. First
verify had 0/54 hits, 52 starts and two newly generated certificates.
Warm verify had two rechecks, **both local**, and zero package saves.
The driver stopped at the failed package-hit assertion. Both responses
are retained as `checker_only_partial`.

The fix preserves lookup candidates only for a change set consisting
entirely of pinned native package puts with exact equality of the
selection and full package before restamping. It checks the entire
package again after materialization. Any difference discards prior
history. A real repin or mixed edit follows normal invalidation.
The server advances the revision, validates membership, regenerates
resolved call obligations, checks live dependencies and replays the
current proof. No revision report is reused.

For the paired edit control, use the matching
`draft/build/server/tests/verification_maintained_cache.py` from each
arm. Both must read the **same refreshed** active package directory.
The BASE script from f70c6909 expects zero package hits and the final
script expects two. With the final checkout, put the BASE script in a
temporary sibling file in the same tests directory so relative catalog
and fixture paths stay identical. Set FINAL to the final conformance
server. The four sources here are all checked in.

```sh
tests=draft/build/server/tests
driver=$(mktemp "$tests/reapply-base.XXXXXX")
trap 'rm -f "$driver"' EXIT
git show "f70c6909:$tests/verification_maintained_cache.py" > "$driver"
for store in file sqlite
do
    python3 -B "$driver" "$BASE" "$work" "$work/base-pin-$store" \
        --wave6 --reapply --store "$store" bootstrap_spg_framing
    python3 -B "$tests/verification_maintained_cache.py" "$FINAL" "$work" "$work/new-pin-$store" \
        --wave6 --reapply --store "$store" bootstrap_spg_framing
done
```

All four 11-request traces agreed on archive and identity digests,
versions, the edit digest (revision, identities, affected functions
and diagnostics), publication projection, statuses and dependency
digests. Each verify still reported 136 dependency checks. Every
workspace counter matched its corresponding no-edit arm above. Thus
the same-pin path also goes from 62 to 60 direct starts including
imports, with no starts on warm, commit or restart. FINAL read the
proofs issued by the separate CHECKER binary with its own current
checker. No private files were copied.

| Same-pin run | Server CPU seconds | Request wall seconds |
| --- | ---: | ---: |
| File BASE | 109.42 | 215.87 |
| File FINAL | 94.42 | 99.88 |
| SQLite BASE | 113.91 | 214.38 |
| SQLite FINAL | 97.38 | 105.14 |

These sums exclude out-of-band inspections. Builds and controls ran
concurrently with unequal contention. The durations are descriptive,
with no attributable latency claim. The counted reduction is two
solver checks per cold framing verification.

## Independent controls

* `current_framing_catalog_e2e.py` at CHECKER recovered the publication
  from clean Git on both stores, built and executed the existing O0
  control, and refused truncated run history, altered manifest, package,
  function index, obligation dump, stale receipt and live provider drift.
  The default profile still refused the unsupported build.
* `verification_record_checks_target.py` on FINAL measured 1, 0, 1, 1
  direct starts per store for cold, intact provenance, damaged and
  missing evidence. `package_certificates_target.py` separately exercised
  corrupt and exchanged Boolean payloads in disposable JSON state,
  a changed body, altered run and changed tool. The historical stdlib
  control still had two package hits and 18 sequence checks.
* `verification_certificate_target.py` independently checked typed Alethe
  replay, a changed range, absent producer and unusable checker.
  `verification_reuse_target.py` and `verification_generation_target.py`
  covered tool image and settings, renderer, generation storage and pin
  changes. The selected-repin platform controls exercised stale inputs on
  both persistent stores.
* The Rust checks cover literal syntax, both branches, mixed assignments,
  forged witnesses, malformed retained history, true pin changes,
  transaction replacement and raw imported verdict refusal.

FINAL is `99a00e97e7b400e5057f219fc2e06d4c430448fe`. The focused Rust suite passed 30 tests, including the five explicit Z3 controls, with zero failures or ignored cases. The unified coverage check passed. No full matrix or libm workspace retry was run.
