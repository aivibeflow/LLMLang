# ADR-073/074/075 implementation design — canonical semantic AST

Status: implementation working specification, not a new accepted ADR. Baseline: 094c1791e5078e0f86a51a10e811601ff24a96e0. Normative decisions: [073](073-unified-imports-and-foreign-calling-conventions.md), [074](074-bodyhash-and-duplicate-discovery.md), [075](075-content-addressed-binding-versions.md), [020](020-immutable-objects-and-implhash-calls.md), [050](050-function-target-scopes.md), [061](061-exact-package-dependency-versions.md). Historical profiles are unchanged.

## Frontend inventory and reuse (004)

| Component | Existing responsibility | Canonicalization seam |
|---|---|---|
| server/scalar_source.rs | syn braced blocks; lower, proof_body, compile; scalar IR and direct call pins | project resolved scalar statements/expressions; remove names only after lexical resolution |
| server/native.rs | prepared_body, source_calls, interface_call, direct_pin, native target checks, lowering | reuse resolved call sites, not flattened textual names as identity |
| server/native_methods.rs | receiver/type resolution, lexical scopes, method lowering | preserve resolved receiver and evaluation order; reuse scope information |
| server/native_record.rs, native_constant.rs | exact record and constant resolution | preserve exact semantic hashes and field identity |
| library/signature.rs | parsed typed signatures, authored named type resolution | reuse validated exact type representation; parameter position is binding identity |
| server/changes.rs | authoring, identity computation, selection, local references | construct candidate semantic body after resolution and before new identity |
| library/graph.rs | typed rows, exact pins, admission | extract semantic references and validate membership |
| server/contract_frontend.rs, boogie_lower.rs, state_verification.rs | separate contract parsing and proof lowering | consume canonical program semantics, do not treat contract parser as body parser |

The production native path uses syn::Block and visitors; the scalar path uses structured JSON IR. Neither is already a complete canonical semantic AST. No second source parser is required. Existing native interface_call allows unqualified matches and flattens dots; preserve historical behavior, use explicit import-slot resolution in the new profile.

## Canonical representation (005, 008–010)

A closed versioned AST must distinguish ordered statements/expressions, exact types and binding references from source syntax. Initial executable subset is deliberately limited; no opaque JSON fallback. A node not represented and admitted by the new schema is unsupported, not silently erased. The following is the coverage contract for the complete implementation, not a claim that all nodes are implemented.

| Family | Required preserved information |
|---|---|
| literals and constants | exact type, canonical integer/float bits or other language-defined value, exact constant identity |
| local and parameter | lexical binding identity, declared/resolved type, mutability, pattern, lifetime and capture mode |
| arithmetic/conversion | exact operator, operand/result types, overflow and rounding semantics, evaluation order |
| aggregate/field/index | exact type and field identity, bounds, ordered initialization, layout-sensitive semantics |
| control | block scope, branch ordering, short circuit, loop, break/continue target, match patterns, return, error propagation |
| calls | exact direct ImplHash or required external interface/contract/signature, ordered arguments, callable kind, indirect targets |
| ownership | move, copy, shared/exclusive borrow, reborrow, drop, cleanup, resource transfer |
| effects | state access, unsafe and intrinsic operations, atomic ordering, concurrency, suspension, callbacks |
| foreign | exact library/type, symbol, callingConvention; not artifact or selected ABI |
| proof/lifecycle | semantically significant proof references, initialization/destruction and cleanup edges |

Parameter bindings use ordered signature positions. Local IDs are monotonically assigned in deterministic lexical traversal, initializer before declaration. A lexical environment stack maps source names to IDs; innermost matching binding wins. Exiting scope removes its bindings; never recycle IDs within a function. Captures must preserve the identity of the outer binding and mode; closures and pattern binding need their own validated traversal before admission. Binding spellings are absent from this semantic hash projection. The storage renderer instead receives the name-preserving AST and keeps its spellings. Branch bodies are ordered, not sets. Never reorder operands or infer equivalence. Types are validated using the existing edition registry and exact type pins. Do not equate name normalization with changing historical FunctionSignatureHash rules.

### Flat record construction with invariants (005, 008, 009, 011, 012, 014)

The unified callable-effects constructor uses the existing version 1
`RecordLiteral`, `Let`, `Binding`, and `Return` nodes. The signature pins
the structure declaration. The literal pins its exact record type, derived
from the Linux x86-64 SysV layout. Check that the stored layout, member
names and member types agree with that declaration before admitting the
body. Every field occurs once. The initialization list retains source
order even when that differs from storage order.

A flat constructor with a structure invariant accepts fixed-width integer
and Boolean parameters, literals, and immutable scalar copies. Evaluate
each initializer before introducing its fresh binding. Expand a field
shorthand to the corresponding variable read. Resolve lexical references
to binding numbers. Validate signed magnitudes before narrowing, including
the signed minimum. I64 keeps its dedicated literal node. A final record
binding is consumed once by the return. The constructor can also return
the literal directly. These are distinct statement trees. Neither form
admits cleanup, resource acquisition, suspension, mutation or aliases.

Replay named text and compare the typed body, result pin, declaration and
layout on admission. For the [ADR-026](026-structure-contracts-and-invariant-verification.md)
construction check, translate each typed field value to a constant or the
original parameter it copies. Two copies of one parameter share a solver
variable. Never assume that a newly constructed record satisfies its
invariant. Check all applicable write and operation-exit invariants on
the complete literal with static compatibility. Retain the structure,
contract, rule, type and layout pins in the proof evidence. A function
contract may be empty or use the typed integer `record_result`
fragment where both models apply. Require the result proof and the state
proof independently. Other state expressions and deferred boundaries
remain outside this implementation.

### Initializers for package statics

ADR-062 selects the ordinary pure nullary constructor by its exact direct
call. For a flat record, require a single return of the typed literal in
declaration order. The same closed constructor is available for a record
without a structure contract under the empty function contract. Check
every field type and literal independently. For a nested literal use the
existing `parent_record` tree and the selected layout chain, including a
record with structure fields and no parents. Require an explicit record
at each occurrence. No nested record factory, partial completion, move, enum conversion,
word cast, cleanup or resource can enter the static value. The profile
currently requires Linux x86-64 and copyable declarations. The function
contract may be empty. A fixed integer return also supports identical
provided and required pins for one unconditional `ensures` rule, exactly
`record_result(n = 42, other = 5)` for these two fields and values.
Construct the complete mapping in declaration order from the checked
values and compare it to the stored predicate during graph admission.
The ordinary result verifier checks field arithmetic separately.

