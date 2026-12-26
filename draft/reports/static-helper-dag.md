# Finite helper graphs in static constructors

The [typed projection](../adr/implementation-073-075-ast.md#initializers-for-package-statics)
checks a finite local graph of exact portable U8 helpers. It derives
each increment from the body before using it in a parent. Every use
checks its own input range, including a second call to the same child.
No helper executes during startup. The image must still be able to
install the materialized value in each selected slot. This changes no
proof owner, static identity rule, public contract or entry protocol.

## Selected calls and invalidation

The [two-store transcript](static-helper-dag.json) records both selected
graphs, the slot keys, constructor and proof identities, wire and payload
digests and toolchain. In each graph, the ordinary MCP test checks
verified runs for four helper bodies and four exact compatibility edges.

| Function | Return expression in mathematical notation | Maximum input | Increment |
| --- | --- | ---: | ---: |
| leaf | x + 1 | 248 then 249 | 1 |
| left | leaf(x) + 1 | 247 | 2 |
| right | leaf(x + 2) | 246 | 3 |
| top | right(left(x)) | 244 | 5 |

At the upper endpoint, top passes 246 to right, which passes 248 to
leaf. The constructor uses top(top(32)) and top(0), checking arguments
32, 37 and 0 in order. Both versions yield (42, 5). Widening just the
leaf input bound preserves its BodyHash and changes its ImplHash.
Rebinding changes the three parent bodies, constructor, slot ContentHash,
package VersionHash and construction proof key. All parent contracts
stay fixed. A second declaration retains the original selection and
evidence. The test checks one live version, both current slots and exact
restoration of all exported tables from a clean Git clone.

## Verification per store

Each row measures one verify_workspace request on File or SQLite.
Both produced identical evidence. Each construction proof has a 491-byte
wire and 304-byte Alethe payload. Carcara rechecks the exact query.
Helper proofs still require ordinary verification on cold recovery.

| Request | Direct Z3 starts | Boogie batches | Generated | Rechecked |
| --- | ---: | ---: | ---: | ---: |
| Initial | 4 | 1 | 1 | 0 |
| Warm initial | 0 | 0 | 0 | 1 |
| Repin leaf and callers | 3 | 1 | 1 | 1 |
| Clean recovery | 5 | 1 | 0 | 2 |
| Warm or restarted | 0 | 0 | 0 | 2 |
| Exchange the two construction payloads | 7 | 1 | 2 | 0 |

Exchanging payloads preserves the verdict fields. Both exact checks
miss and regenerate the original evidence. A wrong required pin fails
at authoring. A wrapper invoking a leaf twice at bound 41 would work
for the actual input 40, but fails on 41 because the second argument is
42. Constructor admission, ordinary verification and commit all refuse
the invalid graph. Other controls cover overflow, false leaf and parent
guarantees and an invalid domain. Ordinary nonempty record_result
admission still rejects signed and nested examples. Unknown operations,
effects, global access, allocation, cleanup and recursion have no rule
in this projection.

Synthetic resolver tests exercise back edges, missing providers, a stale
pin on a completed child and a 4,097-node graph with repeated edges.
These test traversal separately from immutable package authoring.
The restored Linux executable exits 9. A separate native test observes
42 after installation for a wrapper applying the same leaf twice on
both stores at O0 and O3. These are unchecked observations.

## Reproduction

Use the [matching server, tools and damage fixture](static-initializer-calls.md#reproduction)
through compilation of the damage executable. Then run the focused tests.

```sh
python3 -B "$tests/static_helper_e2e.py" "$debug/llmlang-server" --damage "$work/damage" --dag >"$work/dag.json"
cmp "$work/dag.json" draft/reports/static-helper-dag.json
cargo test --offline --manifest-path draft/build/library/Cargo.toml --lib -- static_ unified_projection_and_closure
cargo test --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- static_ only_features_hosted_main --test-threads=1
```
