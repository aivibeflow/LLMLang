# U135 · Rechecking selected provider certificates in framing

The [first-byte publication](implementation-073-075-search-replay.md)
left five solver queries moving from the selected Linux stdlib import
to the next framing import. The [paired evidence](implementation-073-075-downstream-replay.json)
compares the reader at `d12885b39eace7ef76478cee31a29bf804b8319c`
with the linked reader. Both consume the same packages in clean File
and SQLite stores. Each row below is per store.

| Operation | Earlier reader | Linked reader |
| --- | ---: | ---: |
| Direct starts on stdlib import | 2 | 2 |
| Direct starts on framing import | 5 | 0 |
| Unique Z3 inputs across the imports | 7 | 2 |
| Passed certificate checks on framing import | 8 | 16 |
| Cold framing workspace starts | 1 | 1 |
| Cold framing workspace package proofs | 51 | 53 |
| Warm, commit and restart starts each | 0 | 0 |

Five starts disappear across the combined imports and stay absent at
workspace verification. The separate cold check remains the same wire.
The workspace still reports PARTIALLY_VERIFIED. No wall-time speedup
is inferred from the count of solver starts.

The first linked-output experiment rechecked five proofs but three
queries then moved into standalone provider admission. The final
reader replays those three there too. The 16 successful rechecks
during import comprise five linked body proofs, three independent
admission checks and eight existing stdlib output checks. They do
not represent 16 distinct queries. In cold verification, 51 framing
proofs and two provider proofs (bounded byte append and scan) are
reported directly. Another 16 nested hits account for 69 total hits.

The disposable corruption preserves the run ID, obligation, proof
key and selector but changes the first branch length. The scan proof
fails twice during stdlib import. Its exact wire is the only extra
Z3 input. That solver result has a toolchain-bound local receipt in
the disposable store. The two later attempts at replay during framing
import also reject the corrupted witness and use the exact local
receipt. The combined damaged arm has three starts.

## Exact correspondence

In the earlier reader the scoped Linux output plan for
`bootstrap_spg_framing` contained the stdlib body checks. Its only
history was the framing program. Looking up the stdlib scan there
recomputed a different owner projection and found no matching row.
The later File operation proof already used the correct stdlib owner.

The [linked test](../src/server/verification_runs.rs) independently
lowers the full stdlib plan and the selected implementation under framing.
It compares the entire scan job including conditions, assumptions and
rule, then computes the key again from the downstream manifest. The
[3,223-byte wire](../build/server/tests/fixtures/first_byte.smt2) bound
to edition 2.5.8.1.1 and registry
`455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6`
has key `abad8e8ae90819bf22af437d84d115cb6833c01f31a774b14b63079e84c0a48e`
in both. The selected stdlib projection consumes builtin and syscalls.
Its exact body obligation is
`92ac08302341f6ad8320a2ede6856887810a77e1d626cf627d0da011974e8495`.
The original 1,162-byte fragment witness with selector 6 remains in run
`ec5fb6cc5a37af424fd45862eff67e238728b31a2e7f7b494d9dad0140bb9ab4`.
The checker independently validates it against the current wire at use.

The reader binaries differ. The original issuer toolchain digest is
retained on its row. The current reader uses its own fragment checker,
not the historical solver decision. Ordinary local solver receipts
still require the server image, solver fingerprint, environment and
complete current job. The capture wrapper changes that environment,
so capture and workspace runs use separate clean stores.

## Check boundaries

* Restrict candidate lookup to a unique selected unified owner of the
  exact linked function row. Remove that owner from the selected map
  and retain every other input. A changed projection misses, even
  when a smaller subtree might have matched. No extra slots are opened.
* Recompute the body context with the current implementation, rule,
  contract and query. Require the stored obligation row to match.
  Only certificate-bearing provider rows are candidates. Check all
  proof bytes with the existing checker. Public and call refinements,
  selected call validation, provider-dependent jobs and native gates
  remain on their existing paths.
* The standalone dependency check independently replays candidates
  again. Its report is part of the dependency digest, so it retains
  its prior evidence shape without embedding a provider run ID.
  This replay is visible in the certificate journal and lookup counts.
  The workspace report identifies each linked proof by provider and
  run. Commit still records only owned sequence implementations.
* Tests reject an incomplete selection, ambiguous owner, missing
  function, changed query, stale context, rule, contract or implementation
  and a damaged scan proof preserving its key and run ID.

## Remaining queries

None of the other three current wires satisfies the scan grammar.
`feee615c` has an unbounded sequence, indexof and separate C-string
provider obligations. `13051dc7` has an unrolled 23,835-byte trim and
copy frame beyond the bounded ground grammar. The framing workspace
wire `a948853c` uses operations outside the supported lane rules.
The [classification](implementation-073-075-search-replay.md) still
applies. No proof rule, budget, package row, VersionHash or authority
changed. No libm attempt, full release run or whole-catalog timing
comparison is included.

## Reproduction

Use absolute BASE and NEW paths for the two debug server images built
with unified-conformance. Use an empty work directory and the selected
packages from this tree. The damage fixture only writes to a new copy.

```bash
set -eu
tests=draft/build/server/tests
export PYTHONPATH="$PWD/$tests:$PWD/tools/bootstrap:$PWD/tools"
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- sequence_certificates:: verification_runs::tests:: --include-ignored
deps=draft/build/server/target/debug/deps
rustc --edition=2021 "$tests/fixtures/damage_sequence_certificates.rs" -L dependency="$deps" \
  --extern llmlang_spg="$(ls -t "$deps"/libllmlang_spg-*.rlib | head -1)" -o "$work/damage"
"$work/damage" draft/packages/profiles/linux-framing/stdlib "$work/bad" --search
trace="$tests/downstream_certificates_target.py"
check="$tests/framing_certificates_target.py"
for s in file sqlite; do
    python3 -B "$trace" "$BASE" "$work/prior-$s" --store "$s"
    python3 -B "$trace" "$NEW" "$work/fresh-$s" --store "$s"
    python3 -B "$trace" "$NEW" "$work/damaged-$s" --store "$s" --source "$work/bad"
    python3 -B "$check" owner-only "$BASE" "$work/base-$s" --store "$s"
    python3 -B "$check" consume "$NEW" "$work/final-$s" --store "$s"
done
python3 -B "$trace" "$work"
```