For a closed nested return, qualify every integer assignment by the
full physical path, including repeated components. A nullary signature
has no input roles or input invariant assumptions. Use the exact output
shape and the independently checked construction expressions. Prove
each component's invariant at its declared boundary as well as the
complete public mapping. Retain implementation, root and component
type and layout pins, rule, boundary and occurrence path in the
function evidence. A slot adds no proof subject.

A closed signed integer field can use same-width addition, subtraction
and multiplication of explicit I8, I16, I32 or I64 literals. Each
intermediate is a safety goal. Build-time evaluation separately checks
the range before passing a result to its parent. For the nested arithmetic
form require the result guarantee. The complete projection must match
the canonical decimal mapping, such as
`record_result(left.x = -2, right.x = 7)`. Compare the layout derived
for image installation to the selected constructor layout. A direct
entry needs a fully materialized image without an initialization call.
See [signed and nested recovery](../reports/static-typed-paths.md) and
[function-owned child and result rechecks](../reports/static-typed-replay.md).
The checked lower bound uses the exact component query. A closed
result uses a separate valuation of the whole typed equation. Rebuild
each query and check the matching witness before crediting a replay.
The [declaration-level SAT checks](../reports/static-state-models.md)
remain local. Validate the typed model and ordered occurrence paths on
a matching receipt before crediting a local verdict hit.

A flat field under the nonempty guarantee may call a local portable
`(x: U8) -> U8` function with exactly `requires x <= K` and
`ensures result == x + D` for decimal U8 constants K and D. Its single
return reads `x` once, followed by one or more checked additions of
U8 literals on the right or direct unary applications of such helpers.
Require identical provided and required contracts at every edge.
Keep every argument and both pins in the original typed trees.

Visit the selected finite graph in postorder. Refuse missing nodes and
edges to active ancestors. Within one immutable resolution, reuse a
completed result only for the exact implementation and contract pair.
Starting with offset zero, the value after each step is `x + offset`.
Before a call, require `K + offset` within the child's input bound.
Add the child's independently derived increment or the literal. Check
the new offset and `K + offset` both fit U8. Since each step is monotone
with nonnegative increment, these checks cover all inputs from zero to K.
Require the final offset to equal D. This proves the projection by
induction over completed children. Finite expressions and decreasing
dependency height establish termination separately from purity.

For verification and lowering, evaluate each closed argument once,
check it against the selected bound and use the proved increment.
Compare original typed site order with named syntax before lowering.
Keep ordinary body and call obligations for every helper, the conjunction
of actual preconditions for each constructor call obligation and the
full constructor result and invariant checks. Changing a transitive
implementation or required contract entails repinning each affected
caller through the constructor. The slot still pins only its own
initializer call. See the [diamond replay](../reports/static-helper-dag.md).

For flat unsigned fields, retain the original expression AST. Evaluate
literal leaves, same-width checked addition, subtraction, multiplication,
division by a nonzero value and proof-mode unsigned conversions by
structural recursion. Check each node against its own declared width.
The two operands are smaller closed trees. Neither a binding nor a call,
loop, state observation, effect or allocation is a leaf. This establishes
termination independently of the postcondition. A failed intermediate
rejects the expression before a parent can discard its value.
All applicable construction obligations belong to
the exact function. This adds no `record_result` inference.

### Flat record mutation with static contracts (005, 008, 009, 011, 012, 014, 018)

The version 1 `record_mutation` body retains ordered parameter types,
including each declaration pin and passing mode, a sequence of scalar
bindings and writes, and the result type and return operand. Number
parameters before immutable locals. A field read or write identifies a
parameter slot and one named field. Reconstruct the body from canonical
named text on replay. Require the exact Linux x86-64 SysV layout for
each parameter before using its fields. Reject aggregate aliases, method
calls, borrowed results, shadowing and writes through shared parameters.
An owned input must transfer directly to the same result type. There is
at most one such input. A body with only borrows and scalar parameters
can return a scalar or complete with Unit.

This profile has no calls, suspension, shared publication or early exit.
Apply [ADR-026](026-structure-contracts-and-invariant-verification.md)
to each input's entry state. A slot has its own logical fields even when
two parameters refer to the same declaration. Save scalar locals at the
point of the read. For each write check that argument's write invariants
and transitions against its immediately preceding and following states.
At operation exit check each written argument against its original and
final states. An unchanged shared input supplies entry facts. Record the
slot, declaration, type, layout, contract and rule in the proof evidence.

For [typed record paths](054-structure-operations-and-object-behavior.md),
projected construction preserves ordered member names and the full path
of each physical read. A checked arithmetic initializer retains its operator
and both operands. In the typed component projection permit direct integer
addition, subtraction and multiplication on exact operands. Require each
intermediate to fit its own type. Derived obligations carry schema
`llmlang-record-result-paths/v1`, ordered signature identity, typed leaf
maps, component premises and exact selected call context where applicable.
Hash the schema and the complete obligation including generated proof inputs
before stripping solver material from the receipt. Keep the earlier flat
unsigned proof route for its existing inputs.

For an explicit constructor with multiple record values or immutable
record borrows, encode `sources` with the ordered logical parameter types
and their passing modes. Each `source_field` contains its zero-based
parameter slot and nonempty field path. Retain the original single
by-value projection encoding. This route accepts either all by-value
or all shared inputs, or one by-value input alongside one or more
shared inputs. Fresh construction recursively requires copyable static
records and the complete typed mapping. A shared source supplies only
scalar reads. A fresh result may have its own declaration and layout.
Retain that result and its components independently of every input
when checking a pinned native package requirement.

The derived `typed_paths` object is keyed by `schema` (the version string
above), `signature_hash` (the exact function signature hash), `target`
(the ordered string pair `["x86_64","linux"]`), `inputs` and `result`
(maps from unique dotted names to fixed-width integer type strings),
and `premises`. For a projection, `premises.input` and `premises.result`
are arrays of the ordinary static rule objects extended with the physical
component path and exact declaration, type, layout and contract hashes.
Input rules also carry `argument_name`. A scalar-only constructor instead
records its result type, layout and optional state contract hashes.
For forwarding and call refinement, `selected_call` is the unique existing
call compatibility obligation for the caller, provider and required
contract. The enclosing job's `context_hash` is SHA-256 of the compact
sorted JSON array of the schema string and job before adding this hash.
It identifies a derived solver job. It does not enter source identity.

For an immutable whole-value return with one by-value record and
one or more shared inputs, the provider may move the owner through
explicit locals. The existing immutable exit checker must establish
the exact live slot on return. Bind its `immutable_exits` evidence to
the provider result job before computing the context hash. Relate
each returned leaf to the corresponding incoming owner leaf with its
complete physical path. This permits a forbidden-copy value with
static components. A local mixed transfer can also carry one selected
static release on the forbidden-copy root. Require cleanup-free children
and shared inputs, and the same root on return. Bind the selected
implementation, signature, layout, type and contracts in `transfer_release`
on state and result jobs with the actual owner slot and an empty source
cleanup sequence. Check the release implementation independently. A repeated
logical type or equal field value never substitutes for the live slot.
A caller still uses the ordered required mapping and a fresh result
role for state checks. It gains no private provider equations.

