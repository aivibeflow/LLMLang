# U135 · Bounded trim and copy frame replay

The [linked reader](implementation-073-075-downstream-replay.md) left two
direct checks on import and one on cold framing verification. This
checkpoint adds a checked proof for the 20-field
`writes_trimmed_record_suffix(dst, digits, 48)` query. Both selected
packages still report PARTIALLY_VERIFIED.

## What is checked

The [source lowering](../src/server/suffix_proof.rs) introduces a
fresh integer `trimmed` after checking the first loop. It constrains
this copy input only to 0 through 19. Equating it to the actual trim
result would strengthen the query and could hide a failure. The
[checker](../src/server/sequence_certificates/ground/trim.rs) preserves
that independence.

The [original query](../build/server/tests/fixtures/trim_copy.smt2)
is 23,835 bytes. Selector 7 of the existing sequence fragment format
checks the fixed declaration and range premises, both sequences of
20 array stores, every typed definition in order and the entire
disjunction of 130 failures. There are 183 numbered definitions and
a separate expected start, as well as the fixed maximum and the two
arrays. Each array starts at constant zero. An in-range read follows
the stored field at that index. Equal indices in the two arrays need
not hold equal values. A known out-of-range read yields zero and an
unknown index yields no fact.

The 195-byte witness contains the 64-byte current query key, selector
and one partition choice per failure. The issuer tries the scan
partition and proposes the copy partition for arms it cannot discharge.
Replay rebuilds the typed operations from the original input and
checks all choices independently. The trace contains no computed
values or solver verdicts.

## Soundness argument

For each cell, evaluation of the instruction sequence either supplies
an exact value, a range fact valid throughout that cell or no fact.
Induction is in definition order. Integer constants, field identities,
the arbitrary old byte and capacity plus a signed offset keep their
meaning across references. Equal field identities imply equality.
Different fields may have the same byte. Two capacity offsets compare
by displacement, and unrelated intervals decide order only if the
whole ranges establish it. Machine arithmetic uses checked i128 and
refuses overflow. The represented expressions are mathematical
integers. The unselected arm of an uncertain conditional cannot
supply an exact value. A false conjunct refutes its conjunction even
when other terms are unknown.

The capacity premise is 0 through 2⁶⁴ − 1. Every arm must evaluate
to false on the short interval 0 through 19, with all fields, the
trim input and probe unrestricted. On the complementary interval,
each arm must be false on all cells of its chosen partition.

* **Scan** partitions by the first field different from 48 among
  positions 0 through 18. In case i below 19 all earlier fields equal
  48 and field i differs. The last case fixes only the first 19 fields
  to 48. It leaves the last digit arbitrary, including the all-pad case.
  There are 20 cells. The checker uses no relationship to the copy input.
* **Copy** takes all 20 independent trim inputs. For each, the arbitrary
  integer probe is either below capacity − 20, equal to capacity plus
  one of −20 through −1, or at least capacity. These 22 classes cover
  even negative probes. The prefix cannot equal a destination at or
  above capacity − 20. The outside class fails the upper frame guard.
  The other probes preserve the exact offset, so the checker can
  compare stored bytes and the expected field, including the untouched
  part before the selected suffix. No field-to-pad facts are assumed.
  There are 440 cells.

Both partitions independently cover every sufficient-capacity model.
Thus different disjuncts can use different partitions without assuming
that the other variables have particular values. This witness uses
45 scan choices and 85 copy choices. There are 38,430 required
arm checks including the short case. No true disjunct can remain.

The dedicated parser accepts at most 24,576 original bytes, 2,048
operations, expression depth 48 and list length 256. It checks symbol
order, sorts, array indices, arm count, the full trace and end of input.
It shares the S-expression reader but does not enlarge the general
ground grammar. This selector has a fixed trace length. The local
10,000-byte publication preference does not limit other valid external
certificates.

## Publication and controls

The [paired records](implementation-073-075-trim-replay.json) use
the previous reader at `b3f9d076bdec4cdcfc12d145d3e825fd52bab431`
and the current reader with identical refreshed inputs. A normal
SQLite MCP commit preserved all 216 earlier stdlib runs, yielding
253 rows with 13 witnesses on nine distinct wires. It also issued
one additional copy of the existing UTF-8 append witness. Only
verification_runs.dump and its index changed. VersionHash remains
`8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918`.

