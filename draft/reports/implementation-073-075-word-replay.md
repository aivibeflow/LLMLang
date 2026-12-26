# U135 · Checked unsigned packing and comparison

The [header query](../build/server/tests/fixtures/frame_header_le.smt2)
is the 2,351-byte script captured at the solver input on the
[previous reader](implementation-073-075-ground-replay.md).
Its exact key is
`640ab87e027b939bcfaae39514e6bd82ca6eb96d5b16154aa2a9e02cd19cfc87`.
The [new fragment](../src/server/sequence_certificates/ground/words.rs)
checks a family of typed word operations, including the little-endian
assembly, length test, refusal condition and packed return value.
It has no special case for the query hash or either size threshold.

## Why the witness suffices

Each expression carries a sort and, for a word, a width in 1 through 64.
A declaration creates distinct Boolean lanes in least significant first
order. The canonical unsigned value omits only high constant zero lanes.
A later lane operation restores those lanes to the recorded width. Thus
zero extension preserves the unsigned value, without equating two SMT
sorts. Concatenation visits the operands in reverse order. Left shift
by a constant inserts zeros below and discards high lanes, including
the all-zero result for a count at least the width. OR operates at
matching positions. Width mismatches are refused before value comparison.

All models of the generated script interpret each normalized unsigned
value as a nonnegative integer. For matching widths, equality with zero
is the complement of strict unsigned comparison above zero. Unsigned
less-or-equal is the complement of unsigned greater-than. Boolean
connectives and choice splits preserve meaning. Other comparisons may
vary independently, including the integer length predicates. This can
leave a valid goal unproved. It cannot eliminate an actual satisfying
assignment. In particular no assumption about the payload bytes or
the truth of an input guard is needed.

Selector 5 uses the existing sequence fragment format. The reader
reconstructs the DAG and the full conjunction of assertions from the
current wire. The [valuation checker](../src/server/sequence_certificates.rs)
requires a false conjunct for every residual Boolean assignment, in mask
order. It verifies both membership and falsity. For this wire the 64-byte
key, selector, claim index and 128 little-endian two-byte witnesses total
322 bytes. No DAG, width, bound, premise or interpretation comes from
the submitted history. Existing obligation, selected dependency,
manifest, toolchain and local receipt checks are unchanged. A local
writer still requires solver success and independent certificate replay.
A stale or unrecognized witness cannot supply a portable verdict.

Inputs are limited to 8,192 ASCII bytes, 40 indexed word inputs and
the generated integer length role. Syntax depth, list length, expanded
DAG depth, node count, work fuel and the eight-atom ceiling are bounded.
Variable shifts, unsupported word operators, untyped bindings,
unrepresentable widths, quantifiers and excessive expansions fail
closed. The separate sequence search, quantified array, oversized
array and remaining bit-vector wire stay on the ordinary verification
path. No counts here cover libm, the whole catalog or the final matrix.

## Publication

An isolated SQLite daemon imported builtin, syscalls and stdlib from
profiles/linux-framing, then the framing root from
`2ec84f30b8a57ec269f9b56575a91cd162c9b428`. A normal workspace commit
extended verification_runs from 1,648 to 1,894 rows. All old rows were
preserved. Only its dump and Protobuf index changed among package tables.
There are two new certificate rows, one for the header and one additional
copy of a previously shared 67-byte proof. The [producer data](implementation-073-075-word-producer.json)
records both payload digests and the exact obligations. The other generated
proof counted by the request is outside the owner's published rows.
The package version remains
`f405fb9312b8637d040472a7d3029a339282185fac11d32959e3cc652bca1f0a`.

## Matched checks

The base reader and the checker from
`0f571245a76a87154b26d829bb93af083ed2e347` used identical refreshed
package inputs in clean File and SQLite stores. A third arm altered
only the submitted header witness while retaining its query key and
the original run ID. Each store gave the following results. The
[paired observations](implementation-073-075-word-replay.json)
record each digest and distinguish starts from cache lookups.

| Per store | Previous reader | Current reader | Damaged header |
| --- | ---: | ---: | ---: |
| Direct Z3 checks on provider imports | 3 | 3 | 3 |
| Direct Z3 checks on framing import | 4 | 4 | 4 |
| Cold framing checks with a distinct replayed package key | 50 | 51 | 50 |
| Cold framing checks sent to Z3 | 2 | 1 | 2 |
| Distinct exact queries sent across imports and verification | 9 | 8 | 9 |

The 52 keys are the disjoint union of portable hits and direct
checks at cold framing verification. The wrapper recorded the actual
SMT inputs independently of the server counters. Only the header
disappeared from the solver set. The other framing wire begins
`a948853c`. The damaged input fell back to the exact original solver
set. The matched checks preserved package identities and the verification
projection. Package status stayed PARTIALLY_VERIFIED. Warm, commit and
restart each used one local row plus 51 rechecked package rows in
the current reader and two local rows plus 50 package rows in the
previous reader. Neither started any additional solver checks.
The damaged comparison ended after cold verification.

All 17 focused Rust tests passed including the independent Z3 oracle.
The captured header was UNSAT and all eight changed scripts were SAT.
Changes covered byte order, shifts, length, limit and comparison direction.
Tests also rejected substitutions at every proof byte, truncation,
trailing data, a stale registry digest and the wrong fragment route.
Packing controls span output widths 2 through 64 and include
overshifts, reversed concatenation, malformed sorts and resource limits.

## Reproduction

Build BASE from the commit above and NEW from this checkpoint with
`cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server`.
Use absolute paths and an empty work directory. Both consumers use the
same committed input. To reproduce publication separately, use
`framing_certificates_target.py publish` with NEW, another empty directory
and the prior framing root. Fresh runs have different timestamps and IDs.

```bash
set -eu
tests=draft/build/server/tests
export PYTHONPATH="$PWD/$tests:$PWD/tools/bootstrap:$PWD/tools"
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- sequence_certificates:: --include-ignored
deps=draft/build/server/target/debug/deps
rustc --edition=2021 "$tests/fixtures/damage_sequence_certificates.rs" -L dependency="$deps" \
    --extern llmlang_spg="$(ls -t "$deps"/libllmlang_spg-*.rlib | head -1)" -o "$work/damage"
"$work/damage" draft/packages/bootstrap_spg_framing "$work/bad" --words >"$work/changed"
t="$tests/word_certificates_target.py"
for store in file sqlite; do
    python3 -B "$t" previous "$work" --store "$store" --server "$BASE"
    python3 -B "$t" consume "$work" --store "$store" --server "$NEW"
    python3 -B "$t" word-damaged "$work" --store "$store" --server "$NEW" --source "$work/bad"
done
python3 -B "$t" compare "$work"
```