The typed integer `record_result` proof can separately check a moved
result when each field's final write copies a scalar parameter directly.
That flat write route rejects records requiring resource cleanup, parents,
nested aggregates or runtime checks. It does not model calls through
projected loans or concurrent observations.

### Selected parent records and mutation calls (005, 008, 009, 011, 012, 014, 018)

Unified `bind_structure` and `unbind_structure` compare the expected
declaration revision against the current type's layout. An explicitly
Linux x86-64 local binding requires one registered SysV type for the
declaration. An absent or ambiguous representation fails the change.
Store the exact type as a versioned publication root. Later edits and
target-scoped name resolution recover the declaration through that
same type. A target-independent interface can provide its exact
declaration hash directly.

A closed `parent_record` constructor has no parameters. Each initializer
names its declaration and lists ordered members. Require the selected
root type, each selected parent layout at its declared position, and
host-order I64 leaves. Initialize parents in declaration order before
own fields. The solver checks each occurrence and the enclosing record
with complete paths, including two occurrences of the same declaration.
A parent write uses the exact receiver slot and an explicit sequence of
parent aliases ending in its own I64 field. A single exclusive parameter
can support one or two literal writes through explicit parent paths when
every component is copyable. Assume all entry invariants and check each
applicable write and operation-exit rule on the affected path. Retain
unwritten sibling facts and the root and component layout identities.

A `record_forward` body binds a single qualified interface call to its
selected implementation and required contract. Resolve the ordered
argument positions, verify the exact types and passing modes, and
check the callee's reads, writes and final transfer in caller slots.
A shared reborrow uses `&*p`, an exclusive reborrow uses `&mut *p`, and
a whole owner passes by value. Each argument must be used exactly once.
This deliberately small profile rejects repeated places and subsequent
statements. This direct form handles no indirect or nested calls. A scalar
or Unit result requires a borrow-only input list. An owner transfer
requires the same returned record. The verifier records the slot map
and exact provider on the caller's state checks.

[ADR-063](063-structure-cleanup.md) preserves complete-owner cleanup
in layout declaration order in 2.5.8.1.1. For a non-resource parent
leaf with a static contract, the admitted cleanup body writes a single
I64 literal through the legacy exclusive `self` parameter and completes
with Unit. Require the exact selected operation, empty public and
provided function contracts, and verification of the leaf mutation.
Retain each cleanup path and selected pin in the constructor evidence.
The native compiler emits the existing Drop implementation on each leaf.
Ordinary mutation calls have no receiver preference. The legacy cleanup
signature is specific to that edition's associated operation. Resource effects, enclosing cleanup providers and the
later edition's reverse order are outside this profile.

### Imported records, conditional moves and partial construction (005, 008, 009, 011, 012, 014, 018)

The unified Linux x86-64 conformance path now admits a second
`record_forward` reference form. A package call carries the native slot,
qualified interface, required interface and contract hashes, signature
hash and ordered record type hashes. The named wire uses the existing
package reference and record tags. Local direct references keep their
existing encoding. The package call does not capture the selected
implementation in its body.

An importing workspace retains exact declarations, their contracts,
layouts and types, and the required interface. A retained declaration
must occur in the required argument types or their parent chain.
Compare each declaration and unique Linux type against the pinned
owner and its active ABI binding. No local binding is created for an
imported type. The provider must implement the exact safe mutation
prototype with the same empty function contract. Require the exact
selected edge in the compatibility obligation and replay the provider
writes in caller places. The dependency check establishes interface
compatibility. The ordinary state solver separately checks invariants
and transitions. Changing a provider pin can change the selected edge,
proof context and executable while preserving the caller's ImplHash
and local VersionHash.

A single exclusive owner may supply disjoint explicit parent paths to
a Unit operation with one or two I64 literal writes. Resolve each path
through declaration identities and physical layouts. Reject overlaps
including ancestor paths. Each affected parent and the enclosing record
retain their own proof scopes. A final Bool argument can choose between
a returning call and a terminal call to the same interface. Check each
arm independently for argument permutation, moves, loans and writes.
Include guard value and argument paths in the proof context.

A fallible `parent_record` constructor accepts one Bool guard and
returns a Result with a record success value and an I32 error. Bind
complete parent literals to distinct locals in order. A guarded early
return can produce a nonnegative I32 literal. Success moves each local
once into the corresponding prefix position and constructs the remaining
parents and own fields in order. The complete initializer and failure
prefix length determine which portions exist. Check all component
invariants on construction, including each prefix local before it can
be dropped. The constructor evidence records both complete cleanup
order and the reversed initialized prefix for the error path. Complete
subobjects keep their own normal cleanup order. Native lowering uses
lexical local destruction on early return and ordinary value moves on
success. This scope excludes partially built individual parents,
arbitrary calls during initialization, resource effects and unwinding.

### Nested component loans and callable initialization (005, 008, 009, 011, 012, 014, 018)

The Linux x86-64 unified conformance subset now admits nested host-order
I64 components reached through explicit parents and ordinary record
fields. Each hop checks its declaration, selected SysV layout and
position in the containing layout. A retained foreign component must
occur in an exact required argument or in its transitive parent and
field closure. The existing package selection checks still apply.
Factory and destructor providers in this subset are local.

#### Loans and control flow

A projected `record_forward` borrows one exclusive root. The argument
paths identify occurrences, including repeated occurrences of one
declaration. Shared positions form a sorted set of argument indices.
Omitting the set preserves the earlier encoding for exclusive loans.
Shared projections may coincide. If either loan is exclusive, reject
identical paths and either prefix direction. Resolve the mode and type
against every selected callee parameter. The callee may copy a host I64
field between borrowed components. No component moves out of the root.
Resource-bearing and cleanup-bearing values remain outside this loan
profile.

One local loan may merge two projection expressions chosen by the
final Bool parameter. Require both initializers, a fresh immutable
binding, and exactly one whole-argument use in a terminal call. Split
the continuation over the pure projections and recheck each arm.
This makes the binding name immaterial and preserves the branch and
the selected place. Arbitrary continuations and escaping aliases
remain unsupported.