| Identity | Digest |
| --- | --- |
| Query | `13051dc7861f3479c10c875ddf7a0255326e43962e32c086340d4bc33ec026eb` |
| Obligation | `342ea7228d3a514c69b2208f60fabf5bc0adbbc1380eeb84cd5a5a8577f3098a` |
| Run | `4889cd15d5a78962d9db254ac549ad160252ac636e73a7e204e04027492a24e5` |

The body projection binds the selected owner, provider inputs,
implementation, contract, rule and language/registry-dependent query.
The published issuer toolchain digest remains on the row. The current
checker validates the witness against its fresh wire at each use.
No raw historical status is authoritative.

All 30 focused Rust tests passed, including independent Z3 checks on the original query and 14
satisfiable mutations of guards, field selection, scan progress,
pad comparison, width, cursor, iteration count, old-byte preservation,
destination, expected start, expected index and numeric range. Further
controls cover malformed declarations, malformed arrays, unsupported
operations, depth and instruction budgets, arithmetic overflow, missing
arms, every truncated trace and invalid tag position, wrong partition,
rule, digest and selected premises.

## Results per store

| Operation | Previous reader | Trim reader |
| --- | ---: | ---: |
| Direct starts importing builtin, syscalls and stdlib | 2 | 1 |
| Additional direct starts importing framing | 0 | 0 |
| Direct cold framing workspace starts | 1 | 1 |
| Warm, commit and restart starts each | 0 | 0 |
| Unique Z3 inputs across all linked requests | 3 | 2 |
| Successful certificate checks on stdlib import | 16 | 18 |
| Successful certificate checks on framing import | 16 | 17 |

File and SQLite both remove exactly `13051dc7` across the linked
requests. One query remains at stdlib import, the provider-bound
unbounded C-string sequence `feee615c`. Cold framing still sends
`a948853c`, which uses mixed arithmetic beyond the supported lane
grammar. Neither matches the bounded array and suffix definition
grammar. There is no reduction claimed on either of those inputs.

The independent stdlib-only arms also compare against a disposable
copy with the same run ID, obligation, selector and query key but
damaged case choices. The active reader starts one extra query on
import of that copy, exactly the suffix wire. On cold verification
it uses the exact local solver receipt and generates a checked
witness. Subsequent requests recheck a different local run under
the original obligation. The intact store instead rechecks the
published run at each phase. The owner-only workspace continues to
send three checks on one unrelated record query `ac60a171` when cold.
This is separate from the linked totals above. No whole-catalog
timing, libm, foreign-gate or final release run is implied.

## Reproduction

Use absolute BASE and NEW paths to debug llmlang-server binaries
built with unified-conformance. Start with an empty work directory.
Use the same publication on both arms. A fresh publication has new
run IDs, so regenerate the comparison JSON alongside it.

```bash
set -eu
tests=draft/build/server/tests
export PYTHONPATH="$PWD/$tests:$PWD/tools/bootstrap:$PWD/tools"
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- sequence_certificates:: verification_runs::tests:: --include-ignored
t="$tests/trim_certificates_target.py"
mkdir "$work/prior"
git archive b3f9d076bdec4cdcfc12d145d3e825fd52bab431 draft/packages/profiles/linux-framing/stdlib | tar -xf - -C "$work/prior"
python3 -B "$t" publish "$work" --server "$NEW" --source "$work/prior/draft/packages/profiles/linux-framing/stdlib"
src=$(cat "$work/publish/source")
deps=draft/build/server/target/debug/deps
rustc --edition=2021 "$tests/fixtures/damage_sequence_certificates.rs" -L dependency="$deps" \
  --extern llmlang_spg="$(ls -t "$deps"/libllmlang_spg-*.rlib | head -1)" -o "$work/damage"
"$work/damage" "$src" "$work/bad" --trim >"$work/changed"
for s in file sqlite; do
    python3 -B "$t" previous "$work" --server "$BASE" --store "$s" --source "$src"
    python3 -B "$t" consume "$work" --server "$NEW" --store "$s" --source "$src"
    python3 -B "$t" owner "$work" --server "$NEW" --store "$s" --source "$src"
    python3 -B "$t" damaged "$work" --server "$NEW" --store "$s" --source "$work/bad"
done
python3 -B "$t" compare "$work"
```
