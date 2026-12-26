# U135 portable proof replay across the twelve recovered Linux packages

The [measurements](implementation-073-075-copy-replay.json) use the
[Wave 6 selection](implementation-073-075-wave6-reuse.md) without libm,
covering 153 functions and 149 selected implementations. The two new
proofs remove **two direct Z3 starts per fresh store** during stdlib
import. The same proofs replay on subsequent checks. Several of those
checks already used private receipts in BASE, so their replay counts
cannot be added to the reduction in starts.

## Exact scope

BASE is `cce10ff2e8e987ec57d727ec6f5b93f5c2818dcc`. I first ran a
SQLite census over its original publications. I used the ordinary
workspace verification and commit path on all twelve roots. The first
hosted hello probe omitted its process opt-in and correctly refused
verification. Reopening with the maintained five process cases enabled
passed. The paired runs use that option from the start.

The original checker generated only another copy of the existing
shared framing proof. On the refreshed inputs, first workspace reports
contain 67 sequence checks with history keys, 65 first occurrences
within the twelve reports and 62 distinct query digests across owners.
A common wire does not transfer authority between owners. The inventory
in the JSON lists the actual predicates and keys, with one entry per
reported check. The following counts concern the outer workspace reports.

| Package | Checks with keys | Distinct wires in package | Replayed distinct wires in NEW |
| --- | ---: | ---: | ---: |
| bootstrap_spg_framing | 55 | 54 | 46 |
| stdlib | 10 | 9 | 2 |
| libc | 1 | 1 | 0 |
| bootstrap_rust_compiller | 1 | 1 | 0 |
| Remaining eight | 0 | 0 | 0 |

The Linux stdlib has three newly provable obligations. The zero-offset
copy is `owns_utf8_copy(value)`. Both `appends_utf8(value, other)` and
`appends_utf8_scalar(value, other)` use the append-offset wire. The
existing checker could already handle the integer cuts. It rejected
the two lookup names and treated the conditional end as opaque in
inequalities. The extended parser accepts only the additional unary
Int-to-Int symbols `before` and `source`. Their values remain arbitrary.
For this grammar the checker splits `x < ite(c, a, b)` into the Boolean
choice of `x < a` and `x < b`, charging the existing work budget.
The same checked integer derivations must close every residual branch.

The SQLite producer at `d412f6e2f61804ea6e8b9a8fe322cdb1858831b2`
imported the three previous provider roots and committed stdlib
without edits. All 90 previous rows survived among 135, of which 99
are VERIFIED. Each new certificate is 169 bytes including its exact
64-byte wire key. Their combined payload is 507 bytes, with 338 bytes
across distinct wires. A second clean publication reproduced all
three obligation and payload hashes. Only the active Linux stdlib
verification_runs dump and index changed, growing by 14,681 bytes
together with the other normal history rows. The other eleven packages
keep their earlier files. Across the twelve publications 51 certificate
rows cover 48 distinct keys among 1,632 runs, 1,541 VERIFIED. The
local size preference and the independent reader limits are unchanged.

## Import scope

With just the new checker, import still started ten checks, and first
workspace verify replayed two certificates. Import runs a selected
Linux output check before admission. It generated the exact queries
but had no history candidate. NEW gives that check a separate
certificate-only index for unified Linux x86-64 executables without
foreign resolution context. It hashes the owner, selection and exact
providers already chosen for this output using the existing projection.
A changed projection cannot match the stored obligation.
It never resolves extra slots to create a match. The scoped index is
used only for sequence checks and contains no plain verdict rows.
The checker re-derives the wire from the current plan, matches the
caller, contract and rule, and verifies the complete proof. Ordinary
platform checks, state checks, provider discharge, native assembly and
admission remain required. No Alethe, solver provenance or foreign
authority changed.

In separate traced runs on both stores, both import output passes
accepted the same two queries. BASE started ten and then zero checks.
NEW started eight and then zero. An exchange of distinct witnesses
and a damaged first branch in the third witness, with fresh valid
dump indexes, restored exactly the original ten query digests. Neither
the unchanged run IDs nor their VERIFIED status sufficed. The ordinary
first workspace report replayed two intact proofs and zero damaged
ones on each store. Five satisfiable changes to the actual wires
(strict capacity, wrong source lookup and wrong append offset) were
confirmed separately with Z3 and refused by the fragment checker.

