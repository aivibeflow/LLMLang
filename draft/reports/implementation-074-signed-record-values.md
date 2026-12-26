# U147 signed and mixed immutable record values

Parent `9bbe4075109e79e5188a755b64cbb2acacfc9e35` introduced the
[unsigned projection](implementation-074-record-values.md). This extends
that projection under the unchanged 2.5.8.1.1 unified-conformance gate.

## Checked scope

[The flat constructor rules](../adr/implementation-073-075-ast.md)
admit fixed-width integers and Boolean fields. The additional named reader
uses the original literal decoder for I8, I16, I32, I64, U8, U16, U32, U64
and Bool. It checks the magnitude before negation and narrowing, including
I64 minimum. Equal-width comparisons retain signedness and Boolean
comparisons allow only equality and inequality. A Boolean parameter,
field or local is also a guard. Parameters, locals, copies, field reads
and choices retain the exact scalar type. No coercion occurs at a join.

The exact Linux x86-64 layout and copyable declaration determine the
allowed fields. The state solver retains integer input bounds and encodes
negative literals as mathematical negatives. Conditional scalar selections,
record selections and failing-site witnesses use Boolean or integer sorts
from the validated AST. Every executed literal must establish each
applicable write and exit invariant, even if a later return discards it.
The existing unsigned record_result adapter remains restricted to
unsigned parameters and fields. The mixed examples carry static structure
invariants and an empty function contract.

No general arithmetic was added to this pure projection. Overflowing
literal magnitudes are rejected at admission. The test also rejects
a potentially overflowing signed addition. There is no proof or native
authorization for that arithmetic here.

## Exact MCP evidence

From `draft/build/server` build with
`CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --features unified-conformance --bin llmlang-server`
and run `python3 -B tests/unified_signed_record_values_e2e.py target/debug/llmlang-server`.

| Identity | Digest |
|---|---|
| extrema VersionHash | `37ec72361e6e76b3a137e224c1ce5993da06ae407bc2f3094fc3bb46e701a463` |
| Declaration | `c5878b4a6fd00f1807f6146892d23950522d5ff3ceb47e87509126d94a37672d` |
| Type | `095f4f1491b531972eceb863c81d99fa381b20dc81d8c7464d106d252abd5420` |
| Layout | `258dc7f5477669fcf1cb6d60f02101d44084b683cd3b76ff2403383c7f1f03f6` |
| State contract | `e40f32ed2f5800fa3f9415eca191b160cbe97391847fb4c93e8111997c60df65` |

File and SQLite independently published the same three functions.
Each session reauthored the printed text, recomputed BodyHash and
target-scoped ImplHash, checked signature, structure type and provided
contract edges, and compared repeated verification results. Alpha-renaming
preserved identity and reversing a guard changed it. Each verification
checked six invariants in total, covering ordered I64 endpoints and the
Boolean ready field. Both opposite-store Git restores started unchecked.
Reopening preserved all rows and verification succeeded.

Each author session checks 18 malformed edits with unchanged workspace
revision, forbidden copies, a mixed unsigned-contract mismatch and
ambiguous layout selection. Three invalid workspaces fail verification
and commit. Their witnesses cover reversed signed ordering, a discarded
literal with ready false only at x equal to -1, and an invalid endpoint
at I64 minimum. Each leaves the independent invariant verified.

Linux x86-64 O0 and O3 native observations compare all nine fields of
each returned record to independent Rust expectations. Twelve values
per I64 input, both flags and all byte tags give 73,728 inputs per export
and 884,736 comparisons over three exports, two stores and two levels.
These observations are unchecked. The proof covers the declared invariants,
not every value in the native oracle.

## Component boundary

The existing parent constructor separately checks the root and two
occurrences of the same exact signed component, including each type,
layout, contract and path. An invalid left occurrence fails only its
own invariant and blocks commit. Reversing the declared component order
is rejected. The parent initializer representation in
`named_function_text/parent_record.rs` has no general value join.
Its construction jobs carry concrete component states. The ordinary
flat constructor has one root type pin and cannot replay a set of nested
type selections or attach guarded component obligations. A conditional
parent literal therefore still fails with "expected one complete parent
record initializer". No parent or nested invariant is flattened away.

The unsigned record values, invariant constructor and parent record MCP
regressions passed. The prior unsigned selection retained VersionHash
`9f808ba36f7ed46963e267a1858323c975e4cb272ddb83d05e628a74391303bb`.
No new ownership, cleanup, suspension, ABI, catalog or edition policy
was introduced. No full release matrix or native Darwin run was performed.
