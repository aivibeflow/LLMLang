# Affine enum fields in concrete records

Parent `ddf7898c94b2be83a9a0a9737ac41dcd664f3754`.
This extends the [record expression verifier](implementation-073-075-record-quotients.md)
on Linux x86-64 for exact ADR-066 declarations.

## Borrowing and replacement

The [closed enum declaration](../adr/066-closed-enums.md) may forbid
copying even when every payload slot is a scalar. Copy policy affects
ownership and leaves the discriminant and tuple layout unchanged.
A shared, exclusive or owned record can expose a Copy scalar by matching
its enum field in place. The following qualified read keeps the record
intact.

```
match p.base.first.sample {
    constant::nested::Sample::Data(x,n,ok) if ok => n,
    constant::nested::Sample::Data(a,b,c) => 7u8,
    constant::nested::Sample::Empty => 0u8
}
```

Each arm binds its own tuple positions. The optional guard uses the
existing single Boolean binder form. Every variant needs exactly one
unconditional arm. A guarded arm precedes the fallback for that variant.
The verifier evaluates both selections against the same typed snapshot.
The entry proof uses the discriminant and Boolean slot in an SMT conditional.
After replacement the proof reads the concrete constructor at that point.
Legacy arm hashes omit the absent guard.

A fresh forbidden enum may move between locals and into a replacement
field. The verifier invalidates the previous local at each move. The
only branch in this straight-line update form returns immediately, so
the remaining statements cannot reuse a moved value through a join.
[ADR-052](../adr/052-ownership-and-memory-model.md) and
[ADR-054](../adr/054-structure-operations-and-object-behavior.md)
require an exclusive or owned receiver for mutation. Copyable records
still require copyable components.

## Construction and cleanup

A completed constructor prefix can include a literal enum after the
parent and child. The success literal consumes the prefix in declaration
order. Failure releases only initialized components in reverse order.
The scalar tuple itself has no cleanup operation. The whole owner does
not exist on this path. Complete owners retain the edition 2.5.8.1.1
order specified in [ADR-063](../adr/063-structure-cleanup.md).
The fixture observes these provider calls in a separate instrumented
compilation after running the ordinary artifact.

| Exit | Observed cleanup |
| --- | --- |
| Constructor fails after base, tail and ticket | Last, Branch, Part |
| Shared read or exclusive update | None during the borrow |
| Consuming scalar return or ordinary error | Whole, Branch, Part, Last |
| Successful owner transfer | None until the recipient drops the value, then Whole, Branch, Part, Last |

## Limits

ADR-063 prohibits directly moving a field out of a record with cleanup.
This route does not admit partially moved owners. Supporting a hole in
other records would require rules for which invariants remain applicable
and when the enclosing value can be used again. Concrete enum payloads
are limited to fixed integers and Boolean values by ADR-066. Adding
ByteVec or record payloads would require extending the declaration and
wire types and specifying binding, guard-failure and destruction behavior
for an owned payload. There is no inferred destructor or arbitrary guard
expression. State views still compare only unit enums.

## Reproduction and evidence

In `draft/build/server` build the unified conformance server using
`cargo build --locked --features unified-conformance --bin llmlang-server`.
Run `python3 -B tests/unified_record_borrows.py target/debug/llmlang-server`.
The ordinary MCP fixture checks the semantic AST and implementation
digests independently, replays named canonical bodies, commits and
reimports a clean Git package. Both File and SQLite recovered
`f041f6e41945af2cb305417b05abcbf3c1e6b37f1f686eae94b0ed0088f6ca29`.
The run verified 34 mutation and five construction checks. Both stores
passed O0 and O3 execution and the cleanup trace checks.

Fifteen invalid bodies and two unsupported payload declarations failed
authoring. Five staged changes failed verification and commit. The
counterexamples isolate an invalid early exit repaired on the normal
path, an invalid normal exit, both values of the entry guard and a
broken parent invariant. The separate existing
`unified_owned_byte_vec_e2e.py` fixture passed for both stores with
267 cases per build. ByteVec remains an independent whole-value move
control outside the closed enum declaration.