## Matched requests

The four fresh twelve-package arms read the same refreshed archives.
Each arm interleaved import, open, first verify, warm verify and commit
per package. A second daemon reopened each workspace and verified it.
The public driver compares the full import maps, versions, selection
and function hashes, publication projections, sequence identities and
statuses, dependency digests, counts and all recorded solver starts.
Generated private run IDs include timestamps. The comparator keeps
their source and obligation identity, and compares imported IDs exactly.

| Per store | Direct Z3 BASE → NEW | Boogie batches | Outer package proofs BASE → NEW | Outer local history hits | NEW checker invocations |
| --- | ---: | ---: | ---: | ---: | ---: |
| Import | 12 → 10 | 1 | — | — | 12 |
| First verify | 11 → 11 | 3 | 46 → 48 | 0 | 60 |
| Warm verify | 0 → 0 | 0 | 46 → 48 | 6 | 60 |
| Commit | 0 → 0 | 0 | 46 → 48 | 6 | 60 |
| Restart verify | 0 → 0 | 0 | 46 → 48 | 6 | 62 |

The outer report counts each replay as one saved check and one certificate
recheck. The journal also captures the nested Linux output passes that
use these proofs. On first verify the request counters therefore show
60 hits across 124 lookups in NEW, compared with 46 across 65 in BASE.
The extra 12 rechecks are two passes on stdlib and one each on scalar
stdio, hosted hello, framing and the compiler. They check the same two
copy queries. After reopening, syscalls also triggers an output check
against the now-populated catalog, adding two more rechecks. Only the
first stdlib import pass displaced solver starts.
Direct starts across all phases fell from 23 to 21. Import still needs
one check each in libc and the compiler and eight in stdlib.

## Timing and repeated work

Each arm ran 84 public operations. Wall time sums client requests.
CPU covers the server in 10 ms ticks, excluding solver children.
Neither includes daemon startup, shutdown or extra inventory calls.
The journals time the independent checker itself after certificate
decoding. BASE predates that instrumentation, so its checker costs
are unavailable. The JSON aligns each arm's requests by index with
the shared calls list. Recheck counts cover the outer report.
Checker calls include nested replay. Import has no outer report.

| Store | Server CPU s BASE → NEW | Wall s BASE → NEW | Slower requests CPU / wall | NEW checker time |
| --- | ---: | ---: | ---: | ---: |
| File | 388.45 → 320.52 | 555.01 → 339.36 | 48 / 43 | 133.13 ms |
| SQLite | 382.61 → 357.04 | 542.22 → 410.07 | 55 / 53 | 173.37 ms |

There were 254 checker invocations per store including framing.
The stdlib requests themselves account for 28 invocations taking
9.25 ms on File and 28.28 ms on SQLite. Most elapsed time was outside
the checker. The four CPU cores were shared with builds, tests and
other arms, with different workloads overlapping each phase.
For instance, stdlib import wall time increased from 3.97 to 5.37 s
on File and from 3.34 to 25.87 s on SQLite. These runs establish
solver counts and proof coverage. They cannot establish a speedup.

A separate sequential check used eight empty stores, reversing the
reader order for the second pair on each store. Each daemon imported
builtin and syscalls, timed only stdlib import, then checked the
135-row inventory. Every BASE import started ten direct checks.
Every NEW import started eight and replayed four certificates.
Two-run means follow. Raw order and per-check times are in
`sequential_imports`. The JSON uses `cuts` for BASE and `scoped` for NEW.

| Store | Server CPU s BASE → NEW | Wall s BASE → NEW | NEW checker time per import |
| --- | ---: | ---: | ---: |
| File | 2.655 → 2.625 | 3.588 → 3.477 | 1.760 ms |
| SQLite | 2.885 → 3.060 | 3.754 → 3.959 | 1.410 ms |

The File mean improved slightly, while SQLite regressed. Two samples
per arm are insufficient to infer a latency trend.

## Coverage limits

The remaining stdlib import wires match the prior
[exact wire inventory](implementation-073-075-fragment-replay.json).

