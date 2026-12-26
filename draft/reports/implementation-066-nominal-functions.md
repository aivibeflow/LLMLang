# Standalone closed enum functions

This extends [layout eligibility](implementation-076-layout-eligibility.md)
from `6427a165a62d1b2321f85c8b6dba2f522890f69a` using
[ADR-066](../adr/066-closed-enums.md) for the x86-64 Linux target of
edition 2.5.8.1.1.

An ordinary named body may return a unit or ordered scalar tuple
constructor, or exhaustively match one by-value Copyable enum and
return a scalar leaf. Parameters and tuple fields may be fixed-width
integers or Bool. Literal leaves cover Bool, I32 and I64. A guarded
arm tests one Boolean field and must have an unguarded fallback.
Each binder is local to its pattern. The AST records parameter or
payload positions, exact declaration hash, variant names and arm order.
Replay checks the named body, exact signature and AST against the
selected declaration, including payload order and exhaustiveness.

The existing scalar contract verifier checks requires and ensures
over visible scalar inputs and scalar results. A chain of private
Boolean choices ranges over the declared variants, with one private
scalar tuple per variant. Guards and fallback for a variant use that
same tuple. No branch can read another variant's tuple. A constructor
is checked structurally and its completion is private. There is no
predicate syntax for observing the constructed value. This leaves
general enum reasoning, raw tag casts, non-Copy extraction, multi-enum
signatures, nested control flow and foreign ABI crossing outside this
path.

Discovery uses the existing public provider proof, capability graph
and emission checks. The inventory includes all declared payload
widths even when the body ignores a field. Native execution uses the
existing enum definition and its layout assertions.

## Reproduction

From `draft/build/server`, run
`cargo build --locked --features unified-conformance --bin llmlang-server`
and
`python3 -Bu tests/unified_nominal_enum.py target/debug/llmlang-server`.
The test authors five public functions through MCP. It checks exact
identity under binder renaming and declaration reordering, stale pins
and revisions, changed body and public proof failures, inactive
bindings, forbidden copying, wrong variants and unsupported targets.
It compares recovered source and AST hashes, checks direct and pinned
import discovery, and invokes the selected Linux exports at O0 and O3
after fresh File and SQLite imports.
