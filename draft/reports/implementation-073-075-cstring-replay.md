# U135 · First-zero and owned CString replay

The [previous checkpoint](implementation-073-075-lane-replay.md)
left the stdlib `owns_c_string(input)` proof as the only solver start
across the selected Linux imports. This change adds selector 9 to
the existing sequence fragment checker. It covers the [current
conversion equation](../build/server/tests/fixtures/cstring.smt2),
which is 1,175 bytes.

## The precise statement

The [source adapter](../src/server/c_string_proof.rs) accepts the
typed owned conversion and selects two exact body obligations, the
first-byte scan and append. The local equation concerns successful
allocation and the normal error and success returns. The existing
trap assumption remains. No proof of allocation success or foreign
pointer access follows.

Let x be any finite sequence of integers, n its length, and i the
index of the first singleton zero in x starting at offset zero.
The source premise is 0 ≤ n ≤ 9223372036854775807. Capacity n + 1 is a
mathematical integer in this wire. The proof does not narrow it to a
native signed size. There is no additional bound on n, no byte range
restriction on x and no pre-existing terminator premise.

For every x there are exactly two possibilities.

* No element equals zero. The search result is −1, including for an
  empty input. Copying x and appending a singleton zero produces
  exactly the specified sequence. Every index below n still holds
  its original nonzero value, and index n holds zero. The definition
  of terminated_index evaluates to n.
* At least one element equals zero. The set of such positions has a
  least element i with 0 ≤ i < n. Appending at n cannot change the
  prefix or that first position. Both searches use identical arguments
  and return i. The error index is i + 0, including when the first
  zero is at index zero, interior, last or followed by more zeros.

The formula explicitly defines terminated_index by a conditional.
There is no independent third index search to assume. The
[checker](../src/server/sequence_certificates/ground/cstring.rs)
evaluates that definition and all seven other typed definitions
in dependency order. In the present case a symbolic first position
retains only the stated order facts. Length plus a nonnegative
offset compares by offset. For equality, identical symbolic values
agree, and otherwise the checker needs a proved comparison.
Unknown relations cause refusal. Inputs, singleton zero and appended
sequences have separate representations. No symbolic name collision
can identify unequal sequence values.

The three unconditional failures evaluate to false in both cases.
Both conditional returns are evaluated even if the guard is false.
Each return mask uses the high bit for the guard and the low bits
for individual failure reasons in source order.

| Case | Error mask | Success mask |
| --- | ---: | ---: |
| Absent | 1 | 128 |
| Present | 128 | 9 |

A taken guard requires every failure bit to be clear. In the present
case the untaken success path would fail both the absence test and
the comparison of i with n. This explains mask 9. Replay checks
every byte of the regenerated case and return trace. The payload
is 77 bytes, comprising the current 64-byte query key, selector and
12 trace bytes. The restricted parser consumes all input, caps the
wire at 2,048 bytes, list width at 256 and depth at 48, and permits
no recursive definitions or input-dependent enumeration. These
limits concern proof syntax only.

## Evidence boundaries

The [history context](../src/server/verification_runs.rs) binds the
ordered scan and append implementation and rule hashes, primitive
assumptions, query digest, rule and contract under the existing
selected projection. The [solver path](../src/server/sequence_proof.rs)
does not accept an archived raw verdict for this composition. Even
after local equation replay, attachment requires both current exact
body proofs. A failed dependency removes the replay evidence and
makes the composition UNKNOWN. No failed composition can publish
a successful sequence run.

Both ordinary HTTP MCP producers started from 253 runs and 58
obligations. Both preserved every old row and issued 290 total runs
and 59 total obligations. Only the verification runs and obligations
tables and indexes changed. The extra obligation is
`2bb7afbaa41d165258ddcec41985b7aa72380b5a3d63340091fb6db450d5e5d2`.
The two new certificates cover this equation and an existing shared
valuation. The File and SQLite runs have distinct IDs and identical
CString certificate bytes. The repository carries the SQLite output.
Stdlib retains VersionHash
`8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918`.

## Measurements

The [paired evidence](implementation-073-075-cstring-replay.json)
uses journal counts and a capture of the exact scripts sent to Z3.
The two readers imported the same refreshed packages into fresh
File and SQLite stores. Each row below applies to either store.
The stdlib-only workspaces are separate runs.