| Query key prefix | Predicate | Remaining requirement |
| --- | --- | --- |
| 9fe78684 | clones_sequence | Abstract element model |
| 19b0cbe7 | append_initialized_byte | Array write and conditional result |
| feee615c | owns_c_string | Sequence search and capacity with separate provider discharge |
| 44581003 | appends_clones_in_order | Abstract element model |
| 0564c2d5 | appends_bytes_within_capacity | Parameterized append function, also seen in framing and compiler |
| 13051dc7 | writes_trimmed_record_suffix | 23,835-byte array model |
| b096200c | moves_to_vector_tail | Abstract element model |
| abad8e8a | first_byte | Array search with eleven quantifiers |

Framing still needs six direct checks for the
[previously identified](implementation-073-075-fragment-replay.md)
bit vectors, parameterized definitions and bounded branch expansion.
Libc's errno message rule has no supported witness. The five direct
record-result checks in linux_net and stdlib and the scalar Boogie
batches follow separate paths. Builtin, syscalls, the syscall greeting,
scalar stdio and hosted hello retain their existing assumption and
process checks. No historical libm verification, final matrix, or
CI-wide extrapolation is included.

## Validation

NEW is `e1934d854bee269136f50618dae53d86541ca464`. The 41 focused
Rust tests passed, including selected history refusal on an incomplete
provider projection, changed query, rule, contract and implementation.
The public record, Alethe, package certificate, reuse and generation
targets passed. They include corrupt or missing private receipts, wrong
checker and changed toolchain and premise tests. The platform repin
control rejected three stale paths per store. Unified coverage passed.

Two initial candidate runs completed 52 operations each before an older
driver assertion equated nested lookup hits with outer report hits at
framing. Both had 48 history hits, 46 outer rechecks and six starts.
The driver now checks both counts. A fresh File run under concurrent
load completed 35 operations before the sixth direct stdlib import
check ran for 5.054 seconds and hit the existing deadline. The original
UNKNOWN and dependent provider refusal are recorded in the JSON.
The replacement arm used an empty store after both baseline jobs
finished. The timeout was unchanged. These partial attempts are
excluded from paired totals.

## Reproduction

Use the [Wave 6 release flags and archive recovery](implementation-073-075-wave6-reuse.md)
with the paired conformance binaries in distinct absolute paths BASE
and NEW. Run from the NEW repository root with the pinned tool paths
and bootstrap imports. Set `archives` to the recovered archives with the
two Wave 6 refreshed consumers and `work` to a fresh absolute directory.
Use the checked-in publication for comparisons. Re-issuing creates new
run timestamps. To separately reproduce publication, use the previous
tree's Linux stdlib as input to `publish` and inspect the returned
`source` file. The publisher checks every old history row and every
non-history binary file.

```bash
set -eu
tests=draft/build/server/tests
export PYTHONPATH="$PWD/$tests:$PWD/tools/bootstrap:$PWD/tools"
t="$tests/stdlib_certificates_target.py"
src=draft/packages/profiles/linux-framing/stdlib
mkdir -p "$work/prior"
git archive cce10ff2e8e987ec57d727ec6f5b93f5c2818dcc "$src" |
    tar -xf - -C "$work/prior"
python3 -B "$t" publish "$work/publish" --binary "$NEW" --source "$work/prior/$src"
deps=draft/build/server/target/release/deps
rustc --edition=2021 "$tests/fixtures/damage_sequence_certificates.rs" -L dependency="$deps" \
    --extern llmlang_spg="$(ls -t "$deps"/libllmlang_spg-*.rlib | head -1)" -o "$work/damage"
"$work/damage" "$src" "$work/bad"
roots=(balance_ops calculator_ops linux_net builtin syscalls libc
    0009-syscall-hello-world stdlib bootstrap_scalar_stdio
    0001-hello-world bootstrap_spg_framing bootstrap_rust_compiller)
for store in file sqlite; do
    for mode in baseline consume; do
        bin="$NEW"
        if [ "$mode" = baseline ]; then bin="$BASE"; fi
        python3 -B "$t" "$mode" "$work/traced/$store-$mode" --store "$store" --binary "$bin"
        arm="$work/paired/$store-$mode"
        LLMLANG_CI_CACHE_JOURNAL="$arm.ci" python3 -B "$tests/verification_maintained_cache.py" \
            "$bin" "$archives" "$arm" --wave6 --store "$store" "${roots[@]}"
    done
    python3 -B "$t" damaged "$work/traced/$store-damaged" --store "$store" \
        --binary "$NEW" --source "$work/bad"
done
python3 -B "$t" compare "$work/traced"
python3 -B "$t" catalog "$work/paired"
```
