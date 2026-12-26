# U135 · Framing word and index equality replay

The [previous reader](implementation-073-075-trim-replay.md) sent one
query on cold framing verification. Selector 8 of
`llmlang-sequence-fragments/v1` checks the existing
[`sha256_bytes()` implementation conformance obligation](../src/library/canonical_ast/byte_program/refusal/transition/digest.rs).
It changes no source lowering, specification, primitive or package contract.

## Exact scope

The [6,567-byte wire](../build/server/tests/fixtures/framing_lane.smt2)
declares mathematical integers, uninterpreted reads and 32-bit words.
The [checker](../src/server/sequence_certificates/ground/lane.rs)
requires the whole declaration prefix, including both length ranges
and every function signature. It checks the final assertion as a
disjunction of 50 possible failures, literal false and a guarded
return failure. One failure negates three conjoined equations.
The resulting 52 elementary claims and final guard account for all
53 trace bytes. The other 65 bytes are the current query key and
selector. No step reads a solver verdict.

| Trace tag | Count | Reason each failure is impossible |
| --- | ---: | --- |
| 1 | 40 | Typed integer and Boolean terms agree after moving factor eight and expanding left-associated subtraction. Integer reads preserve their function name and complete normalized argument. No bound on a read value is assumed. |
| 2 | 1 | For any mathematical integer s, Euclidean division gives s + 72 = 64q + r with 0 ≤ r ≤ 63. Thus 64q is divisible by 64 and lies between s + 9 and s + 72 inclusive. Only the exact typed padding implication matches this rule. |
| 3 | 5 | Addition modulo 2³² is associative. Flatten both sides and compare every ordered summand, including each complete indexed read. |
| 4 | 6 | At each of 32 output positions, evaluate both word expressions on the same truth table over at most three distinct input bits. |
| 5 | 1 | Evaluate the entire guarded failure for all 16 assignments of four Boolean observations. |

For tag 4 a bit is identified by both its declared word and its
position. The three table columns enumerate all eight assignments.
Index zero denotes the least significant bit. Shifts drop out-of-range
bits and insert zeros. Right rotation reads position (i + d) modulo
32. Pointwise Boolean operations preserve the truth table by induction
on the expression. Equality of each output column therefore implies
word equality even when other columns share inputs. The checker keeps
carry-producing sums out of these tables.

For tag 5, `>` complements `<=` on the same integer pair and
`distinct` complements equality. The only integer conditional in
the guard chooses one or zero. Both remaining comparisons are
overapproximated independently, including the constant comparison.
Every actual assignment occurs in this table. None makes the
guarded failure true. The argument does not rely on additional
relationships among lengths, integer indices, byte observations
or word variables.

The restricted parser consumes one complete assertion after the
fixed prefix. It accepts at most 8,192 input bytes, depth 48 and 256
items per list. Each column visits the expression tree once, without
substitution or recursive definitions. Scalar normalization makes
at most one copy of each child's text per ancestor. Replay recomputes
the entire trace and requires byte equality. Existing outer query,
obligation, selected evidence and history checks still apply. These
local bounds do not change admission for other certificate formats.

## Evidence

The 33 focused certificate and history tests passed, including the
ignored independent solver controls. Z3 separately reported UNSAT
for the original wire and SAT for ten changed queries covering the
integer factor, padding lower bound, integer and word read indices,
subtraction, a modular summand, a final scalar identity and two
return paths. Every changed query failed independent replay. Other
controls cover bad declarations, sorts, widths, unknown operations,
more than three live bit inputs, depth, size, omitted arms, trailing
input, damaged or truncated traces at every position, the wrong
format and a changed language registry digest.

Ordinary HTTP MCP imported builtin, syscalls, stdlib and framing.
The first SQLite commit on the previous publication sent the framing
wire once. It preserved all 1,894 archived runs and yielded 2,139
rows, including two new certificates. One is the new 118-byte proof.
The other is a new observation of a shared valuation wire. Only the
verification runs dump and its index changed among the package tables.
Framing retains VersionHash
`f405fb9312b8637d040472a7d3029a339282185fac11d32959e3cc652bca1f0a`.
The [measurement](implementation-073-075-lane-replay.json) records
the selected run, obligation, implementation, contract, rule, checker,
issuer and all four package versions. The following counts are
direct checks per store, with no Boogie batches.

| Reader and archive | stdlib import | framing import | cold framing | warm | commit | restart |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Previous, refreshed archive | 1 | 0 | 1 | 0 | 0 | 0 |
| Current, same archive | 1 | 0 | 0 | 0 | 0 | 0 |
| Current, damaged trace | 1 | 0 | 1 | — | — | — |

Both stores used the same archive. The current reader rechecked
52 distinct framing proofs and two selected stdlib proofs on the
cold request, with zero local rows. Seventeen nested hits bring
the lookup count to 71. The two damaged copies retained the run ID,
selector, query prefix and obligation. Each lost exactly the new
replay, rejected the damaged proof and sent the original wire to Z3.

On warm verification, commit and restart the old reader used one
local row on both stores. It also logged a rejected candidate in
each of those phases on SQLite and none on File. The measurement
retains both counts. The new reader recorded zero refusals on both
intact stores.

The combined import cost is unchanged at one direct check. Across
imports and the framing workspace, the solver capture falls from
two distinct wires to one. The remaining `feee615c` check uses
unbounded sequence search in a CString provider. It has no finite
bit-column or ground-index justification here. This change grants
no foreign-memory authority. Framing remains PARTIALLY_VERIFIED.
These are focused reader measurements, outside the final matrix.

## Reproduction

Build the base from `818a0cef9f15194d0844f023edfead9061a893a6`
and the reader from this checkpoint. Use absolute binary paths BASE
and NEW. Both builds use the locked server manifest, feature
`unified-conformance` and binary `llmlang-server`. Set work to a
fresh absolute directory. Issued run IDs include creation time, so
compare the readers on the same newly produced archive.

```bash
set -eu
tests=draft/build/server/tests
export PYTHONPATH="$PWD/$tests:$PWD/tools/bootstrap:$PWD/tools"
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- sequence_certificates:: verification_runs::tests:: --include-ignored
t="$tests/lane_certificates_target.py"
mkdir -p "$work/prior"
git archive 818a0cef9f15194d0844f023edfead9061a893a6 draft/packages/bootstrap_spg_framing | tar -xf - -C "$work/prior"
python3 -B "$t" publish "$work" --server "$NEW" --source "$work/prior/draft/packages/bootstrap_spg_framing"
src=$(cat "$work/publish/workspace/source")
deps=draft/build/server/target/debug/deps
rustc --edition=2021 "$tests/fixtures/damage_sequence_certificates.rs" -L dependency="$deps" \
  --extern llmlang_spg="$(ls -t "$deps"/libllmlang_spg-*.rlib | head -1)" -o "$work/damage"
"$work/damage" "$src" "$work/bad" --lane >"$work/changed"
for s in file sqlite; do
    python3 -B "$t" previous "$work" --server "$BASE" --store "$s" --source "$src"
    python3 -B "$t" consume "$work" --server "$NEW" --store "$s" --source "$src"
    python3 -B "$t" damaged "$work" --server "$NEW" --store "$s" --source "$work/bad"
done
python3 -B "$t" compare "$work"
```
