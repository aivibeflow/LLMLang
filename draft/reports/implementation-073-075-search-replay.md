# U135 · Replaying the first-byte scan

The [previous reader](implementation-073-075-word-replay.md) left four
sequence jobs in the two selected packages. The [paired observations](implementation-073-075-search-replay.json)
use that reader at `72fb5efd57a851d5d536c1fc45c43c1a698ee8a8` and the
new reader on identical refreshed histories. The old reader declines
selector 6. Both continue to report PARTIALLY_VERIFIED.

## Query classification

These keys bind the current language, registry and actual solver wire.
Sizes exclude the solver wrapper.

| Key prefix and bytes | Original check | Coverage |
| --- | --- | --- |
| abad8e8a · 3,223 | stdlib first_byte | Nine failure branches, eleven universals, 29 selects and three stores. Selector 6 checks all nine branches. |
| feee615c · 1,175 | stdlib owns_c_string | Unbounded Seq Int input with two indexof expressions, length, capacity, copy and terminator concatenation. The selected copy and search providers must discharge separately. The job carries c_string_providers and is excluded from the portable history route even if its local equalities simplify. |
| 13051dc7 · 23,835 | stdlib writes_trimmed_record_suffix | Quantifier-free. Two arrays built by 40 stores, 42 selects, 187 definitions, conditional trim and right-aligned copy of 20 fields and an arbitrary destination probe. The 16,384-byte ground budget and its array rules do not cover the unrolled frame. This needs checked symbolic read-over-write and branch coverage for that grammar. |
| a948853c · 6,567 | framing sha256_bytes | Mixed Int, 32-bit words, indexed function applications and arithmetic, including modular addition, XOR, complement, masking and logical right shifts. These operations exceed the existing unsigned lane rules. This remains an ordinary solver check. |

The separate 29,058-byte record query ac60a171 is outside this sequence
inventory. It contributes three direct checks of one exact script on cold
stdlib workspace verification. No libm run or catalog-wide timing claim
is included.

## Checked implication

The [checker](../src/server/sequence_certificates/ground/search.rs)
parses the [original wire](../build/server/tests/fixtures/first_byte.smt2)
under the fixed declaration block and length premise. No bound on the
number of array elements is introduced. The only binder is a fresh Int
j and cannot nest. For each disjunct, the grammar allows at most one
negative occurrence of a universal. The path to a binder consists only
of conjunction, disjunction and negation. Each negation flips polarity.

Consider any satisfying assignment and a true disjunct. If its negative
universal is false, choose a counterexample as j. If the universal is
true or absent, use any integer. Instantiating it at that j preserves
its truth value. Every positive universal implies its instance.
Consequently the chosen disjunct remains true after all substitutions.
The witness is local to that disjunct. Sharing it across two independent
negative universals could suppress a model, so such a clause is refused.

At j equal to cursor the byte comparison has to be the cursor comparison.
Otherwise its truth value is free. Indexed observations of the original
Int array use free Boolean atoms keyed by the observed index and expected
value. Identical terms share an atom. A read after one store compares
the stored value on equality of indices and uses the original observation
otherwise. Every concrete array model induces these atom values. Dropping
additional congruences only enlarges the model set.

Each projected arm must contradict the actual length premise. Selector 6
contains a length-prefixed [integer cut trace](../src/server/sequence_certificates/cuts.rs)
per arm, in source order. Replay reconstructs the terms and Boolean
branches and verifies every submitted pivot, derived bound and final
contradiction. The 1,162-byte payload includes its 64-byte key and
selector. Truncation, omitted arms and trailing data fail. Script size
is capped at 8,192 bytes, with at most 16 arms and existing parser,
DAG, work and cut budgets. Independent checking does not require Z3.
Issuance still follows successful ordinary verification, with the existing
obligation, premise, provider and toolchain gates intact.

## Measurements and controls

A SQLite MCP commit added 38 rows to 178, preserving every existing row
and all tables except the verification_runs dump and index. There are
eleven certificates for eight distinct wires. One new row repeats an
existing 169-byte append proof. The other binds the search witness to
obligation `92ac08302341f6ad8320a2ede6856887810a77e1d626cf627d0da011974e8495`.
The selected stdlib VersionHash remains
`8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918`.

| Per store | Old reader | Current reader | Damaged proof |
| --- | ---: | ---: | ---: |
| Direct stdlib import checks | 3 | 2 | 3 |
| Direct cold workspace checks | 3 | 3 | 3 |
| Distinct Z3 inputs across those requests | 4 | 3 | 4 |
| Cold portable replays | 7 | 8 | 7 |
| Warm, commit and restart starts each | 0 | 0 | 0 |

The altered copy keeps the exact query prefix and run ID but damages the
first trace length. The fallback happens on import. The cold workspace
uses that local solver receipt and generates a checked local witness.
Warm, commit and restart reuse seven package rows plus one local row
in this arm. Local creation IDs are excluded from the cross-store
comparison only after checking the new source and exact obligation.
The intact arm rechecks all eight package certificates each time.

The downstream effect is a shift in work. Both stores imported the
unchanged framing version f405fb93 after stdlib with five direct starts
instead of four. File solver capture showed 0564c2d5, 44581003, 9fe78684,
b096200c and **abad8e8a** at this later boundary. Combined imports
therefore still use seven starts. The selected dependency check runs
without the owner's portable replay result there. The separate SQLite
cold framing workspace still started one solver check, replayed 51
package keys and counted eight additional nested lookup hits. No new
cross-package reuse permission was introduced.

All 21 focused Rust tests passed. Z3 separately confirmed the original
UNSAT and eight SAT neighbors covering store location, stored value,
empty and inductive ranges, first hit, counts, progress and exhaustion.
An additional rejected overflow variant increments by two in the bound
test. A counterexample has len equal to the maximum, calls and cursor
one below it, identity indices and all bytes unequal to the needle.
The exploratory Z3 check timed out on that variant. It is excluded
from the eight solver-confirmed cases.

## Reproduction

Use the two debug conformance binaries built as in the previous report.
Run the [ordinary HTTP test](../build/server/tests/search_certificates_target.py)
with absolute paths in an empty work directory. New publications have
fresh creation IDs. Keep the same publication across both reader arms.

```bash
set -eu
tests=draft/build/server/tests
export PYTHONPATH="$PWD/$tests:$PWD/tools/bootstrap:$PWD/tools"
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- sequence_certificates:: --include-ignored
t="$tests/search_certificates_target.py"
mkdir -p "$work/prior"
git archive 72fb5efd57a851d5d536c1fc45c43c1a698ee8a8 draft/packages/profiles/linux-framing/stdlib | tar -xf - -C "$work/prior"
python3 -B "$t" publish "$NEW" "$work/publish" --source "$work/prior/draft/packages/profiles/linux-framing/stdlib"
src=$(cat "$work/publish/source")
deps=draft/build/server/target/debug/deps
rustc --edition=2021 "$tests/fixtures/damage_sequence_certificates.rs" -L dependency="$deps" \
  --extern llmlang_spg="$(ls -t "$deps"/libllmlang_spg-*.rlib | head -1)" -o "$work/damage"
"$work/damage" "$src" "$work/bad" --search >"$work/changed"
for s in file sqlite; do
    python3 -B "$t" previous "$BASE" "$work/previous-$s" --store "$s" --source "$src"
    python3 -B "$t" consume "$NEW" "$work/consume-$s" --store "$s" --source "$src"
    python3 -B "$t" damaged "$NEW" "$work/damaged-$s" --store "$s" --source "$work/bad"
done
python3 -B "$t" compare "$work"
```
