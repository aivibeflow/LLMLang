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

## Selected package forwarding and active outer payloads

The follow-up to `00254f6a0852f2948c40a35ac850b033f0caa7fe` extends
the preceding scope in two places.

* An inner match arm can use the scalar field of a lexically enclosing
  active pattern as its result or a Boolean guard. Local fields keep
  their existing numeric slots. An outer reference records the number
  of enclosing arms and the field position. Validation walks the active
  path and checks the declared field type. The verifier reads the same
  parameter, variant and field in its private tuple. Guards do not make
  binders available to fallback or sibling arms.
* A qualified tail call can select a closed match in another package.
  The caller retains the exact public interface, qualified name, ordered
  signature and contract, plus the Copy enum declarations used in its
  prototype. The import selects the provider version. The canonical call
  records the argument permutation and the interface requirement. Provider
  implementation and publication inputs enter the selected compatibility
  obligation. The ordinary native emitter must reproduce that obligation.

The verifier checks the full permutation against the nominal signature.
Only scalar parameters and the scalar result are observable in a public
contract. Their ordered projection forms an abstract declaration for the
caller's proof. The caller has to meet its retained precondition. The
provider separately proves its body and refinement to that exact public
interface, even when its provided contract differs. Diagnostic replay
checks the first public call and requires explicit values for every
referenced input. A completed, unused private field cannot determine
a guard or the witness.

Run `python3 -Bu tests/unified_enum_package.py target/debug/llmlang-server`.
The test discovers and invokes `tones.choose` from `client.relay` with
two arguments of the same nominal type and a third of a different type.
A deliberately crossed scalar pair violates the public precondition
despite the implementation's weaker precondition. Other controls exercise
stale selection, altered nominal declarations and build inputs, unavailable
payloads and an unproved caller guarantee. Recovery checks the source,
canonical hash, selected binding and proof context in File and SQLite.
Each Linux optimization level checks 54 forwarded results and 18 integer
payload results in each store.

The scope remains one exact Linux x86-64 whole-parameter permutation to
a closed match. The package route requires an unchanged public interface.
There is no new repinning policy, representation, general enum predicate,
ownership transfer, destructor, callback or foreign ABI authority.
