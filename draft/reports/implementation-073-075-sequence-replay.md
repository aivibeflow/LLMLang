# U135 independent integer sequence proof replay

The active Linux framing publication carries **28 distinct replayable
queries**. The [previous package](implementation-073-075-package-replay.md)
carried two. The [observations](implementation-073-075-sequence-replay.json)
identify all 52 framing solver wires by digest and list the checked
proof sizes, run IDs, unchanged verification projections and counters.
This targeted experiment has no CI extrapolation or libm verification.

## Selection and proof route

The source inventory came from tracing the ordinary Z3 input on a fresh
builtin, syscalls, Linux stdlib and framing store. Before the two Boolean
certificates, this produced ten stdlib import wires, three further stdlib
workspace wires and 52 framing workspace wires. The first ten include
arrays, quantified functions and sequence operators. The next three use
integer division and absolute value in 29,058-byte formulas. The experiment
targets framing body checks. We reconstructed each exact sequence history
digest from the wire, language version and component registry, then checked
it against the MCP report. The inventory indices start at 13.

| Framing query group | Count | Old hits | Current hits |
| --- | ---: | ---: | ---: |
| Integer queries declaring uninterpreted functions | 37 | 0 | 24 |
| Other integer queries | 9 | 0 | 2 |
| Existing Boolean and literal checks | 2 | 2 | 2 |
| Bit vector | 2 | 0 | 0 |
| SMT sequence | 2 | 0 | 0 |

We tried cvc5 Alethe on the eleven wires without array, sequence,
bit-vector or uninterpreted function declarations, using the existing
producer flags and Carcara. Nine proofs failed with a parser diagnostic
on negative symbols, one with an unexpected step, and one was holey.
Eight exceeded 10,000 bytes. No proof from this probe was admitted.
The typed state-construction route is unchanged.

### Soundness and limits of llmlang-sequence-valuation/v1

* The checker parses only the **fresh verifier wire** with bounded size,
  depth, work, term count and arity. It recognizes Boolean and integer
  declarations and unary integer lookups. It never interprets a package
  expression as the current obligation. Unrecognized forms fail closed.
* Terms are interned by structural equality. The checker rewrites exact
  identities, including commutativity of integer addition and multiplication,
  integer successor comparisons, equality to zero by order, inclusive
  ranges of at most four values, positive literal modulo idempotence,
  conditional equality and Boolean laws. Constant folding uses checked
  i128 operations on signed i64 literals. Other supported applications
  are opaque terms used only by congruence. No arithmetic wraparound,
  lookup values, injectivity or range facts are assumed.
* The final assertion, its conjunction with the first assertion, and the
  conjunction of all assertions are each necessary conditions for a model.
  A proof selects one. Treating each distinct residual comparison and
  Boolean symbol as an independent bit includes every concrete model.
  A refutation checks all assignments to at most eight reachable atoms.
  Extra, inconsistent assignments can cause a miss. A missing case,
  invalid witness or satisfiable abstraction cannot yield a proof.
* The payload starts with the existing 64-byte sequence key, then a
  claim selector and one little-endian u16 false conjunct ID per assignment.
  The checker reconstructs the typed terms, assignment count, conjunct
  membership and truth values. It never trusts submitted terms. A reduced
  constant contradiction requires just one witness. Issuance follows
  ordinary successful verification and independently rechecks the result
  before applying the existing local publication preference. Replay checks
  the witnesses without invoking the producer, Z3 or proof search.
* The existing history projection, current obligation, consumed premises,
  provider exclusions, platform scope and solver-only toolchain matching
  remain in effect. A different solver image does not invalidate a portable
  proof that the current checker independently validates. There is no new
  authority for VERIFIED and no new disk proof store. Unsupported formats
  remain readable. The local writer preference for payloads below 10,000
  bytes is separate from external package validity.

## Publication

An ordinary SQLite workspace commit started 50 direct checks, rechecked
the two existing Boolean proofs and generated 27 sequence certificates.
The complete history dump and index replace the active package histories.
All 836 previous rows remain in the 1,130 rows. All other binary files
match byte for byte. Combined history growth was 94,489 bytes, including
the ordinary commit's other records. The new proof payloads total 2,611
bytes (20 × 67, one × 81, one × 97, four × 193 and one × 321).
Two predicates, `sourced_text_json()` and `trap_action_json()`, share a
wire. Both publish checked evidence. Only the first consumes a lookup
and avoids a solver start. The second regenerates a witness from the
shared query result. The first producer trial stopped at an assertion
that expected one row per wire. The corrected trial distinguishes 29
certificate rows from 28 distinct solver queries.

