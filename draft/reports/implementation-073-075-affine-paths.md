# Concrete affine record paths and cleanup

Parent `fcae9a5bacea4640bdb3f3ea2f42e5f73fd32a45`. This extends the existing
named record mutation body for edition 2.5.8.1.1. The [MCP test](../build/server/tests/unified_affine_paths.py)
constructs a four-component owner with a parent, a parent of that parent,
an owned record field and four selected cleanup providers.

## Ownership and identity

The [structure operation rules](../adr/054-structure-operations-and-object-behavior.md)
allow scalar reads through a shared, exclusive or owned root. Writes require
exclusive access or ownership. Qualified places start at argument zero and
retain every declared alias, including inherited paths. Exact Linux x86-64
type and layout selections are checked at each component. This projection
uses host I64 leaves, static state rules and an empty function contract.
The optional second parameter is a Boolean controlling one explicit early
return. Existing literal parent writes retain their original AST encoding.
Local names normalize to slots. Reordering fields or changing a path,
borrow mode, guard, owner transfer or error value changes the semantic
body or fails validation.

The following complete owner update returns a Result of the exact owner
and I32. An error leaves the owner in scope for destruction. Success moves
the complete owner, including all its cleanup obligations.

```
{
    let old = p.base.first.part_value;
    p.base.first.part_value = p.tail.last_value;
    if stop { return Err(23i32); }
    p.tail.last_value = old;
    Ok(p)
}
```

The [state solver](../src/server/state_solver.rs) uses the field value at
the write position where a binding was captured. It checks both reachable
exit prefixes from the same entry state. A temporary zero followed by
restoration passes an operation-exit positivity invariant. The identical
update with a write invariant fails at the first assignment. An error
return before restoration must satisfy its own exit obligations.

## Legacy cleanup

[ADR-063](../adr/063-structure-cleanup.md) retains a synchronous, safe,
exclusive `self` provider returning Unit in this edition. The selected
provider can snapshot and update qualified scalar places. Its state
obligations are verified separately. The ordinary native emitter uses its
existing owner and binding checks. The verifier retains the exact cleanup
provider, contract, type, layout and component path in the mutation query.
Borrow and transfer preserve the owner. A consuming scalar return and an
explicit error destroy it.

The test observes a complete owner releasing Whole, Branch, Part, Last.
Whole's operation changes the Part field before Part's operation reads it.
Failure after initializing the two complete components, before constructing
Whole, releases Last, Branch, Part. It never invokes Whole. Both the actual
package artifact and a separate instrumented replay of the emitted provider
bodies run at O0 and O3. Only the replay records destructor events.

## Reproduction and limits

From `draft/build/server` run
`python3 -B tests/unified_affine_paths.py target/debug/llmlang-server`
with a unified-conformance build. The test checks authoring, verification,
publication, canonical replay, clean Git checkout imports into independent
File and SQLite stores, exact AST and implementation digests, and execution.
It does not introduce generic structure inference, implicit inherited field
lookup, arbitrary aliased roots, member moves out of a cleanup owner, new
resource profiles, foreign operations, or a new cleanup order.

## Focused evidence

Both stores recovered
`4d1f7c372d36b7cf74573dd1e9081395d4f16da81ddca30f89f385a30c3f08e6`.
The positive fixture produced 37 mutation and observation checks and four
construction checks for the fallible factory. Ten invalid authoring attempts
cover field qualification, shared writes, component moves, aliasing, explicit
cleanup bypass, incorrect return, construction order and ABI. The solver
reported concrete positive-to-zero counterexamples for the inherited Part
on the error exit, Last on the normal exit, Whole during cleanup, and the
first assignment under the stricter write rule. Each blocked commit.
