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

## Multiple Copy arguments and a selected local call

The follow-up to `d1c57b263931c0d112bc6a5f01f10b51a94bab8e` extends
the single argument boundary above for scalar results. A match arm can
itself match a named enum parameter. Every level checks all declared
variants, arity, payload types and guard fallback against that slot's
constant hash. A leaf can read a scalar parameter or the current arm's
payload. Capturing an outer payload in an inner arm remains unsupported.
Private choices and tuples belong to parameter positions. Two parameters
of one nominal type vary independently. Repeated inspection of one
parameter uses the same tuple.

The admitted forwarding body is one qualified local tail call to a
closed match. Its arguments permute whole parameters exactly once. The
callee's ordered signature, result, public and provided contract and
Linux x86-64 selection must match exactly. This path requires the same
provided contract hash on the caller and callee. The ordinary verifier
still checks the precondition at the permuted call site and verifies
body conformance and public refinement. The private projection passes
scalar arguments first and then each complete tuple in callee order.
A scalar source caller cannot supply private components.

The named reference records the ordered parameter tags and result in
the existing direct reference wire fields. The canonical interface call
retains the qualified name, implementation and required contract pins,
and the argument positions. The capability graph follows this edge.
Filtered discovery checks the selected provider, proof and emitted call
before admitting the caller. Imported discovery covers a pinned published
pair. Cross-package forwarding, arbitrary repeated arguments, enum
predicates, owned payloads and foreign crossings remain outside this
implementation.

Run `python3 -Bu tests/unified_multi_enum.py target/debug/llmlang-server`
from the server build directory. The fixture obtains the order of
`tones.choose` from MCP and authors `tones.relay` with the permutation
`[2, 0, 1, 3, 4]`. It checks stale provider selection, invalid or
unavailable variants, incorrect multiplicity, private selectors, wrong
preconditions and public refinement, then compares hashes and named
source after cold import. Each of the File and SQLite runs checks
both exports against 54 input combinations at O0 and O3.