Read each source using the exact value at that step, with distinct
initial symbols for distinct full paths. Assert simultaneous initial
invariants. Prove each affected component and enclosing invariant or
transition at its declared boundary. Preserve reads, writes, guard,
shared positions, provider and layout pins in the proof evidence.
An explicit operation-exit rule permits temporary private inconsistency
only in the absence of an intervening observation. No rule is
automatically weakened.

#### Initialization and cleanup

A guarded constructor can invoke a selected nullary factory for its
first parent. The factory returns an exact complete parent literal and
has an empty function contract. The typed direct reference pins its
implementation, contract and result type. Replay its checked return
value for construction proofs. The native body calls the actual provider.
The call is a dependency and a verification obligation. Rebinding a
different implementation requires updating the caller.

Complete prefix locals may include own record fields after the parents.
An enclosing non-resource owner can supply its own synchronous legacy
cleanup operation. It writes an I64 literal to an own scalar field under
exclusive access and must satisfy the applicable state rules. As required
by [ADR-063](063-structure-cleanup.md), edition 2.5.8.1.1 runs the owner
operation before recursively dropping the parents and fields in layout
order. On guarded failure, reverse the completed prefix and apply each
complete component's own rules. No whole-owner operation runs in that
case. The nested failure form below extends this rule to a component
that returns an explicit error during initialization.

### Explicit record arguments and nested failure (005, 008, 009, 011, 012, 014, 018)

The Linux x86-64 conformance build accepts a by-value move family under
[ADR-046](046-generic-user-functions.md). For example, the declaration
`<T>(item: T) -> T` has the entire body `{ item }`. The checker binds
the sole abstract parameter to the result, checks one consumption and
permits no field selection, arithmetic, copy or destructor on the
abstract value. The body records type and value slot zero. Binder names
remain part of the exact signature. This profile requires a rule-free
function contract. The structural check establishes substitution of
the argument itself. It supplies no arithmetic or general contract proof.

Within a guarded prefix, write a call such as
`let part = pkg::forward::<Record_PIN>(Record_PIN { amount: 1i64 });`,
replacing both occurrences of PIN with the same exact declaration hash.
The qualified interface selects one local implementation under the
exact contract and target. The declaration must resolve through its
selected layout to the same concrete type as the destination slot.
Replay the provider under its own binder and the argument as a complete
literal, recursively checking every component and inherited invariant.
The typed factory records the argument, resolved TypeHash, required
contract and ImplHash. The ordered singleton type argument enters the
call compatibility context and the construction evidence. The native
call retains the explicit substitution. Only concrete callers expose
native symbols. The generic provider stays private. Neither argument nor return
type can supply an omitted specialization.

