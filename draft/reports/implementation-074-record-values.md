# U147 fixed unsigned record values

Parent `8f62d2e56740dd44a96cad69e142bf8b58691048`. This uses the existing
Linux x86-64 constructor route under unified conformance, edition 2.5.8.1.1.
[ADR-054](../adr/054-structure-operations-and-object-behavior.md) ties copy
permission to the exact declaration. [ADR-063](../adr/063-structure-cleanup.md)
excludes cleanup owners. The existing canonical AST controls expression
order and the temporary at each join.

## Scope and proof

The original literal and final move reader runs first to preserve existing
bytes. The additional reader accepts immutable local construction, copies,
field reads, scalar and record choices, and nested choices in a constructor
returning the exact selected record. Tests compare equal-width unsigned
values. Both arms supply a single expression. Inputs and members in this
extension are U8, U16, U32 or U64. There are no arithmetic operations in
the new expression subset. Normalization retains ordered fields, typed
projections and branch-local temporary definitions. Local spelling remains
in named text. The exact layout resolver independently checks every
literal and every projected field against the selected declaration, including
fields that both arms could consistently misspell. Native emission uses
the replayed constructor with the existing checked layout.

The proof projection uses canonical binding ids. Each scalar comes from
a bounded input, a range-checked literal or an equal-width selection.
Record joins select each field under the same test. Every construction
site carries its enclosing path condition. Each invariant must hold on
the return and at every executed literal, including unused locals, with
no entry invariant assumed. A counterexample reports the first violating
executed literal. The separate record_result jobs check the entire returned
mapping and field bounds. Both routes use the existing obligation machinery.
There is no new contract notation or wire format.

## Reproduction

In `draft/build/server` build with
`CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --features unified-conformance --bin llmlang-server`.
Run `python3 -B tests/unified_record_values_e2e.py target/debug/llmlang-server`.
The invariant constructor and record mutation regressions also passed using
`tests/unified_invariant_constructor.py` and `tests/unified_record_mutation.py`.

The two isolated MCP author sessions produced these identical identities.

| Selection | Hash |
|---|---|
| pairs VersionHash | `9f808ba36f7ed46963e267a1858323c975e4cb272ddb83d05e628a74391303bb` |
| Pair declaration | `4c4970151c88999c1c32f489a7ebc795a4e6a1fdba7429703a65de9bb5480aec` |
| Layout | `a9e75602f044d1f369a2545d7d6a33804ec60d7411e1bad66096abd535030a12` |
| Structure type | `74f50afea525e0665f1f58ac48957ff50415a7cea1d76b5d99c20e87833f3a0f` |
| State contract | `567e4cde6f21c0da161fde900d6da6a05520f3d4df50445b9fa74d5cc64f9b9c` |
| Whole-result contract | `841ee4405b3b6171238a352a3d3ad709d83b492ae6dff9431c43b66d1581d28a` |

Each store reauthored five printed bodies, recomputed BodyHash and the
target-scoped ImplHash, and checked exact signature, provided contract
and structure type edges. Alpha-renaming preserved implementation identity.
Changing a guard changed identity. Four functions prove both fields equal
the first argument. The fifth has the structure invariant alone. Each
verification produced five verified construction checks and eight verified
whole-result checks. Clean Git imports in the opposite stores began
unchecked. Reopening preserved the rows, followed by ordinary verification.

Fourteen rejected edits per store cover field names, coverage, duplicates,
types, range, pins, borrowing, mutation, statement arms, wrong target,
missing layout and forbidden copy policy. Three negative workspaces per
store separately violate only the invariant on a discarded local, both
contracts on a reversed guard, and only the whole-result mapping. Verification
and commit refused each one.

For each store and optimization level O0 and O3 the native Linux witness
compared five exports over all 65,536 U8 input pairs, 1,310,720 comparisons
in total. This is unchecked native evidence. The minimum function's agreement
with Rust min is an observation beyond its proved equal-fields invariant.

## Remaining boundaries

The new projection excludes record parameters, nested layouts, parent
subobjects, owned resources, cleanup, mutation, calls, expression arms with
statements, signed and word choices, arithmetic in choices, and suspension.
Their separate existing paths retain their own gates. No Darwin execution,
shared publication, or release matrix was performed.
