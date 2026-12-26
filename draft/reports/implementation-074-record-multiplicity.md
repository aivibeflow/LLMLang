# U147 multiple copyable record values

Parent `79c1d448b06d3ed2105965a7c47f27dbcd2480b9`. This extends the
[public record mapping](implementation-074-record-relations.md) and
[invariant-only call](implementation-074-record-boundary.md) paths under
unified conformance, on the existing Linux x86-64 ABI.

## Admitted scope

[ADR-054](../adr/054-structure-operations-and-object-behavior.md#L145)
allows arguments passed by value to copy records whose exact declaration
is copyable. The prior single-owner transfer rule remains in force for
noncopyable values. In the new multiple-value case every record must
be copyable and have an exact flat layout and static invariant-only
state. No borrows, projections, cleanup or resource arguments participate.
The returned slot must have the exact result declaration. Only this
local copy can be updated. Every call argument must be a different
whole parameter, used once. Ordered indices preserve repeated nominal
types and the result type hash must agree with its declaration.

Two profiles are covered.

* Record-only calls can carry an empty function contract. A provider can
  return an explicit whole slot. The public guarantee is the declaration
  invariant. Returning one particular argument is observable in a native
  test but is not promised by that contract.
* Additional unsigned arguments require the existing sole complete
  `record_result` mapping. The exact provider independently proves its
  final field assignments and state changes. The caller instantiates only
  the public scalar mapping using the actual slot order. Scalar names
  with the same type remain distinct. Unsupported field relations and
  missing mappings fail verification.

## Proof boundaries

Each input occurrence has separate bounded symbols, layout, type, rule
and parameter index, even for two parameters with the same declaration.
A provider that returns an unchanged value checks its actual result slot.
A mutating provider checks the input roles and the existing write and
operation-exit obligations. An opaque caller has an independent result
role numbered after all input slots. This internal role consumes no ABI
argument. Only its fields contribute to the result read set. The caller
makes no assumption about which incoming record is returned.

The record retention check now checks all multiple-value requirements
using the declaration. Previously a successful sibling binding could
mask a mismatched second requirement. The regression imports two
interfaces sharing both declarations and changes one contract or
signature. The change is refused before a caller can use the mismatch.

## Focused reproduction

The focused run passed 16 library tests, four server evidence tests and
five HTTP MCP scripts. Debug symbols were disabled for these builds.

From `draft/build/library` run

```sh
cargo test --locked --lib -- named_function_text::record_
```

From `draft/build/server` run

```sh
cargo test --locked --features unified-conformance --lib -- record_mutation::evidence record_result::result_receipts
cargo build --locked --features unified-conformance --bin llmlang-server
for test in unified_record_multiplicity unified_record_relations unified_record_boundary unified_record_mutation unified_record_package
do
    python3 -B tests/"$test".py target/debug/llmlang-server || exit 1
done
```

The new HTTP MCP script publishes two packages and restores independent
Git checkouts on File and SQLite. It verifies warm repeatability, named
replay, semantic BodyHash and ImplHash projections, required contract
and declaration/type edges and discovery with an exact multiset of
arguments. Removing one repeated argument excludes the function.

The record-only call uses slots [1, 0, 2] with result role 3. The mixed
call uses [5, 3, 0, 4, 1, 2] with result role 6. Both have three separate
input checks and one public result check per caller. The controls include
a stale version, weakened contract, missing layout selection, incorrect
signature pin, noncopyable additional argument, borrowed, repeated,
missing and wrong-typed arguments, partial mapping, record field on the
right-hand side, incorrect provider output, invalid provider invariant
and a same-width scalar swap. The last three cases fail ordinary proof
and commit. A same-type record permutation has a distinct implementation
identity and cannot be ruled out by an invariant-only contract.

| Function | Implementation hash |
| --- | --- |
| points.update | `77c4747c1c8e9e6b2d5ea8c061a63f4794afcafaddce4ccbf7737a6559ae47c0` |
| points.pick | `ba5cf9bb8bc9c155b51029277754a84d6f094f884ba65cc8bd513b332c311877` |
| points.mapped | `9bf93400c596dec72a6bea5b9c1808d58029a1d88c562af1999497283c750b76` |
| points.select | `dd442fcc5e9b4df0474b1710f1a8f2b035fc7b9af3cbc91ee3f6890fe38c372e` |
| consumer.mapped | `ce45a4c153c14b1b63d4b2add204d960de626a32f7bba30d212c504a8e99b652` |
| consumer.select | `95dfaf670cb5dd344af74d9cfc3968b699165e1267300d867b942cfd8fb01923` |

Eight native witnesses span both stores, both packages and Linux O0/O3.
Each checks 15 combinations, both orders of the repeated inputs, the
scalar mapping and preservation of the original records. These are
unchecked observations. No signed or nested result mapping, general
record-field relation, new precondition syntax, implicit coercion,
ownership change, edition adoption or broader execution authority is
claimed. No Darwin execution or full release matrix ran.