This is a generic function applied to an existing concrete structure.
[ADR-054](054-structure-operations-and-object-behavior.md#composition-inheritance-and-specialization)
leaves canonical structure template declarations and instantiation rules
open. The current declaration has no ordered binders, template contract
origin or explicit candidate selection. Reject template fields on
`put_structure`. A concrete parent selected by declaration and layout
does not establish template inheritance or template refinement.

A second admitted prefix form calls a closed fallible constructor, for
example `let base = pkg::start(inner)?;`. The first Bool is the inner
guard. The second Bool controls the outer return after all prefix
locals have completed. The provider takes one Bool and returns the
selected record or I32. Replay its checked literal for the success path
only. Preserve its own error value and completed prefix on failure.
Prepend the component path to each inner cleanup step, then append the
enclosing prefix in reverse completion order. Neither incomplete owner
receives its own destructor. The outer guard runs only after success.
When it fails, the now complete inner object receives its normal
destruction sequence as one element of the outer prefix. Native code
calls the selected provider and propagates the error through `?`.

One call site is admitted in a constructor, with no recursive factories,
implicit defaults, escaping loans, cleanup failure or exception unwinding.
The trace tests use separate instrumented copies of the compiler input.
Ordinary artifacts establish return values and successful field contents.

### AST nesting budget (014, 018)

Ordinary logical record values retain the 24-edge implementation limit.
The experimental unified record stored a nested `SemanticAst` message.
The accepted storage amendment replaces that encoding with generated
canonical LLMLang text from the name-preserving AST. Canonical binding IDs
remain in the hash projection. Apply the semantic budget to the validated AST
reconstructed from that text. Count child edges from the AST envelope at
depth zero, including array elements and object members. The 36-edge
budget and the canonical hash projection do not depend on the storage
encoding. Text round trips, signature resolution and row identity checks
belong to the [function wire profile](implementation-073-075-unified-profile.md#55-functions-wire).

The two frontend paths produced equal maximum depths of 27, 28, 32 and
33 on four previously blocked libm bodies. The 36-edge limit leaves
three levels beyond the observed maximum. It is an implementation bound.
The canonical hash projection and its domain stay unchanged. Regression
vectors exercise both identity and Protobuf round trips through depth 36
and rejection at 37. The generic record tests retain the 24/25 boundary.

### Fixed-width complement in the float body projection (018)

In the candidate v1 AST, the node `{"kind":"bitwise_not","operand":E}`
has exactly one expression operand and no other fields. Evaluate `E`
once. For a signed or unsigned integer of width 8, 16, 32 or 64, or the
bit-only word `U128`, complement every bit of its representation. The
result has the original width and signedness. The operation introduces
no checked arithmetic or width conversion.

The float proof IR spells Boolean negation and word complement as `not`.
Projection selects `logical_not` for `Bool` and `bitwise_not` for a typed
fixed-width word. Both nodes reject an operand of the other family.
`Usize`, floats, unresolved literal types and all other operands fail
admission. An explicit XOR against an all-ones literal retains its own
operator and AST identity. The two forms evaluate to the same bits but
have distinct BodyHash values.

The historical proof backend already emits bit-vector complement for
words. This candidate AST increment leaves its rules and all historical
identities unchanged. The production scalar emitter still refuses this
word-operation family. Numeric oracle checks do not authorize deployment.

### Conditional words in bit expressions (018)

A value-position `if` or `match` lowers to a statement and a temporary.
The enclosing expression still reads the temporary. The normalizer
checks every later conditional against the computations that remain
in earlier operands. A completed temporary is stable. A reference to
a local variable may still observe a write by a later branch.

The `value_form_order` pass walks the operands in order and records
whether a subtree introduces a statement and whether it is total and
free of writes. A later conditional can cross a pending name read
only if the subtree is total. It can cross another pending computation
only for the following bitwise case.

- The operation is AND, OR or XOR on words, with a word-valued `if`
  as its immediate right operand.
- Both operands must be total. This permits names, literals, comparisons,
  logical negation, fixed shifts, bitwise operations and nested total
  conditionals. All branches must be statement-free and match arms must
  be unguarded. Type and shift-width checks still apply.
- Calls, conversions, indexing, dynamic shifts, checked arithmetic and
  assignments do not satisfy that restriction.

With `bits = 1` and `flag = true`, the expression below should produce 3.

```text
((bits << 1) | (if flag { 1 } else { 0 })) ^ (if flag { bits = 7; 0 } else { 0 })
```

Moving both conditionals ahead of the shift would produce 15. The
normalizer rejects this case and retains support for chains of pure
conditional masks. It also rejects lifting the right operand of
short-circuit Boolean operations, moving effects before a compound
local read and lifting the assigned value ahead of an element place.
An index conditional can cross a plain base read only if it is total.

### Unsuffixed word literals in the float body projection (018)

For comparisons and checked addition or subtraction, the historical
floating proof frontend uses `Formula::operands` and `Formula::typed` to
resolve a single bare integer from the other operand. The candidate
projection covers that rule when the other operand already has type
`U8`, `U16`, `U32` or `U64`. It validates the literal's canonical decimal
digits against those bounds and emits the same typed integer node as
the explicit suffix. Operand order is unchanged.

Two bare literals cannot establish a word type. A result type alone
cannot supply the missing operand type. An expression or a reference
in the literal position, a noncanonical or overflowing value, or a
different explicitly typed word fails admission. The rule does not
coerce arbitrary values or change the signature of a binding.

## External references (006–007)

Canonical package call record: exact package slot, stable qualified interface name, required InterfaceHash, RequiredContractHash and FunctionSignatureHash. These are semantic inputs. Provider VersionHash, selected import pins, candidate interface revision and selected ImplHash are resolved separately in receipts; they are not fields in the canonical package call. Exact direct calls retain ImplHash and required contract hash and never resolve by name. Internal and intrinsic references are distinct.

For authored paths, split both dot and double-colon separators into nonempty segments (single colon invalid); compare segments with explicit candidate package names and exact qualified interface names supplied by the caller's authorized catalog. A candidate is valid only when the package name is a declared exact native_package slot and a proper segment prefix of the full qualified interface name. Require one unique (slot, interface name) pair, not longest-prefix guessing; zero and multiple matches are errors. No aliases, no implicit latest selection. The helper is a name-resolution primitive, not a replacement for catalog authorization, edition validation or exact package resolution. Existing source dialect may need an adapter for dotted authored names; do not extend historical grammar implicitly.

### Byte vector calls in the bootstrap comparison (009, 012, 018)

The callable-effects comparison can project two ordinary stdlib calls
with `T = U8`. The caller retains the full generic declaration's
FunctionSignatureHash. Resolve the declared stdlib dependency, selected
version, binding set, target, interface and implementation before
building the v2 requirement. The provider must supply the required
contract exactly for this comparison. The historical check starts at
the reachable Rust function and its recorded call obligations. It
independently reconstructs the same requirement from each selected
provider.

The version 1 `package_call` node keeps its existing `reference`,
`signature` and ordered `arguments`. The scalar signature remains
unchanged. The specialized signature requires all four fields
`type_arguments`, `parameters`, `argument_roles` and `result`. The first
field is the one-element list `["u8"]`. The only supported declarations
and their remaining fields are as follows.

| Qualified interface and exact declaration | Ordered parameters | Ordered argument roles | Result |
| --- | --- | --- | --- |
| `stdlib.to_vec` — `<T>(value: CloneSequence<T>) -> Vector<T>` | `Sequence<U8>` | `shared` | `Vector<U8>` |
| `stdlib.extend_from_slice` — `<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit` | `&mut Vector<U8>`, `Sequence<U8>` | `exclusive`, `shared` | `Unit` |

A shared input may be a lexical binding or a complete byte string.
The first call clones the full shared input into an owned vector.
The second borrows a mutable owned binding exclusively and reads the
other input through a shared borrow. Every append and its position in
the statement sequence contribute to BodyHash, including repeated
uses of the same interface.

The `byte_string` expression carries mandatory `length` (an unsigned
64-bit byte count) and `bytes` (an ordered list of U8 values). The
count must equal the list length. The node fixes the element type to
U8 even for an empty list. Only a shared byte input of the specialized
calls above or the borrowed direct calls below can consume it. For example, `b"\0\xff"` and `&b"\x00\xff"[..]`
both yield `{"kind":"byte_string","length":2,"bytes":[0,255]}`.
Decode ordinary escapes and raw byte strings according to the source
grammar. Preserve embedded and trailing zeroes without text conversion,
normalization or an implicit terminator. The ordinary array literal
still requires at least one element.

The historical local annotation `Vec<u8>` is accepted only on the
clone initializer. An indexed byte read requires a Usize index and
the active local bound directly to the clone. Replacing that binding
is outside this comparison. The profile matcher checks its bound before
the read and preserves both the input and comparison cursors.

Other elements, partial slices and implicit conversions remain outside
this comparison. Both unified package admission and scalar lowering
reject these specialized calls. Verification of the generic providers,
allocator and runtime remains separate.

### Borrowed direct calls in the bootstrap comparison (009, 012, 018)

The comparison resolves a direct pin in the caller's own package.
Validate the exact ImplHash, required function contract, stored
declaration and body. Require a portable synchronous implementation
with the same provided contract. The direct path has no interface or
binding selection. Follow direct requirements from the emitted entry
point and check the stored obligations touching each compared caller.
A set of obligations can coalesce repeated calls. Check their number,
order, operands and control flow against the emitted function as well.

The v1 `direct_call` keeps its `reference` with `impl_hash` and
`required_contract_hash`, its `signature` and its ordered `arguments`.
Scalar signatures retain the original two fields. A borrowed signature
requires `parameters`, `argument_roles` and `result`. Its complete set
of supported combinations uses the following body type spellings.

| Parameters in order | Argument roles in order | Result |
| --- | --- | --- |
| `Sequence<U8>`, `Sequence<U8>` | `shared`, `shared` | `bool` or owned `Vector<U8>` |
| `Sequence<U8>`, `usize`, `Sequence<U8>` | `shared`, `value`, `shared` | `usize` |
| `Sequence<U8>`, `usize` | `shared`, `value` | `u8` |

A shared parameter always carries its role, including a shared slice
binding passed directly. The reader accepts complete shared views.
A vector requires an explicit `&owner[..]` over a live local initialized
by the byte clone or an owned direct result. Reject replacement of that
local. A complete byte string retains its length and bytes. The computed
operator token `&[op][..]` uses the existing one-element `array_literal`
over a U8 binding. Keep the read of that binding in the argument.
The offset is a Usize binding or an in-range literal. A tail integer
without a suffix may inherit the U8 result type in the comparison.

The quoted-token check uses `compare` with `equal` or `not_equal`
between a bounded shared U8 `range_slice` on the left and a shared
U8 binding on the right. Compare lengths and ordered bytes. Preserve
the short-circuit guards before subtraction, indexing and slicing.
In the counted scanner bodies, a conditional initializer can choose
between two complete immutable U8 literal views. Each source arm contains
one view as its tail expression. The existing `if` and `temp_let` nodes
bind the same `Sequence<U8>` temporary, keeping each arm's exact bytes
and length. The local reads that temporary within its loop iteration,
before the scanner reads it through its shared parameter. The result
slice remains exclusive. An unsuffixed literal index on its write adopts
Usize. Preserve the ordered writes, including writes before a later scan
fails. The counted loop measure and call reference keep their existing
encodings.

Borrowed direct calls and literal view joins remain outside unified
publication and scalar lowering. The whole guarded-range fragment admits a
shared byte literal comparison after a bounds check on the same input. A
bounded window requires `start <= end <= len`. An open suffix requires
`start <= len`; an empty suffix at `start == len` is valid. These are
exclusive-ended slices with the existing range node. The publication
check rejects unguarded comparisons and preserves short-circuit order.
The bounded guard may compare directly to a complete byte literal.
Its versioned named text retains the buffer and both bound names and
reconstructs the exact literal, its byte length and the ordered guards.
When the bounds come from a field table, the caller still has to prove
that the table entries enclose a window of that same buffer.
The bootstrap decimal comparison keeps the digit guards, U64 checked
multiply and add, and the I32 maximum check in their original order.
Existing `word_cast` nodes zero-extend the U8 digit into U64 and keep the
low eight bits when writing U8. The U64 `word_shift` uses a logical right
shift with an unsuffixed constant count below 64. Output stores keep
the big-endian byte order and follow all rejection guards. The array
comparison folds only the historical `[0 as Usize; 8]` and
`[0 as Usize; 14]` spellings to `array_literal` with typed Usize
zero elements. The converted initializer is a pure constant. Other
repeat operand rules and production admission are unchanged.

The linked compiler reader also compares the direct call to the
historical length-field implementation `d74cc35d`. It requires the
exact implementation and contract, preserves the ordered
`[Sequence<U8>, usize]` inputs with `[shared, value]` roles, and
returns `usize`. The admitted field reader projects the entire source,
including the fixed USize shifts. Its first guard establishes that four
bytes are available and the ordered little-endian result fits U32. The
second guard bounds the payload by the remaining length. The error
sentinel is one past the byte-sequence length in the supported native
representation. The framing header reader uses the existing
word nodes on U64. It widens each input byte, applies constant left
shifts below 64, and combines the fields with bitwise OR in source
order. The guards on header size and on both decoded lengths remain
ahead of the packed return. Its unsuffixed zero return is typed U64.

The framing byte comparator selects the lesser of two resolved Usize
lengths through the existing `if` and `temp_let` nodes. The condition
is the ordered less-than test and each arm reads its corresponding
length binding. The counted loop uses that selected bound. It compares
bytes from left and right in source order before checking the final
lengths. Bare signed literals in I32 return positions retain their
exact I32 value when it fits. An unguarded U8 statement match carries
ordered inclusive byte intervals for each arm. A byte literal is an
interval with equal endpoints. A wildcard or complete U8 coverage is
required. The first matching arm executes and alternatives in one arm
share the same block. Endpoints, arm order, and the original scrutinee
are part of the canonical projection. The scalar lowering partitions
the finite domain for a bound U8 value before running the selected
branch. A standalone scalar dispatch with byte return literals also
supports named text restore. Indexed scrutinees in production need
separate bounds verification. An unguarded U8 match in value position
supports Boolean literal arms with the existing typed join. It
retains the scrutinee and the same ordered interval patterns, requires
total coverage, and binds the selected Boolean once. For the exact
bootstrap token scanner, the bounds on both reads and the shared
comparison window justify the native lowering. The versioned text
replay preserves the names of its cursors and the Boolean binding.

The guarded bootstrap source projector uses a closed tuple-match
form. It compares an immutable shared byte slice with one byte-string
pattern. A wildcard and the selected arm's failed metadata checks
each return before the two immutable bindings are introduced. The
typed projection emits those checks in source order, followed by the
shared literal slice and Boolean bindings. The tuple does not escape.
The source-text renderer retains both binding names and the original
match syntax. The two transducer windows are bounded by equality with
the checked input literal. Argument order and the exact vector
requirements are retained in the projection. The dispatcher uses the
same checked eight-field scanner as the row projector, then passes
the two views and three shared parameters to the selected exact
projector binding.

The source compiler's three-signature rewrite selects an immutable
header view through ordered byte-string comparisons. An unmatched
signature returns before joining the header. The proof re-derives the
complete shape before admitting the early-return arm of that join and
the shared scan windows. It uses the actual length for an arbitrary
borrowed sequence, and both seven-element tables have the same layout.
Each matching token has positive width and fits the remaining bytes.
The archived spellings inside string literals retain their exact bytes.

The named generic vector push reserves one slot before consuming its
by-value argument into the exclusive vector. The logical projection
records the type binder, destination and consumed argument. The
existing move-to-tail proof checks reservation and push against the
exact intrinsics, including preservation of the prefix. The native
operation uses the same generic signature and does not clone the value.


The original bootstrap operand guard admits the closed
`(ByteSlice, &mut [U8]) -> Bool` shape with a shared input and
exclusive output loan. The guard checks for length four before
entering its two counted loops. Each continuing iteration writes
its current slot exactly once and advances the same counter.
The loops partition slots 0 through 3. The scanner receives only
shared input and a token, so the destination is unavailable to it.
The eleven direct sites carry the same exact checked scanner pin
and empty requirement. Named text retains those references and the
body's authored names. The compiler records the resolved obligation
when it lowers the call.

The historical guarded byte index compares the conversion after the
negative-offset guard. An immediately preceding same-block `if` tests
the same immutable I32 binding against `0_i32` and returns `-1_i32`
on the negative path. Every offset reaching the cast fits Usize. The
existing proof-mode integer conversion preserves that exact offset.
The length check remains before the byte read. The indexed U8 result
converts exactly to I32 without sign extension. These rules apply to
the linked comparison. They add no word or pattern encodings.

In the linked prefix rewrite, an immutable local keeps the full
byte literal as a shared U8 sequence. The omitted start of the bounded
shared prefix view means Usize zero. The prefix-length guard remains
before the slice comparison. The suffix gives the exact width binding
as the start and retains the open end. The byte-vector append accepts
this shared suffix beside its mutable owned vector receiver. The
clone and append signatures, ordered operand sequence, and early
empty-vector return remain part of the comparison. The Linux x86-64 admission path accepts this one closed caller after
checking its entire typed AST, implicit U8 arguments, empty provided
contract and both exact generic provider requirements. Native lowering
uses the selected implementations and requires their ordered sequence
proofs. Other specialized-call and borrowed-range shapes still require
their own admission and lowering.

The straight-line byte concatenation form accepts two shared
`ByteSlice` parameters and returns one owned `ByteVec`. The clone
initializer creates one fresh mutable local. Each statement after
the initializer calls the exact append provider on that local in
source order. The final expression moves the local into the result.
Shared operands in either call are a parameter, a byte literal or
its whole shared view. The local cannot appear as a shared operand.
The optional clone annotation is `ByteVec` or the existing historical
`Vec<u8>` spelling. The typed projection uses the same package call,
binding and byte literal nodes as the prefix rewrite. The canonical
text retains local names, and carries the exact declaration signature
and two package requirements in the existing named-text fields.
Admission checks Linux x86-64 scope and the empty caller contract.
The dependency verifier checks the selected providers' ordered
sequence proofs at their exact pins before native lowering.

The generic providers store formatted named text. The logical
`generic_vector_extend` node binds type slot 0 to the exclusive
`MutVector<T>` in argument slot 0 and shared `CloneSequence<T>` in
argument slot 1. Its closed operation reserves the full suffix and
pushes one clone of each visited element in order. The
`generic_vector_clone` node binds the shared input in argument slot 0,
reserves a fresh allocation, clones each element once, pushes it and
moves out the owned `Vector<T>`. Its failure edge pins the exact
`builtin.trap` package requirement in the logical body and the named
text companion. The target-specific proof uses the registration
of the selected Linux trap as an explicit assumption. Neither node
admits arbitrary generic loops or arbitrary foreign clone behavior.

The guarded framing header reader projects a shared byte slice to a
packed U64. The exact 40-byte test dominates the eight constant
indices. U8-to-U64 word casts, little-endian shifts and bitwise OR
retain the existing canonical nodes. The original zero and upper
size checks precede the final pack. Its named text round trip uses
the same guarded-reader admission for the empty provided contract.

The checked decimal record composition uses existing typed
`interface_call` nodes with the exact constructor and suffix writer
implementations. The named body keeps the qualified LLMLang calls.
The v1 named reference entries retain the resolved implementation,
required contract, ordered body types and exact record TypeHash using
the existing reference and type fields. Authoring and replay check
both selected Linux bindings and the common layout. The inner call
returns the record by value. The outer call passes that record by
value and reborrows the existing exclusive destination. Both original
provider proofs and the existing call refinements apply.

## SIMD and register assembly family (005)

The fixed-width SIMD and register assembly surface of [ADR-049](049-simd-through-builtin.md) projects into the canonical AST as one closed family. The vector type surface admits exactly `Vector<U8,16>`, `Vector<I16,8>` and `Vector<I32,4>` (wire spelling without spaces between the type arguments; the single-payload `Vector<U8>` owner spelling stays a distinct surface), and the `ReadBlock<T,N>`/`WriteBlock<T,N>` parameter surfaces are the shared and exclusive borrow roles over the matching `[T; N]` array — the roles ride the operation nodes, not the type. The expression nodes are: the block operations `simd_load` (copies one shared array block into a vector), `simd_add_sat` (byte and word shapes only), `simd_store` (writes one whole block through its exclusive destination and returns no data), the conversions `vector_from_array`/`vector_to_array`, the `cpu_supports` query over the seven case-sensitive feature literals, and the register insertions `asm_xmm_u64` (`pxor`, `extrq`), `asm_xmm_v128` (`paddb`, `paddusb`, `pshufb`, `paddw`, `paddsw`, `paddd`, `pmulld`, `unpcklpd`, `unpckhpd`, `addpd`, `haddpd` — the template selects the vector shape) and `asm_reg_u32` (`crc32`). Every node keeps its literal template or feature in identity; operand order is identity; typed operands must match the template's or surface's shape and everything outside the closed lists — instructions, shapes, lengths, generic vectors, non-literal arguments — fails closed. Platform premises (the SSE2 baseline, the feature guards for `EXTRQ`, `PSHUFB`, `PMULLD`, `CRC32` and `HADDPD`) stay in the verification context exactly like the primitive-call precedent and never enter the node.

```mermaid
flowchart LR
    subgraph source["Source dialect (SIMD edition)"]
        B["libm::simd_load / simd_add_sat / simd_store<br/>(closed spelling list)"]
        A["asm_xmm_u64 / asm_xmm_v128 / asm_reg_u32<br/>cpu_supports / vector_from_array / vector_to_array"]
    end
    subgraph ast["Canonical AST nodes (typed, closed lists)"]
        V["BodyType::Vector<br/>U8,16 | I16,8 | I32,4"]
        S["simd_load / simd_add_sat / simd_store<br/>borrow role rides the node kind"]
        C["vector_from_array / vector_to_array<br/>cpu_supports (literal feature)"]
        R["asm_xmm_u64 / asm_xmm_v128 / asm_reg_u32<br/>(literal template in identity)"]
    end
    P["Platform premises:<br/>feature guards, SSE2 baseline<br/>stays in the verification context"]
    B --> S
    A --> C
    A --> R
    V --> S
    V --> R
    S -.->|outside identity| P
    R -.->|outside identity| P
```

The callable-source adapter (server/callable_source.rs) admits the SIMD edition beside the callable-effects one, projects the closed call forms above, and keeps the callable-boundary forms (awaits, callback calls, closures, direct pins, the trap boundary) callable-effects-only. The independent float oracle has no SIMD models in this increment: the nodes fail closed under their wire spellings, and SIMD verification stays outside the 018 fragment.

### Scalar splats in the callable projection

For `vector_from_array([value; N])`, the callable reader can expand a
resolved immutable integer binding into an array of identical binding
references. Only the three existing lane shapes qualify. The reader
checks the shape before allocating the element list. No operation can
intervene between the copies, and reading the scalar has no side effects.
The result has the same BodyHash as the explicit list of lanes.

The reader keeps the ordinary repeat expression restricted to literals.
It rejects calls, indexing, mutable bindings, and computed counts in
this splat form. Duplicating a computation could change its effects or
the number of times it runs.

## Generic type variables (005)

Owner decision, 2026-12-12: the canonical body of a generic function canonicalizes exactly once — the body hash covers the non-specialized body, and specialization is production admission (ImplHash of the specialized implementation), outside this increment's boundary. The canonical AST therefore admits the function's type variables as a body-surface type: `BodyType::TypeVar { name }`, with the `name` holding the **canonical spelling of the variable's declaration position** — the first declared type parameter canonicalizes to `T`, the second to `U`, and so on through the canonical sequence `T U V W X Y Z` (seven spellings; more declared variables fail closed). The spellings collide with no admitted body-surface name.

**Identity.** The authored variable name is bound to its declaration position at the resolved signature boundary and never reaches the canonical body — the same outside-identity treatment as a bound local's source spelling (010). Renaming the declared variables (`<T>` → `<Q>`) preserves BodyHash; swapping the declaration order and the uses together preserves BodyHash; a use that does not follow the swap binds another position and changes the hash. The declaration position and the arity the uses bind to are identity; the name is not. The signature text (and FunctionSignatureHash) keeps its exact authored spellings unchanged.

**Wire form.** The wire spelling of a variable is its canonical sequence name — exactly like the generic package signature spellings. The wire decode resolves bare names against the canonical sequence and rejects every other bare name, so a stored body cannot carry a noncanonical spelling; `ScalarBody::validate` walks the whole type surface (parameters, result, and every type-carrying node in the statement tree) and fails closed on a noncanonical spelling as the admission backstop over constructed bodies. Historical encodings stay byte-identical: no wire field changes, and no historical body carries a variable spelling.

**Admitted surfaces** — a type variable is admitted wherever a payload type is, by the real generic package signatures:

| Surface | Admitted | Real stdlib shapes |
|---|---|---|
| parameters, results, let bindings | yes | `value: T`, `Result<T, E>`, `Option<T>` |
| sum payloads (recursive) | yes | `Option<T>`, `Result<T, E>`, `Option<Usize>` |
| sequence elements (shared and exclusive) | yes | `Sequence<T>`, `MutSequence<T>` |
| iterator elements (owning and borrowed) | yes | `Iterator<T>`, `Iterator<Shared<T>>`, `Iterator<Exclusive<T>>` |
| callable input/result payloads | yes | `Callable<T, Option<U>>` |
| array elements | no — fail closed | an array's element list is concrete |
| owner elements (`Allocation<T>`, `Vector<T>`) | no — fail closed | the byte-only owner rule stands |
| SIMD vector shapes | no — fail closed | the closed shape set of ADR-049 stands |
| shared callable inputs (`Callable<Shared<T>, …>`) | no — fail closed | the fragment yields owned values, not element borrows |
| compound iterator elements (`Iterator<Sequence<T>>`) | no — fail closed | the fragment yields owned values |

**Admission.** The adapter resolves each generic annotation against the enclosing signature's declared `type_parameters` (in declaration order): a declared spelling binds to its canonical spelling, an undeclared bare name fails closed with its own diagnostic, and a declaration position beyond the canonical sequence fails closed with the arity diagnostic. Generic annotations without declared parameters fail closed.

**Specialization boundary.** Nodes whose semantics need a concrete type fail closed on a type variable: checked arithmetic, comparisons, conversions, word operations, float operations and every SIMD node type their operands and reject a variable payload with their existing diagnostics. The evaluation fixtures instantiate the variables monomorphically at run time — the estimator evaluates the non-specialized body over concrete fixture values — and the BodyHash is always computed on the non-specialized body. Production admission of calls to generic callees remains closed. The U018 comparison below handles two concrete calls in a caller without creating a specialized implementation.

```mermaid
flowchart LR
    subgraph sig["Resolved signature boundary"]
        D["declared type_parameters<br/><T, E> (declaration order)"]
    end
    subgraph auth["Authored body annotations"]
        A["Result&lt;T, E&gt; · Option&lt;Alpha&gt; · Iterator&lt;Shared&lt;T&gt;&gt;"]
    end
    subgraph canon["Canonical body (one canonicalization)"]
        V["BodyType::TypeVar<br/>wire spelling = canonical<br/>sequence name of the position"]
        S["admitted surfaces:<br/>params / results / lets / sum payloads /<br/>sequence + iterator elements / callable payloads"]
        F["fail-closed surfaces:<br/>array + owner elements, SIMD shapes,<br/>shared callable inputs, compound elements"]
    end
    H["BodyHash<br/>over the non-specialized body;<br/>names outside identity,<br/>positions in identity"]
    E["Monomorphic instantiation<br/>at fixture run time only"]
    D -->|binds authored spelling<br/>to its position| A
    A --> V
    V --> S
    V -.->|outside this increment| F
    S --> H
    V -.->|specialization| E
```

The callable-source adapter projects the generic shapes its operation surface admits: the real generic stdlib bodies `ok` (`Result<T, E>` → `Option<T>`), the `and_then` callable surface (`Callable<T, Option<U>>`), `is_empty` (`Sequence<T>`), and a generic one-shot `from_fn` cursor over a captured element. The real bodies that need the match-statement fragment, for-over-iterator traversals, reference spellings, or the unadmitted operations (`option::take`, `slice::split_first_mut`, `vector::push`, `value::clone`) fail closed on those grounds — unchanged from the monomorphic rules. The float-equivalence classifier records the same boundary: generic rows stay outside the float channel, and their projection evidence is the callable-source fragment's own fixtures.



## Audit of existing primitives (003)

These observations describe the initial audit before typed AST and
publication integration. The current [unified profile](implementation-073-075-unified-profile.md)
requires a validated AST before deriving BodyHash, structured Protobuf
storage and a typed manifest checked against the admitted graph.
The [implementation plan](../../plan-adr.md) tracks remaining coverage.

- unified_imports.rs: exact composite keys, published pins, strict round-trip and linkage matrix implemented; reachability is caller-supplied; migration takes caller-supplied evidence. No production authorization or resolution.
- record.rs/spg.proto: separate canonical flat codec; re-encoding rejects unknown/duplicate fields. Historical wire unchanged.
- semantic_identity.rs: domain separated hashes and collision checks exist, but body_hash accepts arbitrary JSON objects/arrays and FunctionIndex assumes admitted visible rows. Do not use for production admission before strict AST validation.
- selected_manifest.rs: deterministic collections and pin exclusion exist; Value fields allow arbitrary nested payloads, and membership is not verified.
- Tests must run on actual HEAD; existing source tests are not proof of success. Full production coverage, type admission, strict codec and historical regression are outstanding.

## Implementation ordering and gates

001–003 baseline/audit and CI; 004–006 specification and frontend/reference mapping; 007 path resolution; 008 typed AST; 009 conversion using existing frontend; 010 lexical binding normalization. Later 011–018 complete semantic coverage and vectors, 019–039 publication/profile and graph integration, 040–055 dependency/ABI resolution, 056–090 publication and verification gate, 091–106 index/MCP, 107–128 migration/bootstrap, 129–147 integration, audit and review. A partial subset must not be enabled as a production wire profile. Completion requires each original acceptance criterion in the root plan; no new accepted language semantics are introduced here.