| Reader and graph | stdlib import | framing import | cold verify | warm | commit | restart |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Previous, linked | 1 | 0 | 0 | 0 | 0 | 0 |
| Current, linked | 0 | 0 | 0 | 0 | 0 | 0 |
| Current, stdlib alone | 0 | — | 3 | 0 | 0 | 0 |
| Current, damaged trace, stdlib alone | 1 | — | 3 | 0 | 0 | 0 |

The issuing runs on the old stdlib each solved the CString equation
during import. The standalone stdlib commit used the local receipt
for that equation and made three checks on separate record wire
`ac60a171`. These same record checks occur on cold standalone
verification, outside the linked import measurement.

After refresh the File export imported into SQLite without a solver
start. Both stores consumed the SQLite export. The linked reader
rechecked 52 framing and three selected stdlib certificates. The
CString evidence is now visible as a provider row in addition to
nested checks. Its history key changes the digest of the reported
sequence checks. Both package versions, publication projection,
prior query keys and prior checked proofs remain fixed. Both
packages remain PARTIALLY_VERIFIED.

With the same run ID and obligation, altering the case mask or just
the first query-key digit caused exactly one start on each store.
The sole import wire was `feee615c`. For trace damage the owner
workspace then regenerated a checked proof and rechecked a distinct
local run on warm verification and restart. No authority was
transferred from the invalid witness.

The focused tests include eight independently checked SAT controls
with empty input, absent, last, interior and repeated zeros, incorrect
length, misplaced or missing terminator, wrong search needle, cut,
error index and return guard. Four existing source conversion
mutations also ran. Additional controls cover trace damage at every
position, wrong registry, unsupported operations, bad sort, depth,
truncation and altered scan, append and primitive premises. This
measurement does not cover a full release matrix.

The focused Rust run passed 37 of 38 tests during parallel MCP
measurement. The existing trim countermodel test failed its original
UNSAT assertion and passed in isolation with the same deadline.
The initial reader harness expected 72 lookups. The final comparison
revalidated the saved observations and solver captures, requiring
74 hits and no misses, including the linked row and both extra
nested lookups. It also requires zero rejected proofs on clean runs.

## Reproduction

Use the locked server manifest, `unified-conformance` and the debug
`llmlang-server` binary. BASE is the absolute path built from
`544919a613f7a72d3ed75d93c18261abcdb11275`. NEW is the absolute
path built from this revision. Use a fresh absolute work directory.
The runs have creation-specific IDs, so regenerate paired measurements
against one newly exported archive.

```bash
set -eu
tests=draft/build/server/tests
export PYTHONPATH="$PWD/$tests:$PWD/tools/bootstrap:$PWD/tools"
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- c_string_proof:: sequence_certificates:: verification_runs::tests:: --include-ignored --test-threads=1
t="$tests/cstring_certificates_target.py"
mkdir -p "$work/prior"
stdlib=draft/packages/profiles/linux-framing/stdlib
git archive 544919a613f7a72d3ed75d93c18261abcdb11275 "$stdlib" | tar -xf - -C "$work/prior"
for s in file sqlite; do
    python3 -B "$t" publish "$work" --store "$s" --server "$NEW" --source "$work/prior/$stdlib"
done
src=$(cat "$work/publish-sqlite/source")
deps=draft/build/server/target/debug/deps
rustc --edition=2021 "$tests/fixtures/damage_sequence_certificates.rs" -L dependency="$deps" \
  --extern llmlang_spg="$(ls -t "$deps"/libllmlang_spg-*.rlib | head -1)" -o "$work/damage"
"$work/damage" "$src" "$work/bad" --cstring >"$work/changed"
"$work/damage" "$src" "$work/wrong" --cstring-key >"$work/wrong-id"
python3 -B "$t" cross "$work" --server "$NEW" --source "$(cat "$work/publish-file/source")"
for s in file sqlite; do
    python3 -B "$t" owner "$work" --store "$s" --server "$NEW" --source "$src"
    python3 -B "$t" damaged "$work" --store "$s" --server "$NEW" --source "$work/bad"
    python3 -B "$t" wrong "$work" --store "$s" --server "$NEW" --source "$work/wrong"
    python3 -B "$t" previous "$work" --store "$s" --server "$BASE" --source "$src"
    python3 -B "$t" consume "$work" --store "$s" --server "$NEW" --source "$src"
done
python3 -B "$t" compare "$work"
```
