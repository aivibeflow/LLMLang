# Signed and qualified record results

Base `143a84548eba5000d2417bc7c64990bdc2b2bb82`. The [RFC](../RFC.md),
[ADR-054](../adr/054-structure-operations-and-object-behavior.md) and
[implementation projection](../adr/implementation-073-075-ast.md) record the
approved typed-path extension. The previous [unsigned mapping evidence](implementation-074-record-relations.md)
remains historical evidence. No edition or package selection was changed.

## Checked boundary

The result mapping remains a sole ensures clause with one assignment per
integer leaf and exact provided, required and public contract identity.
The new [verifier](../src/server/record_result/typed.rs) names each
occurrence relative to a typed parameter or the result. The logical
signature retains `struct_impl_hash`. For each qualifying record argument
and result the layout walk resolves selected type, layout, declaration,
contract, invariant rule, boundary and physical component path. Two
occurrences of the same declaration share no solver variable. The typed
query uses input ranges and input invariants. It never starts by assuming
that the constructed value is valid.

The executable projection supports a synchronous copyable record input
and a complete explicit nested record construction from qualified integer
fields and typed literals. Each evaluated addition, subtraction and
multiplication contributes a same-width range goal, including a discarded
intermediate within the expression. Contract terms remain mathematical,
including totalized division. Nested operations with hidden calls, guards,
loans, resources, implicit parent conversion or cleanup remain outside this
route. Components use host-order Linux x86-64 layouts and invariant-only
static contracts. Separate signed flat constructors and final writes from
direct integer parameters reuse the scalar and mutation models. Boolean
leaves, incomplete result guarantees, additional clauses, arbitrary statement
arms and general mutation expressions remain refused.

A caller uses the public mapping on the ordered typed actuals. It cannot
use the provider's private construction or infer an unchanged sibling.
The provider independently needs body conformance, call refinement and
all component checks. Each typed receipt carries `llmlang-record-result-paths/v1`
premises and a context hash over the full obligation with generated solver
inputs. The selected call obligation includes its exact verification context.
The emitted report removes the solver input and retains that hash.
The original flat unsigned proof uses its existing query and receipt format.

## Reproducible fixture

[The MCP test](../build/server/tests/unified_typed_paths.py) authors a Start
with `left.x < right.x`, and a Finish with `left.x <= right.x`. Each has
two occurrences of the same Cell declaration with an I32 field and write
boundary. Start's strict order entails representability of the increment.
The outer check uses operation exit. The exact promise is

```
record_result(left.x = input.left.x + 1, right.x = input.right.x)
```

File and SQLite exercise ordinary apply, verify, commit, clean Git recovery,
named reauthoring and independent body and implementation hash checks.
The fixture also covers embedded fields, invalid leaf paths, repeated and
missing targets, incorrect widths, noCopy, missing layouts, stale selections,
an unpromised sibling, swapped signed scalar arguments and a compatible repin.

| Identity | SHA-256 |
|---|---|
| Provider package | `3849adf8d2a83ae09c3184ec923fa45c2a3b7506cd79077a01e9c4264b93d660` |
| Mapping | `80405b35fcbb1bb7dc9e63319cf337bbc05f468c095d575be4dc355895f4d50e` |
| Step | `fb6c62d7aeb05efe46f4c6bdbcf3f6871cf909baec56edccfe21f6268db91c45` |
| Direct caller | `8653c2932b5480204a394555ff0f18936745a36171c1b4441b79dabfaa61b350` |
| Consumer package | `cfb17c7471fda821cfc4e57518f071ca26b9a7b089dfe476a3f050aa0b9c4d84` |
| Imported caller | `316473c7c4fa4dca91522e8d2c0815710bf5c4532dc62338c4932bea848fd165` |
| Replacement package | `69242c28d23b1ef99441348feeddbd4fbd8e9eaf152e892d268760553312a8a7` |
| Replacement step | `6cdeca8e8f6ad8ec0db03916df2f7d085e5a6198cf8c3f68e15502b5db913fef` |

The replacement commutes the two operands of the addition and rebuilds
its directly pinned caller. The imported caller keeps its implementation
and package hashes. Its selected call obligation changes from
`cd097779f1fd8b2fef7806c9f31e8483eb3a67b4d40adcafa3505f627ed6462b` to
`2c03aea52fadc3283132ce83d1a9e483fbaaf30540788714829f49672a161ca4`.
The imported body-conformance context changes from
`7c691738e8cff5cfd6372685d1a6536a2a5f7366cafaed2059f29307533ed190` to
`d699657c141fc73a0862b5da3c76995c0c8e808d6dc9b71a68e88351be818b5a`.
The old import fails closed until the new selection is applied.

* With input `(-2,7)`, updating the right sibling instead of the left
  preserves order but fails the mapping. The provider fails even though
  the caller alone can reason successfully from its promise.
* With an input declaration restricted to `(7,7)`, the mapping succeeds
  and the root invariant fails at `(8,7)`. Both component checks pass.
* With both inputs fixed at I32 maximum, the identity promise and final
  invariant hold mathematically for `(input.left.x + 1i32) - 1i32`.
  The overflowing first operation fails the required arithmetic check.
* Linux x86-64 O0/O3 witnesses cover both calls, including `(-2,7)` to
  `(-1,7)`, and the signed flat constructor and relay through both extrema.
  These native observations are unchecked. They supply no proof of other
  targets, managed publication or rollback.

The local state backend invokes Z3. These results trust the implementation
of the checked projection, obligation generator and solver. No independent
proof certificate or general compiler-correctness result is claimed.
Focused checks include 15 named-tree and wire unit tests, one receipt
mutation test and six existing MCP regression scripts
(`unified_record_relations`, `unified_record_multiplicity`,
`unified_signed_record_values_e2e`, `unified_explicit_parent`,
`unified_multiple_parents` and `unified_record_values_e2e`).
The new script exercises 19 negative scenarios per store and 52 unchecked
native comparisons across both stores.

Run from the repository root with the existing Rust and solver toolchain

```sh
(cd draft/build/library && CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked --lib -- named_function_text::parent_record named_function_text::record_call)
(cd draft/build/server && CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked --features unified-conformance --lib -- record_result::)
(cd draft/build/server && CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --features unified-conformance --bin llmlang-server)
python3 -B draft/build/server/tests/unified_typed_paths.py draft/build/server/target/debug/llmlang-server
```
