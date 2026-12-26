# Local zip consumption with owned pairs

The [ordinary MCP replay](../../tools/bootstrap/check_zip_consumers.py)
uses the exact portable providers selected in both linux-core and
linux-examples. It adds temporary Linux x86-64 callers without changing
the catalog. The three source contracts are defined in the [RFC](../RFC.md)
and [language reference](../docs/lang.md).

| Provider | ImplHash | Required and provided contract |
| --- | --- | --- |
| stdlib.zip | `cd15f9cc9ed2f8b17890de9654d0fbc00ba4c86c3efe296ebc17abf8d659f992` | `18fa62431b449f6237b5b73563c78a7e0d32da16c4a0238d23b5af8ed11486ac` |
| stdlib.next | `1eda5da52fce5accec677611290fdbdfe6ddb45040b5ed2d3ba64d56065949ac` | `a50b874877e3fe5f0d7090112980498dced352cdd48f15d94584b21677a2064f` |
| stdlib.position_iter | `98ffd638e86aa16a997b72dc63bf399ef37583eea80b355a2ca8236f040070f4` | `8c957cf72501319d03fc2f7e709890a97477ef8021e1675dfead896e8cb7dd3a` |

## Checked composition

The [source projection](../src/library/named_function_text/zip_consumer.rs)
requires a local mutable cursor, two transferred input owners, exact
explicit type arguments and direct pins. For example, with the hashes
abbreviated to the roles above, the two-pull caller has this shape.

```text
(left: Iterator<ByteVec>, right: IntoIterator<I32>) -> Option<Pair<ByteVec,I32>>
{
    let mut pairs = call::<ByteVec, I32>("zip", "pairs_in_order", left, right);
    let previous = call::<Pair<ByteVec,I32>>("next", "first_iterator_event", pairs);
    call::<Pair<ByteVec,I32>>("next", "first_iterator_event", pairs)
}
```

In the search caller the third parameter is
`predicate: CallableMut<Pair<ByteVec,I32>,Bool>`. After constructing the
same cursor the caller returns the `Option<USize>` from one explicit
`position_iter` application to that cursor and predicate.

The [composition proof](../src/server/zip_consumer.rs) checks the caller
body locally. Both public caller contracts are empty. The approved
`first_iterator_event` and `first_observation` predicates describe a
supplied receiver. The caller's cursor is a local variable, so exporting
either predicate on the original inputs would change its meaning.
A downstream caller receives no such guarantee.

For both forms, the selected `pairs_in_order` proof supplies one conversion
and ordered left-first pulls. A left miss skips the right side. A right
miss discards the unpaired left item. The result retains any input loans
while the cursor is live. The complete typed shape excludes extra
observations, aliases, copies or escaping borrows.

* Two exclusive reborrows advance the same cursor. The second starts at
  the first post-state even after absence. The verifier tracks separate
  event slots, the unpaired left discards, scope cleanup of the first
  option and transfer of the second option. Cleanup of the cursor follows
  cleanup of the first option.
* Search consumes the predicate once. The provider supplies an ordered
  false prefix of length n and a terminal true callback or absent pair.
  The caller checks that there are n+1 left pulls and that right pulls
  equal callback transfers plus discarded left items. An arbitrary
  ordinal receives a callback exactly when its pair was yielded. Ownership
  passes to the callback, which can retain those owned values.

Both jobs require verified provider bodies and the two exact caller
refinements. The solver checks event accounting under those premises.
Source and ordinary ownership rules establish which slots are moved or
cleaned up. These checks assume normally returning steps, intrinsic
resolution and conforming synchronous callbacks. Checked index overflow
remains a trap. There is no fusion, progress, allocator or termination
theorem and no general pair projection or new lifetime syntax.

## Reproduction

File O0 and SQLite O3 author, verify, commit, restore clean Git copies,
reopen, reverify and build both selections. The first includes ByteVec
with I32 in both orders. The second also includes both equal-type pairs.

| Selection | VersionHash |
| --- | --- |
| Four callers | `b67b9ba023878f46c29015842c6aceeaf1169634fac56b35b14e57eba94866ef` |
| Eight callers | `d68180d2ab87398a8e3b80c6849061090fc7d9a4a8477a3f6de30e3a3819c1c1` |

The first four receipts remain unchanged. The expanded selection has
16 distinct ADR-029 obligations and 20 ordered call sites. Repeated
`next` calls share compatibility and have distinct ordinal and transfer
digests. Both stores reproduce ledger
`ee45b36fe970b90f3ae7cf0be06238bdd94e83b987d495ab14c6ddb954b96003`.
Each rejects 52 source, type or contract mutations, four substitutions
using a different actual provider and its own contract, stale build
inputs and a transplanted obligation and verification-run table pair.

Unchecked native controls cover 16 two-pull event patterns, including
asymmetric absence, owner deallocation and resumed yields. They also
check callback order, both shorter sides, borrowed iterator suffixes,
and equal-content owners with distinct addresses.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/library/Cargo.toml --lib -- named_function_text::zip_consumer named_function_text::observation_call named_function_text::owned_event named_function_text::iterator_chain
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- --include-ignored zip_consumer:: observation_call:: iterator_chain:: owned_event:: sequence_proof::checked_iterator_observation sequence_proof::checked_slice_observation
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
for suite in zip_consumers zip_calls observation_calls owned_events iterator_chain
do
    python3 -B "tools/bootstrap/check_${suite}.py" draft/build/server/target/debug/llmlang-server || exit 1
done
```