## Matched public MCP experiment

BASE is `c3bad4e522e3186c07529f992cf482d329e55b09`, using the
unchanged executable from its implementation parent 99a00e97. The two
servers read **the same new package bytes** in separate stores with no
producer cache. This tests both older-reader fallback and current
independent checking. Coverage is 93 functions and 93 bindings on the
four Linux packages. The table applies separately to File and SQLite.

| Phase | Direct Z3 starts | History hits / lookups | Package checks saved | Local saves | Certificate rechecks |
| --- | ---: | ---: | ---: | ---: | ---: |
| Imports, either server | 10 | — | — | — | — |
| BASE first verify | 50 | 2/54 | 2 | 0 | 2 |
| Current first verify | 24 | 28/54 | 28 | 0 | 28 |
| BASE warm, commit, restart each | 0 | 52/54 | 2 | 50 | 2 |
| Current warm, commit, restart each | 0 | 52/54 | 28 | 24 | 28 |
| Current with three invalid proofs, first verify | 27 | 25/54 | 25 | 0 | 25 |

The reduction is **26 of 50** starts on first framing verify and
**26 of 60** including imports. Rechecks and saves overlap. No raw
package verdict was accepted. All ten import starts were in stdlib.
The remaining 24 framing wires stayed on the ordinary solver path.
No extra starts were saved in repeated phases that already had zero.
The emitted cache counters agree with direct solver journal events.

The damaged arm used the public SPG writer to exchange two distinct
proofs and corrupt a third witness without changing its query prefix.
Only the run dump and matching index differed. Each consumer imported
the publication successfully. The three affected queries alone returned
to Z3, with fresh certificates generated after successful verification.
A preliminary control omitting the optional feature index also gave
27 starts. The observations use the repeat with that file present.

## Reproduce

Use the [same Linux release flags and tool environment](implementation-073-075-record-checks.md)
for BASE and NEW. Set both to absolute conformance server paths. The
Rust helper uses the corresponding release SPG library. Run with
assertions enabled. Regeneration can vary timestamps and run IDs, so
use one producer output for all readers. To read the exact published
bytes directly, set src to draft/packages/bootstrap_spg_framing instead.

```sh
set -eu
work=$(mktemp -d)
tests=draft/build/server/tests
t=$tests/framing_certificates_target.py
export PYTHONPATH="$PWD/$tests:$PWD/tools/bootstrap:$PWD/tools"
git archive c3bad4e522e3186c07529f992cf482d329e55b09 draft/packages/bootstrap_spg_framing |
    tar -x -C "$work"
python3 -B "$t" publish "$NEW" "$work/pub" "$work/draft/packages/bootstrap_spg_framing"
src=$(cat "$work/pub/source")
deps=draft/build/server/target/release/deps
rustc --edition=2021 "$tests/fixtures/damage_sequence_certificates.rs" -L dependency="$deps" \
    --extern llmlang_spg="$(ls -t "$deps"/libllmlang_spg-*.rlib | head -1)" -o "$work/damage"
mkdir "$work/bad"
bad="$work/bad/bootstrap_spg_framing"
"$work/damage" "$src" "$bad" > "$work/changed"
for store in file sqlite
do
    python3 -B "$t" baseline "$BASE" "$work/$store-baseline" "$src" --store "$store"
    python3 -B "$t" consume "$NEW" "$work/$store-consume" "$src" --store "$store"
    python3 -B "$t" damaged "$NEW" "$work/$store-damaged" "$bad" --store "$store"
done
python3 -B -c 'from framing_certificates_target import compare,Path; import sys; compare(Path(sys.argv[1]))' "$work"
```

## Checks and evidence

NEW is `2aac377ddb9c89b2e4f83247ac8e84a1b2acd55f`. The machine observations use the inventory
indices for solved and replayed queries and a digest of the full
ordered query list. All six fresh consumers agreed on sorted query
identities, per-check status digest, publication projection and
PARTIALLY_VERIFIED. Each restart had two disk generation hits.

The focused Rust suite passed 33 tests with zero failures or ignored
cases, including invalid witnesses, missing assignments, changed
premises, satisfiable neighbours, malformed sorts, unsupported forms,
transaction recovery and raw imported verdict refusal. Five public
drivers passed (verification_record_checks_target,
verification_certificate_target, package_certificates_target,
verification_reuse_target and verification_generation_target).
They cover missing and damaged local provenance, swapped Boolean
payloads, exact query changes, typed Alethe replay, changed range,
solver image and settings and generation invalidation. The selected
repin platform checks rejected three stale cases on each persistent
store. The unified coverage check passed. No full matrix was run.
