# Canonical semantic AST

This working specification defines the typed, ordered tree used to compute
`BodyHash`. The accepted decisions on [body identity](../adr/074-bodyhash-and-duplicate-discovery.md),
[imports](../adr/073-unified-imports-and-foreign-calling-conventions.md) and
[binding versions](../adr/075-content-addressed-binding-versions.md) govern the
projection. Preserve [exact implementation pins](../adr/020-immutable-objects-and-implhash-calls.md),
[target scopes](../adr/050-function-target-scopes.md) and
[dependency versions](../adr/061-exact-package-dependency-versions.md) in their
respective roles. Historical profiles keep their original rules.

Resolve the named body first. Render its canonical text for the
[FUNCTIONS record](unified-spg-profile.md#55-functions-wire) and derive the
semantic projection from the same resolved input. The AST wire encodings
below describe the semantic hash input. The Protobuf record stores the
versioned canonical text from which the reader reconstructs the tree.

- [Canonical representation](#canonical-representation) defines the coverage
  contract, binding order, types and control flow.
- [Sequences, loops and indexed access](#sequences-loops-and-indexed-access)
  covers mutation, traversal, iterator construction and rejection rules.
- [External references](#external-references) distinguishes package requirements
  from pinned calls and records how to resolve them.
- [SIMD and register assembly](#simd-and-register-assembly-family) and
  [generic type variables](#generic-type-variables) have separate typing rules.
- [Frontend integration](#frontend-integration) maps the rules to the source readers.

The [implementation plan](../../plan-adr.md) tracks coverage. Experimental
subsets remain subject to the [profile acceptance gates](unified-spg-profile.md#10-acceptance-gates).
Admission of a node by a source adapter alone grants no production approval.

## Canonical representation

Preserve the order of statements and expressions, exact types and resolved
bindings in a closed, versioned AST. Reject any node the schema cannot
represent and validate. An opaque JSON fallback or a projection that drops
an unsupported operation would lose semantic information. The table gives
the required coverage across all adapters. Each adapter can currently
admit a narrower subset.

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

Only the semantic projection removes binding spellings. Render the resolved
named AST before discarding spellings. The exact versioned UTF-8 rendering
enters `ImplHash` alongside `BodyHash`. A consistent local rename preserves
`BodyHash` and changes `ImplHash`, even when only a declaration changes.
Rewriting a direct pin changes the semantic projection itself.

Keep branch bodies and operands in order. Do not infer equivalence or
reorder expressions. Validate types against the edition registry and exact
type pins. Binding normalization leaves historical `FunctionSignatureHash`
rules intact.

### Binding identifiers

The [scalar AST](../src/library/canonical_ast.rs) uses two independent
`u32` counters per function. Normalization and validation follow the same
traversal. Reject an exhausted range or an ID that differs from the one
expected at that binding.

* Source bindings use IDs from zero through `2^31 - 1`. Allocate function
  parameters in signature order, then locals, pattern bindings and closure
  parameters in traversal order. Resolve each `let` initializer before
  allocating the local. Look up names from the innermost scope outwards.
  Leaving a scope removes its bindings without resetting the counter.
  Resolve captures before the closure parameters. Each capture keeps its
  outer ID and mode. The callable source projection lists inferred
  captures once each, in lexical order of first use. Explicit capture
  lists retain their declared order.
* Compiler temporaries start at `2^31`. For a value-position `if` or
  `match`, normalize the condition or scrutinee first. Allocate the join
  ID before visiting the branches. Each branch that reaches the join
  binds that same temporary. A guarded `match` also allocates a scrutinee
  temporary after any join ID. A false guard repeats the remaining arms
  verbatim, including their IDs. Validate those arms once in their original
  positions and reject a differing copy.

### Reconstruction of named bodies

A raw [`primitive_call`](unified-spg-profile.md#511-the-primitive-call-family)
requires the [operator-authorized provider](../adr/034-built-in-function-prefix.md)
as the owning package. Recompute the reference from the
[local registration](../src/library/primitive.rs) and check the provided
contract. The [named wrapper table](../src/library/named_function_text.rs)
includes syscall, trap and errno wrappers as well as hosted task, thread
and atomic operations. Store each wrapper's exact tail and primitive
reference. Use the [hosted encoding](#hosted-operations-and-local-workers)
for hosted operations. Check the full tail and registered signature
on restore. Rebuild the named row from validated input before computing
`ImplHash`.

The [whole-block SIMD store](../src/library/named_function_text/unit_store.rs)
writes its canonical assignment
with the exact signature. Restore checks the matching exclusive
`WriteBlock` and by-value `Vector` parameters, the destination and
value order, and the `Unit` result. The named text reconstructs the
same semantic `simd_store` node used by verification. Exact row identity also requires the named text.

The named framing scanner forms retain the exact length guard,
byte traversal and short-circuit predicate. The reader checks the
parameter names and types and reconstructs the same counted loop, including
its bound and progress measure. The framing verifier still checks the
reconstructed body.

Guarded byte range text preserves explicit `USize` declarations for
slice lengths and accepts grouping parentheses around the shared
window and its bounds. For the inline literal form, the writer renders
the canonical comparison from the checked window and exact literal.
Both routes reconstruct the ordered bounds checks before the slice
comparison.

### Scalar constant references

In ordinary synchronous scalar functions, resolve
[`constant::pkg::Value`](../RFC.md#authoring-and-exact-references) against
the candidate package and directly imported native packages with a selected
version. The provider must own the declaration and select it in that version.
Canonical text uses `Constant_<hash>`. A lexical binding with that spelling
takes precedence for a bare identifier. Reject a qualified reference if
canonical printing would capture it.

The typed expression stores `kind` equal to `constant`, the exact
`reference.constant_hash` and the scalar tag in `ty`. It accepts Boolean and
fixed-width integer literals from 8 to 64 bits. The hash includes the qualified
name and declaration, so two constants with the same value retain different
identities. Resolve the pin as a graph edge and compare its type with the
declaration. Reject a missing, stale or conflicting reference on replay.
After checking identity and the declaration, proof and native lowering use
the same literal value. The stored expression keeps its pin.

### Closed nominal enum literals and matches

For [ADR-066](../adr/066-closed-enums.md), the Linux x86-64 conformance path in
`2.5.8.1.1` admits copyable declarations with Boolean or fixed-width
integer payloads. The [`nominal_enum` projection](../src/library/named_function_text/nominal.rs)
pins the declaration by ConstantHash. Constructor arguments retain their
order. Check a signed magnitude before narrowing. An integer literal must
carry the exact payload or match result type, including signedness and
width. Preserve that type in the AST even for zero.

An exhaustive match records the parameter slot and ordered arms. Payload
bindings identify a field in the current arm or an enclosing arm by depth
and field. A guarded arm requires a Boolean payload and does not exhaust
its variant. The [verifier](../src/server/structural_result/nominal.rs)
reuses the same choice and fields when an input is matched again. Scalar
result branches keep their typed literals. Constructor contracts can
constrain visible scalar inputs but cannot inspect an enum result.
[Local checks](../build/server/tests/unified_nominal_enum.py) cover exact
declarations and signed limits. [Linked checks](../build/server/tests/unified_enum_package.py)
cover nested matches, forwarded parameters and changes to public clauses.

For a package call, retain the caller's interface and required contract.
The selected provider must implement an exhaustive match with the same
prototype and exact enum declarations. Changes to `requires` and
`ensures` may mention visible scalar inputs. Only `ensures` may mention
the scalar result. [Verification and commit](../src/server/dependency_upgrade.rs)
prove that the required precondition implies the new precondition and,
on those inputs, the new guarantees imply the required guarantees.
The provider proof separately checks its body over every tag and payload
and its provided contract against the selected public contract.
[Build selection](../src/server/dependency_upgrade/selected.rs) checks
both proofs against the resolved binding. An unused prototype alone
cannot justify changing a public contract for a retained declaration.

### Hosted operations and local workers

The Linux x86-64 conformance profile uses two distinct version 1 bodies.
Both retain the ordered parameter types and the declared result.

* A `hosted_primitive` belongs to a named `builtin` wrapper. Its sole
  statement returns a `primitive_call` with the exact registration, result
  and an `arguments` array of binding references in parameter order,
  including for arity zero or one. The [registry](../src/library/primitive.rs)
  pairs each signature with its [operation model](../src/library/hosted_contracts.json).
  The reference uses the atomic or host-thread schema, the operation
  name and that pair. Check the provided contract and reconstruct the
  complete wrapper on read.
* A [`hosted_execution`](../src/library/canonical_ast/hosted.rs) contains
  a mode, ordered statements and a `providers` array. Collect one
  `package_call` per distinct referenced operation in increasing qualified
  name order. Require the `builtin` slot and the interface, signature and
  contract pins. Each call site retains its own operation, arguments and
  result. Repetition and order of calls affect the body even when the
  provider list stays fixed.

| Mode | Callable surface | Preserved decisions |
|---|---|---|
| `task` | Asynchronous `I64`, optionally a cancellation reference, an owned record or both in that order | A completion view is obtained by matching the option. Absence takes the recorded early return. Keep each guard, negation, cancellation, yield and wait in evaluation order. An owned worker can only use yield and cancellation operations. |
| `driver` | Synchronous `I64` or `ExitStatus` with no parameters, or `I64` with one owned record | Create cancellation tokens, construct cold computations, transfer them to the pair runner and distinguish unavailable, matched and mismatched results. Match the first and second outcome in order, including absence. |
| `scope` | Synchronous `() -> I64` | Create atomic cells and execute scoped entry and parent blocks. Keep the entry result and the thread start error alternative separate. |

Evaluate each initializer before introducing its immutable binding.
Number active bindings from zero with parameters first. Preserve the
outer environment on entry to each scoped closure and restore it on
exit. The zero-argument entry may load an `I64` with relaxed, acquire
or sequentially consistent order. The parent may store with relaxed,
release or sequentially consistent order. Preserve each order, cell
borrow and the expression tree of the entry result. The separate
[concurrency checker](../src/server/concurrency_verification.rs)
requires its own admitted event and result projection.

Creating a `cold` computation records a qualified local worker and
its ordered captures. It does not execute the worker. A shared borrow
retains its binding. A move consumes the binding once. Reject an
unconsumed computation at a block exit or across an outcome branch.
An `await` must agree with the registered asynchronous signature.
Reconstruct the source from the typed nodes and reproject it, comparing
the entire tree. Independently replay the name-preserving text with
the exact reference sequence. Resolve the local worker in the owning
package before combining provider tables. At selection check the
free asynchronous interface, captured parameter types, selected body
and any frame release required for the transferred record. An imported
declaration cannot supply the local worker.

For a [completion obligation](../src/server/completion.rs), require
result-only postconditions and the exact boundaries of the driver and
its selected workers. Compute possible normal results with peer progress
between observations. Readiness alone supplies no peer result. The
[runtime projection](../src/server/completion_protocol.rs) checks
specific source and protocol dependencies. The scheduler, mutex,
polling and destruction assumptions remain explicit. This scope gives
no general liveness guarantee or proof of native code. The
[integration test](../build/server/tests/unified_hosted_e2e.py)
exercises the pair and scoped paths, including rejected variants.

### Flat record construction with invariants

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
layout on admission. For the [ADR-026](../adr/026-structure-contracts-and-invariant-verification.md)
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
word cast, cleanup or resource can enter the static value. Require
copyable declarations and the exact layout for the initializer target.
Nested constructors, structure invariants and nonempty function
contracts require Linux x86-64.
For macOS ARM64, [admit a closed flat literal](../src/server/structural_result.rs)
only with an empty function contract and no structure contract.
[Check every slot](../src/server/dependency_upgrade/lifecycle.rs) on
every selected target before publication.

On Linux x86-64, the function contract may be empty. A fixed integer
return also supports identical provided and required pins for one
unconditional `ensures` rule, exactly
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
See [signed and nested recovery](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/reports/static-typed-paths.md) and
[function-owned child and result rechecks](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/reports/static-typed-replay.md).
The checked lower bound uses the exact component query. A closed
result uses a separate valuation of the whole typed equation. Rebuild
each query and check the matching witness before crediting a replay.
The [declaration-level SAT checks](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/reports/static-state-models.md)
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
initializer call. See the [diamond replay](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/reports/static-helper-dag.md).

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

### Flat record mutation with static contracts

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
Apply [ADR-026](../adr/026-structure-contracts-and-invariant-verification.md)
to each input's entry state. A slot has its own logical fields even when
two parameters refer to the same declaration. Save scalar locals at the
point of the read. For each write check that argument's write invariants
and transitions against its immediately preceding and following states.
At operation exit check each written argument against its original and
final states. An unchanged shared input supplies entry facts. Record the
slot, declaration, type, layout, contract and rule in the proof evidence.

For [typed record paths](../adr/054-structure-operations-and-object-behavior.md),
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

### Selected parent records and mutation calls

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

In the 2.5.8.1.1 edition retained by
[ADR-054](../adr/054-structure-operations-and-object-behavior.md),
a terminal dot call on a whole data record parameter uses a distinct
`method_call` expression. Keep the canonical dot spelling. Preserve the
receiver binding and its owned, shared or exclusive role, the exact
implementation and required contract, the signature of the explicit
arguments and result, and the ordered argument bindings. The named
record reference retains the full physical signature including the
receiver. Select the local operation from the receiver declaration and
method name. Require the selected Linux x86-64 revision and an exact
first `self` parameter with the same passing mode. Each caller parameter
occurs once. The explicit arguments are whole values. Native lowering
places the receiver first and uses the same checked slot map, state
obligations and public result substitution as a qualified call.
Implicit changes of receiver mode, nested receiver places, cleanup
operations and bound methods are outside this unified call profile.
The future adopting edition of ADR-054 uses ordinary calls only.

[ADR-063](../adr/063-structure-cleanup.md) preserves complete-owner cleanup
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

### Imported records, conditional moves and partial construction

The unified Linux x86-64 conformance path now admits a second
`record_forward` reference form. A package call carries the native slot,
qualified interface, required interface and contract hashes, signature
hash and ordered record type hashes. The named wire uses the existing
package reference and record tags. Local direct references keep their
existing encoding. The package call does not capture the selected
implementation in its body.

An importing workspace retains exact declarations, their contracts,
layouts and types. Compare each declaration and unique Linux type
against the pinned owner and its active ABI binding. No local binding
is created for an imported type. A selected local operation may reach
the type alone, for example by returning a record literal. This requires
no provider function. An unused declaration alone cannot retain a type.

A package mutation call additionally retains the required interface.
Each imported argument declaration must occur in its parameter types
or their parent chain. The provider must implement the exact safe mutation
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

### Nested component loans and callable initialization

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
by [ADR-063](../adr/063-structure-cleanup.md), edition 2.5.8.1.1 runs the owner
operation before recursively dropping the parents and fields in layout
order. On guarded failure, reverse the completed prefix and apply each
complete component's own rules. No whole-owner operation runs in that
case. The nested failure form below extends this rule to a component
that returns an explicit error during initialization.

### Explicit record arguments and nested failure

The Linux x86-64 conformance build accepts a by-value move family under
[ADR-046](../adr/046-generic-user-functions.md). For example, the declaration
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
[ADR-054](../adr/054-structure-operations-and-object-behavior.md#composition-inheritance-and-specialization)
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

### AST nesting budget

Ordinary logical record values retain the 24-edge implementation limit.
The experimental unified record stored a nested `SemanticAst` message.
The accepted storage amendment replaces that encoding with generated
canonical LLMLang text from the name-preserving AST. Canonical binding IDs
remain in the hash projection. Apply the semantic budget to the validated AST
reconstructed from that text. Count child edges from the AST envelope at
depth zero, including array elements and object members. The 36-edge
budget and the canonical hash projection do not depend on the storage
encoding. Text round trips, signature resolution and row identity checks
belong to the [function wire profile](unified-spg-profile.md#55-functions-wire).

The two frontend paths produced equal maximum depths of 27, 28, 32 and
33 on four previously blocked libm bodies. The 36-edge limit leaves
three levels beyond the observed maximum. It is an implementation bound.
The BodyHash projection and its domain stay unchanged. Regression
vectors exercise both identity and Protobuf round trips through depth 36
and rejection at 37. The generic record tests retain the 24/25 boundary.

### Fixed-width complement in the float body projection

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

### Named integer conversions and F80

A call to a fixed-width integer conversion in `libm` retains the same
`float_direct_call` as an explicit call through its implementation and
required contract. Preserve the typed signature, the two hashes and
the operand. The named record carries each distinct reference once.
Replay must reconstruct the ordered call tree from that record.

Under [ADR-047](../adr/047-x87-extended-floating-point.md), narrowing to a fixed-width integer
requires `libm::trunc_f80(x)` or `libm::truncl(x)` as its immediate
source argument. Preserve this inner call with its own typed reference.
The two spellings select the same implementation and contract. A direct
pin for the outer conversion still requires the named inner call.
The checked and proof-only results retain their respective signatures
and verification requirements.

### Conditional words in bit expressions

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

### Unsuffixed word literals in the float body projection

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

## Sequences, loops and indexed access

The callable-source adapter projects counted `while` loops, primitive
`for` traversals and unconditional `loop` statements. It also admits
assignments to existing places, indexed reads and writes, and a closed
set of byte allocation operations. For example, `first_byte` reads a
sequence through an index and the decimal digit writer mutates a borrowed
buffer. `slice::len` reads a shared slice's element count as `USize`.
`MutSequence<T>` represents an exclusive slice borrow.

This fragment supports iterator construction through `iterator::from_fn`
and `iterator::into_iter`. Consuming an iterator value through `next()` or
`for` remains outside the fragment. The [rejection rules](#fail-closed-map)
apply to this adapter and its admitted types. Other projections, including
the [text compositions](#text-compositions), have their own conditions.

### Named suffix borrows in an exact read loop

The [read loop projection](../src/library/canonical_ast/file_read_exact_candidate.rs)
accepts an exclusive suffix directly or in a fresh local immediately
before the call. The local must hold exactly the same suffix and occur
only as the destination argument. Reject shadowing of the receiver, the
destination, the loop bindings or a referenced operation. Neither spelling
allows a second live alias or a use after the call.

The two forms have the same semantic loan, progress test, exits and
`BodyHash`. The named text retains the declaration and its use when
present. Adding or renaming that local changes `ImplHash`. A printed call
includes the exact reader and contract. Re-authoring it checks both pins
against the selected binding. A proof or receipt scoped to a particular
call site must match that site even when the scalar query stays unchanged.

### Identity and ownership rules

Rules A–G record the owner decisions of 2026-12-12. The narrower
counted-loop subset predates the full set of traversals.

**A — loop measures.** A `while` includes the counter binding ID, bound
expression and direction in `BodyHash`. Check those fields against the
loop on admission. Keep the existing counted-loop encoding.

* For `increment_to_bound`, require one top-level assignment that adds
  one to the counter. Either operand order qualifies, but the AST
  preserves the order. Require exactly one counter comparison with the
  bound under `less` or `less_or_equal`. Reject any other assignment to
  the counter or any assignment to a binding used by the bound.
* For `shrink_midpoint_interval`, use the low binding as counter and
  the high binding as bound. Require `low < high` and an initial
  `mid = low + (high - low) / 2` in fixed 64-bit `USize`. Only local
  declarations may precede the final branch after that initializer.
  The two continuing arms must update exactly `low = mid + 1` or
  `high = mid`. The remaining arm must end in return or failure and
  cannot continue the current loop. Reject other mutations of the
  endpoints or midpoint. Under the guard, `low <= mid < high`, so each
  continuing edge strictly decreases `high - low`.

**B — `ScalarType::Usize` is its own type.** The source type `USize` is an
unsigned 64-bit integer distinct from `U64`. It uses checked arithmetic.
`slice_len` produces this type and `index` requires it. Active annotations
and signatures use `USize`, including in `Option<USize>`. The
[version 1 body codec](../src/library/canonical_ast.rs) encodes the bare
scalar as `usize` and the same composite as `Option<Usize>`. The
[signature adapter](../src/library/signature/size.rs) maps type spellings
without changing parameter names or references such as `ReadBuffer<count>`.

Fixed-width USize shifts use the existing `word_shift` node for nonnegative unsuffixed literal counts 0–63. Both directions operate on 64 bits. Right shifts fill with zeros and left shifts discard the bits above width 64. Word casts, bitwise operations and dynamic word shifts over USize still fail closed.

**C — traversal nodes.** The counted-loop subset accepts only `while` and rejects `for` and `loop` with separate diagnostics. The extended adapter represents each traversal with a distinct primitive node.

**D — assignment places.** `Assign { place, value }` with `Place { Local { id } | Element { base, index } }`. An element place is admitted only over an exclusive sequence (`MutSequence`) or an own local array; a write through a shared borrow fails closed. Assignment never creates a binding — the place must exist before the statement. Compound assignments (`+=` and siblings) desugar into the plain assignment whose value is the checked arithmetic of the place read and the assigned value — `i += 1` is exactly `i = i + 1` — and the desugar is admitted only when every place operand is a plain value read (a literal or a name), so the re-evaluation of the place is unobservable. `i = 1 + i` is a different identity from `i = i + 1`; the flipped operand order is a different algorithm and hashes differently.

**E — the `for` traversal is a primitive node with the element role derived from the iterator surface.** `For { iterator, pattern, body }`: the iterator is evaluated exactly once before the loop and its position inside the node is identity; each iteration pulls one element, binds it to the pattern, runs the body, and exhaustion ends the loop. The element role follows the iterator's surface: a shared sequence lends a shared element borrow, an exclusive sequence an exclusive element borrow, and an own array or an owned owner transfers ownership of each element (the traversal consumes them). The traversal is not a sum, so exhaustiveness does not apply — the pattern binds the element or discards it. A `for` never exits unconditionally (the structural exit rule of the `while`), unlabeled `break` and `continue` bind to the nearest enclosing loop, and loops stay fail-closed inside closures. Termination is exhaustion; element bounds stay verification obligations.

**F — argument roles at interface calls.** The semantic call preserves
ordered argument roles. A value pass requires identical types and moves
an owner. Shared and exclusive roles describe the view or borrow taken
by the call. For example, a shared sequence parameter can borrow the
elements of an owned vector. An exclusive sequence parameter cannot
borrow a shared sequence. Check every role against the argument and
parameter types using `role_compatible`. The adapter omits the role list
for all-value calls. The reader treats an empty list as all values and
requires one entry per argument for a nonempty list.

**G — the allocation-owner family is closed and byte-owned.** `BodyType::Owner { element, kind, borrow }` with `OwnerKind { Allocation, Vector }` and the borrow modes owned/exclusive/shared; the wire spellings are `Allocation<U8>` and `Vector<U8>` for the owned surface and `&mut {spelling}` for the exclusive owner borrow (the append and push parameter surface). Owner elements must be bytes in this fragment — non-byte owner elements fail closed — and the `ByteVec` collapse spelling decodes to the owned `Vector<U8>` exactly like the byte-slice spellings. The shared borrow mode exists only as the derived element surface of a shared traversal and has no parameter spelling. The admitted operations are exactly `values` (fatal-on-failure reservation, typed by its binding context like the `ok`/`err` constructors), `try_values` (optional reservation), `push` (moves a byte into the next slot; the result is the honest `Result<Unit, element>` — a unit ok because the ABI carries no value, and the element err returning ownership to the caller), `pop` (the element as an option), `len` and `capacity` (shared reads), and `into_values` (consumes an owned allocation into the owned vector). The allocation push uses Unit only as a sum payload. The separate standalone whole-block SIMD stores complete with Unit after one verified exclusive store. Unit bindings, parameters and explicit construction fail closed.

### Closed bootstrap byte-window consumers

The named bootstrap source rewrites and validator renderer use the
`consume_byte_window` loop direction with a USize cursor and an
immutable byte limit in the measure. Admission re-derives the
complete named algorithm before accepting this direction. Each
continuing rewrite path advances by one byte, a checked nonempty
operand width, or a checked quoted window. The validator's inner
loop advances to a space delimiter or the end of its literal
shape. Its outer loop advances past that position, using
`length + 1` as the termination bound to account for a terminal
token without a trailing space. No existing loop direction changes meaning.

The validator's ordered match on a shared byte view uses
`byte_string` arm patterns with exact bytes and length and one
final wildcard. It compares a single evaluated view and executes
the first matching arm. The link join copies descriptors from its
immutable local table through a shared traversal. Those
descriptors lend shared byte slices to the pinned scanner and
quoted reader. Its two separately owned names only lend bounded
shared views to the output vector. Verification precedes the one
owned return.

The row projector checks the exact length-field provider before
forming eight ordered ranges from the borrowed frame. The prior
field's end is the next field's start, and an out-of-frame end
rejects before any related field view. Its Linux-scoped dispatch
also requires each scoped callee's exact local binding. This
qualification applies to the closed projector graph; ordinary
direct calls keep the portable-callee rule.

### Nodes and rules

#### Types

| Node | Wire spelling | Notes |
|---|---|---|
| `ScalarType::Usize` | `usize` (scalar wire), `Usize` (nested wire annotation) | 64-bit unsigned, full range. Checked arithmetic and literal shifts. |
| `BorrowRole { Shared, Exclusive }` | `shared`, `exclusive` | the role is identity |
| `BodyType::Sequence { element, role }` | `Sequence<{element}>` / `MutSequence<{element}>` | collapse spellings: `ByteSlice`, `&[U8]` → shared `Sequence<U8>`; `MutSequence`, `BorrowedSlice`, `&mut [U8]` → exclusive `MutSequence<U8>`; the borrow-kind objects `{"type":{"slice":"U8"},"borrow":"shared"/"exclusive"}` collapse the same way |
| `BodyType::Array { element, length }` | `[{element}; {length}]` | exact decimal length, canonical separator `; ` |
| `BodyType::Owner { element, kind, borrow }` | `Allocation<U8>` / `Vector<U8>`; `&mut {spelling}` (exclusive) | the owner surfaces; `ByteVec` decodes to the owned `Vector<U8>`; owner elements are bytes only; the shared mode is a derived traversal surface with no parameter spelling |
| `BodyType::Iterator { element, role: Option<BorrowRole> }` | `Iterator<{element}>`, `Iterator<Shared<{element}>>`, `Iterator<Exclusive<{element}>>` | the pull-iterator surfaces, exactly the lang.md spellings; the bare surface is the owning iterator `iterator::into_iter` produces, the wrapped ones borrow for the cursor's lifetime; the role is identity; elements are fixed-width scalars other than U128 — generic payloads, compound payloads, floats and owner elements fail closed; the frontend's `MutIterator<T>` parameter-kind spelling stays in the native layer (no collapse form exists — the body surface has no historical iterator spellings) |
| `BodyType::Unit` | `Unit` | the no-value sum payload of the push result and the trap result; never a binding, parameter or result surface |

Sequence and array elements are fixed-width scalar types other than the word-only `U128`; iterator elements are fixed-width scalar types only (no owner elements). Generic payloads, callable markers, sums, floats, records and owners fail closed at every element surface. The element scalarness is enforced at every surface where an element type arises: spelling parse, array-literal inference, and the parameter/binding annotations. All historical scalar, float, sum, record and callable spellings are byte-identical; the sequence spellings are additive; the iterator spellings are new.

#### Statements

| Node | Wire | Semantics |
|---|---|---|
| `While { condition, body, measure }` | `while` | the measure records the counter, bound and direction under the [admission rules](#admission-validate_block) |
| `Assign { place, value }` | `assign` | the place must exist; the value type must equal the place type; element places over exclusive sequences and own arrays only |
| `Break` | `break` | unlabeled exit of the nearest enclosing loop |
| `Continue` | `continue` | unlabeled next iteration of the nearest enclosing loop |
| `For { iterator, pattern, body }` | `for` | the primitive traversal (decision E): the iterator evaluates exactly once before the loop, each iteration pulls, binds, runs, and exhaustion ends the loop; the element role follows the iterator surface; never exits unconditionally |
| `Loop { body }` | `loop` | the unconditional loop: no condition, no measure — termination comes only from a `break` binding to it, and a `loop` is a `break` and `continue` target exactly like the other loops; the divergence rule is structural (see below) |

**Nested loops and boundary crossing.** Nesting is admitted structurally: each loop derives its own measure from its own top-level statements, and the deep scans of an outer loop treat the inner loop's assignments like any other nested assignment. `break` and `continue` bind to the nearest enclosing loop — a `loop` is that nearest loop exactly like a `while` or a `for` — and the language has no labeled loops in this fragment (a label fails closed), so crossing a loop boundary is not expressible. A loop inside a closure fails closed (`loops are not admitted inside closures`), which also means a `break` or `continue` can never cross a closure boundary. An instruction after a `break` or `continue` in the same block fails closed by the existing unconditional-exit rule.

**The `loop` divergence rule.** The unconditional loop diverges exactly when no `break` belonging to it occurs in its body — the structural form of the rustc `!` semantics, where `loop { ... }` without a targeting `break` has the never type. A `break` belongs to the innermost enclosing loop, so a break inside a nested loop binds to that nested loop and does not keep the outer loop diverging; blocks, `if` branches and match arms absorb no break, so a conditionally executed break is still a break of this loop. Admission derives the rule structurally: a loop with a targeting break may complete (statements after it always run, like `while` and `for`), while a loop without one never completes — the statements after it fail closed by the all-paths rule, and a diverging loop is a legal exit path of a branch, which the exits rule counts exactly like a `return`. This keeps admission sound in both directions: it never declares a completing loop unreachable, and it never lets a statement after a truly diverging loop run.

**Value forms in a loop condition.** A value-position `if` or `match` in a loop condition fails closed (`a loop condition cannot contain a value-position if or match`). The temporary scheme hoists a value form's statement before the enclosing statement; before a loop header that hoist would evaluate the form once instead of on every iteration, and the scheme cannot lift across the header. A once-computed condition bound to a local before the loop remains the admitted spelling of that semantics.

#### Expressions

| Node | Wire | Typing |
|---|---|---|
| `SliceLen { operand }` | `slice_len` | operand carries a sequence or array type; result `Usize` |
| `Index { base, index }` | `index` | base sequence or array; index `Usize`; result the element type; bounds are a verification obligation, not admission |
| `ArrayLiteral { length, elements }` | `array_literal` | the ordered element list is the evaluation order and is identity; the length equals the element count and at least one element is required; all elements share the inferred element type |
| `RangeSlice { base, start, end? }` | `range_slice` | the view read `x[a..b]` / `x[a..]`; the end bound is optional and omitted from the wire when absent, so the open and the bounded view are byte-distinct identities; the result is the element sequence with the view's role (an array base lends a shared view); bounds are `Usize` and their arithmetic is verification |
| `Values { capacity }` / `TryValues { capacity }` | `allocation_values` / `allocation_try_values` | the reservations type by their binding context like the `ok`/`err` constructors; the produced owner's element and kind come from the annotation |
| `Push { owner, value }` | `allocation_push` | moves the byte into the next slot; the result is `Result<Unit, element>` typed bottom-up through the owner argument |
| `Pop { owner }` | `allocation_pop` | moves the last initialized value out as an option |
| `Len { owner }` / `Capacity { owner }` | `allocation_len` / `allocation_capacity` | the shared reads of the initialized length and the fixed element limit, typed `Usize` |
| `IntoValues { owner }` | `allocation_into_values` | consumes an owned allocation into the owned vector; borrowed owners cannot be consumed |
| `InterfaceCall { reference, signature, arguments, argument_roles? }` | `interface_call` | the same-package qualified call resolved through the candidate's own interface, binding and function rows; body-surface parameters and result; the argument roles ride only when some argument is not a plain value pass (decision F) |
| `FromFn { pull }` | `from_fn` | the `iterator::from_fn` constructor: the pull is the zero-argument closure the dialect's from_fn spelling takes, the one admitted typed closure position beyond the discarded statement; the node types by its iterator binding or result context exactly like the `ok`/`err` constructors and the reservations — the element comes from the pull's option payload and is cross-checked against the context, the borrow role is the context's surface; the pull's captured bindings carry the iterator state between steps (the dialect's "each step calls pull exactly once") |
| `IntoIter { operand }` | `into_iter` | the `iterator::into_iter` constructor: consumes an owned iterable — an own local array or an owned owner — into the owning iterator over its elements; typed bottom-up from the operand; borrowed iterables fail closed because the fragment cannot state the borrow the cursor would retain |

Byte literals `b'x'` project to the existing `Integer { U8 }` node, exactly like `120u8`; the byte spelling is not identity.

#### Normalization

Assign [binding IDs](#binding-identifiers) once per source occurrence.
A loop introduces no temporary of its own. A `for` evaluates its iterator
once before binding its pattern. The binding stays visible only to the
body. Renaming it preserves `BodyHash`. Changing the iterator type may
change the element's ownership or borrow. Value expressions inside the
body stay inside the loop. An assignment must resolve an existing place.

#### Admission (validate_block)

Validate loop bodies at one greater loop depth. Reject `break` and
`continue` at depth zero. They exit the current block. Treat `while` and
`for` as potentially falling through. An unconditional `loop` prevents
fallthrough exactly when it has no `break` targeting that loop.

Require a Boolean `while` condition. The [validator](../src/library/canonical_ast.rs)
checks the stored measure by direction.

* Derive the unit-step or shrinking-interval measure from the condition
  and body under rule A. Require exact agreement.
* For the archived `comparison_positive_stride` form, check a strict
  `counter < bound` comparison of distinct bindings, an unchanged bound,
  one top-level counter increment by a literal `USize` greater than one,
  no other counter assignment and no `continue` targeting the loop.
* Admit `consume_byte_window` only after reconstructing and comparing
  the [complete byte-window consumer](#closed-bootstrap-byte-window-consumers),
  including the measure.

For `for`, derive the element type from the iterable. Reject a pull
iterator value until a consumer is available. For element writes, require
exclusive access or an owned array, a `USize` index and the correct value
type. Bounds remain verification obligations.

The closure flag fails closed on every loop (`loops are not admitted inside closures`) before any measure derivation runs, both on the wire path and — through an authored-shape scan — during normalization. A `from_fn` constructor fails closed inside any closure with its own diagnostic (`a from_fn constructor is not admitted inside a closure`): a closure-nested iterator is a constructor shape whose consumption semantics — what pulling an enclosing pull does to the nested iterator's retained state — have no defined story in this fragment, and no admitted node consumes an iterator yet. The `from_fn` node types by its iterator binding or result context: a context that is not an `Iterator` surface, a pull that is not a closure, a pull with a parameter, a pull that does not return an option, and a pull payload that mismatches the context element each fail closed with the precise reason. The borrow role of the produced iterator is the context's surface and is deliberately not re-derived from the pull's captures: which borrowed surface a pull's state retains is a lifetime property the capture roles cannot state (a shared cursor's pull captures both a shared sequence and an exclusive mutable index), and inventing a derivation would freeze a heuristic into identity. The `into_iter` node types bottom-up and admits only owned iterables.

#### Wire and identity

The strict v1 codec adds `kind` variants within the existing envelope. It preserves historical node fields, top-level body kinds and byte vectors. The `while` node serializes its measure as part of `BodyHash`. Require a byte-exact round trip. Reject unknown spellings, noncanonical integers and any measure that disagrees with the condition or body.

```mermaid
flowchart TD
    subgraph source["Stored source body (syn)"]
        S["while / for / loop / let mut / x = y / x += 1<br/>x&#91;i&#93; / x&#91;a..b&#93; / slice::len / b'x' / &#91;0u8; 20&#93;<br/>allocation::values|push|len|capacity|into_values<br/>iterator::from_fn(pull) / iterator::into_iter(value)<br/>stdlib::append_bytes(...) / builtin::trap() / !0usize"]
    end
    subgraph adapter["callable-source adapter (server)"]
        A1["lowering + fail-closed map<br/>(labels, plain match, unsafe,<br/>deref/field writes, shared writes,<br/>iterator consumption, non-byte owners,<br/>generic pulls, nested from_fn)"]
        A2["AuthoredStatement / AuthoredExpression<br/>(While, For, Loop, Assign, Index, RangeSlice,<br/>allocation ops, FromFn{pull}, IntoIter,<br/>InterfaceCall, SliceLen, ArrayLiteral,<br/>literals, if-let over sums)"]
    end
    subgraph ast["Canonical AST (library)"]
        N1["normalize: ids in traversal order,<br/>+= desugar, measure derivation,<br/>for element role derivation,<br/>pull closure capture resolution"]
        N2["Statement: While{measure} / For{pattern}<br/>/ Loop{body} / Assign{place} / Break / Continue"]
        N3["Expression: SliceLen / Index / RangeSlice /<br/>allocation ops / FromFn{pull} / IntoIter /<br/>InterfaceCall{roles} / ArrayLiteral"]
    end
    subgraph admission["Admission"]
        V1["validate_block: loop depth, closure flag,<br/>place surfaces, Usize index, types,<br/>for element surfaces, argument roles,<br/>owner access rules, from_fn context typing,<br/>structural loop divergence"]
        V2["measure and role re-derivation<br/>(wire tamper fails closed)"]
        V3["typed codec: byte-exact round-trip,<br/>strict spellings (Iterator<...> additive)"]
    end
    subgraph identity["Identity and verification"]
        H["BodyHash (domain-separated,<br/>measure fields in identity)"]
        P["proof backends: bounds and<br/>termination premises (later)"]
    end
    S --> A1 --> A2 --> N1 --> N2
    N1 --> N3
    N2 --> V1
    N3 --> V1
    V1 --> V2 --> V3 --> H --> P
    A2 -. wire path (validated bytes) .-> V3
```

The proof-IR float reader rejects every loop form and both iterator constructors. Verification of loop termination and element bounds needs a separate lowering step. Successful AST admission alone does not discharge these obligations.

### Source projection (callable-source adapter)

The callable-source adapter extends the admitted fragment with the loop forms and keeps everything else fail closed with precise diagnostics. Unsuffixed integer literals adapt to the surrounding fixed-width integer context (the other comparison operand, the declared binding annotation, the assignment place type, the `USize` index) exactly like the dialect's scalar lowering, so the published bodies (`capacity < 20`, `let mut index: USize = 0`) project verbatim. The sum constructors take their dedicated integer forms (`some_integer`, `option_none`) for integer payloads and the general `some`/`none` nodes for everything else. `slice::len(x)` is the only admitted element-count qualified call; the `iterator::from_fn` and `iterator::into_iter` constructors intercept the exact two-segment qualified spellings before interface resolution — every other iterator operation (`next` and siblings) keeps failing closed as an unresolved interface call. The pull lowers as the one admitted typed closure position beyond the discarded statement: the pull requires the `-> Option<...>` result annotation, its body types against its own result (so `return None` and the tail `None` type correctly inside the pull), and the `move` spelling captures the state by owned transfer exactly like any closure. Exact record parameters resolve through the candidate package's own structure rows, mirroring the direct-call resolution.

The stdlib `first_byte` body (the traversal template: counted while, indexed needle comparison, plain `i = i + 1` increment) and the decimal digit writer (two counted loops, `first += 1` desugaring, element writes into the exclusive `&mut [U8]` parameter, record field reads, the `[...]` array literal) project from their stored `canonicalBody` strings and evaluate against independent references through the loop-aware estimators; the `append_bytes` and `join` bodies project verbatim through the owner-aware estimators.

The counted spin loop (`loop` with its structural break, statements after the loop running), the diverging tail loop as the body's exit path, the monomorphic shared-cursor fixture in the internal spelling (`let mut index: Usize = 0; iterator::from_fn(|| -> Option<U8> { ... })` in the return position — the pull captures the exclusive index state and the shared sequence, and the pull-step harness evaluates a limited number of steps against an independent reference: elements in order, `None` after exhaustion, repeated `None` with no state change), and the `into_iter` consumption of an owned array all project from source and evaluate through the loop-aware estimators.

The published stdlib `from_fn` bodies are outside this projection. Each is generic over the element type (generic bodies fail closed), yields borrowed elements through `&value[index]` and segment views through `&value[start..end]` (no element-reference surfaces — a pull that yields a borrowed element cannot be stated without loss and fails closed at the reference rule), and the exclusive cursors compose `option::take` and `slice::split_first_mut`, which have no admitted spellings. The monomorphic shared-cursor fixture above uses the same pull shape with owned scalar reads and no generic parameters.

#### Fail-closed map

The adapter reports a specific diagnostic for each rejected form.
The diagnostic strings describe this projection. In particular, the
restriction on general `into_utf8` leaves the separately checked
[text compositions](#text-compositions) in scope.

| Rejected form | Diagnostic |
|---|---|
| generic callable bodies | `generic callable bodies are outside this projection` |
| `for` over an iterator value (`for x in from_fn(...)`) | `a for iterator must be a sequence, an own array or an owned owner` |
| `for` over a range object | `a range view requires a base operand` |
| `iterator::next` and every other iterator operation | `resolved interface iterator.next is outside the candidate package` (no admitted spelling exists; pull semantics are reached only through `from_fn`) |
| generic `Iterator<T>` / `Iterator<Shared<T>>` spellings | `iterator elements must be fixed-width scalar types` |
| compound, float, owner and U128 iterator elements | `iterator elements must be fixed-width scalar types` |
| `from_fn` with zero or several arguments | `iterator::from_fn takes exactly one pull argument` |
| `from_fn` without an iterator binding or result context | `from_fn requires an iterator binding or result context` |
| `from_fn` pull that is not a closure | `the from_fn pull must be a closure` |
| pull with a parameter; pull without the option result annotation | `the from_fn pull must be a zero-argument closure` / `the from_fn pull requires an option result annotation` |
| pull that does not return an option; pull payload mismatching the context element | `the from_fn pull must return the element as an option` / `the from_fn pull payload does not match the iterator element` |
| `from_fn` constructor inside any closure (a pull-nested one included) | `a from_fn constructor is not admitted inside a closure` |
| pull that yields a borrowed element (`&value[index]`) | `references outside range views are outside this projection` |
| `into_iter` over a borrowed sequence or a non-iterable | `into_iter consumes an owned iterable; a borrowed sequence is outside this projection` / `into_iter requires an owned array or owner operand` |
| `slice::split_first_mut` / `option::take` | no admitted spellings: they fail closed as unresolved or generic interface calls (`resolved interface ... is outside the candidate package` / `generic or compound sequence payloads fail closed`) |
| constructor `for` patterns | `a for pattern binds the element or discards it` |
| iterating a borrowed owner | `iterating a borrowed owner is outside this projection` |
| non-byte owner elements | `owner elements must be bytes in this increment` |
| shared owner-borrow parameters | `unsupported body type` (the shared mode has no parameter spelling) |
| allocation operations beyond the closed list (`prefix`, `reserve`, `bytes_mut`, `try_bytes`, general `into_utf8`) | `allocation::<op> is outside this increment; the admitted operations are values, try_values, push, pop, len, capacity and into_values` |
| reservations without an owner binding context | `values requires an owned owner binding annotation` / `try_values requires an optional owner binding annotation` |
| unit bindings, parameters and results; `ok` over a unit payload | `the unit surface carries no value and is not admitted as a binding type` / `ok cannot construct a unit payload; only push produces one` |
| inclusive range bounds; mutable range views | `inclusive range bounds are outside this projection` / `a mutable reference is outside this projection` |
| value forms in range bounds | `a range bound cannot contain a value-position if or match` |
| labeled loops / labeled or valued `break` | `labeled loops are outside this projection` / `labeled or valued breaks are outside this projection` |
| match statements (constant-variant and or-pattern matches) | `match statements are outside this projection (constant-variant and or-pattern matches are a later increment)` |
| range slices (`&x[a..b]`) | `range slices are outside this projection` |
| qualified calls other than `slice::len` and the two iterator constructors (allocation, `builtin::trap` excepted) | `resolved interface calls are outside this projection (slice::len is the only admitted qualified form)` |
| uncounted `while` (no top-level `counter = counter + 1`, increment not by one, increment nested) | `a counted while requires exactly one \`counter = counter + 1\` assignment at the top level of its body` |
| condition without a falsifiable counter comparison | `a counted while condition must contain exactly one comparison of its incremented counter with the bound` / `... under an operator the increment eventually falsifies` |
| counter assigned more than once | `a counted while counter must be assigned only by its top-level increment` |
| bound assigned in the body | `a counted while bound must not be assigned in its body` |
| measure disconnected from its shape (wire) | `loop measure does not match its condition and body` |
| value form in a loop condition | `a loop condition cannot contain a value-position if or match` |
| loop in a closure | `loops are not admitted inside closures` |
| SIMD forms | outside the fragment (generic `expression outside the callable-source fragment`) |
| write through dereference / record fields | `writes through dereference are outside this projection` / `writes through record fields are outside this projection` |
| write through a shared sequence borrow | `a write through a shared sequence borrow fails closed` |
| assignment to a non-mutable or undeclared binding | `assignment requires a mutable binding` / `unresolved local reference <name>` |
| `break`/`continue` outside a loop; instruction after them or after a diverging `loop` | `break and continue require an enclosing loop` / `statement after unconditional exit in scalar subset` |
| `unsafe` blocks, atomics | `unsafe blocks are outside this projection` |
| generic or non-scalar sequence/array payloads, word-only `U128` elements | `sequence and array elements must be fixed-width scalar types` (and the word-only U128 rule) |

### Text compositions

The synchronous Linux x86-64 `(U64) -> Text` decimal composition admits
the shipped `stdlib.to_string` body. Its typed projection checks the
20-byte initialized buffer, the exclusive loan to the exact decimal
writer and the shared view of the returned suffix. The reservation
equals the length of that view. The exact bounded append must copy the
view in order and release the exclusive allocation loan before
`allocation::into_utf8` consumes the owner. The conversion validates
the initialized prefix and returns the same backing allocation on
failure. This composition returns the successful text and preserves
the exact registered `builtin.trap` requirement on both failure paths.
The Protobuf row stores formatted source from the named AST and its
typed reference context. The separate name-independent projection
commits to operations, loan roles, order and semantic references.
The sibling text forms admit the shipped Linux x86-64 `to_owned`,
`push_str` and `push_char` compositions. `Utf8` is a shared UTF-8
borrow and `&mut Text` is an exclusive loan of the owning value. The
copy allocates space for the entire borrowed view. String append takes
the backing allocation from the exclusive target and reserves room for
the suffix while retaining the initialized prefix. Both operations
check the exact ordered byte append and end its loan before moving the
allocation into the existing checked UTF-8 conversion. The failure
arms use the exact registered trap. The exclusive form writes the
successful owner back to its target. Scalar append lends a local
four-byte buffer to the existing UTF-8 encoder, passes the complete
borrow to the exact `push_str` provider and ends the loan before the
buffer leaves scope. The caller cannot use its exclusive target as the
simultaneous shared suffix. The named-text record preserves the written
names and retained references. BodyHash uses the separate typed
projection. The standalone Linux x86-64 form accepts an owned
`Allocation<U8>` and returns the complete `Result<Text, Allocation<U8>>`.
It carries one live value through named aliases, the consuming
conversion and return. An exhaustive match can forward each payload
through its original variant. The checker refuses reused owners,
discarded outcomes and overlapping loan expressions in this fragment.
The existing hosted conversion validates the initialized prefix and
transfers the same backing allocation to either outcome. General
resource-control flow and non-byte allocations remain outside this
standalone path.

### Limitations and unresolved questions

The general sequence adapter lacks ownership and cleanup rules for
matches over sequence shapes, a pull-state model for iterator consumption
and proof lowering for loop termination and element bounds. Byte-exact
vectors for counted loops, owner traversal and iterator construction
exercise the codec independently of those verification obligations.

- **Mutability on the wire.** The canonical `Let` carries no mutability field (the declared mutability is a source-level capture-role input, never identity by itself), so the wire cannot distinguish an assignment to a declared-mutable local from one to an immutable local; the source adapter enforces the mutable-slot rule, and the wire enforces place existence and the element write surface. A later increment that needs wire-level mutability must add it as identity, which changes BodyHash.
- **Measure redundancy.** The explicit measure gives the verifier its termination premise. Reject any difference from the measure derived for the loop or the complete byte-window consumer.
- **Element bounds.** `Index` and element writes do not check bounds at admission. Until the verification increments, a bounds violation is a runtime failure of the admitted program, exactly as in the source language; the proof backends receive the obligation, not an admission gate.
- **Estimator budgets.** The test estimators unroll loops under a fixed budget (4096 iterations). The budget limits the test harness. Exhausting it does not prove divergence or impose a limit on program execution. The pull-step harness evaluates a limited number of steps of a `from_fn` pull — a fixture-level evaluation of the dialect's pull semantics ("each step calls pull exactly once"), because no canonical node consumes an iterator yet.
- **The iterator borrow role is the context's surface.** `from_fn` cross-checks the pull's option payload against the context element, but the borrow role of the produced iterator is not re-derived from the pull's captures: which borrowed surface the pull's state retains is a lifetime property the capture roles cannot state (a shared cursor's pull captures both a shared sequence and an exclusive mutable index). A wire body cannot carry a role its pull contradicts today only because the role rides the annotation; the re-derivation story belongs to the consumption increment.
- **No iterator consumption exists.** `next()` has no admitted spelling (a qualified `iterator::next` call fails closed as an unresolved interface call) and `for` over an iterator value fails closed, so an iterator value is constructed and carried but never consumed inside the fragment. Every iterator is therefore an inert constructor shape in execution terms; the consumption increment must define what pulling does to the retained state before any consumption form is admitted, and `from_fn` constructors stay banned inside closures until then.
- **Ownership checks.** The canonical surface knows an owner is consumed by `into_values` and by a `for` traversal, and an owned iterable by `into_iter`, but the use-after-move check stays a production admission obligation like the borrow-lifetime rule: the wire cannot reject a second use of a moved value until the checker lands.
- **The trap boundary does not exit admission.** A discarded trap marks no unconditional exit: statements after it and branches ending in it stay fall-through shapes in admission, which accepts unreachable code after a trap but rejects nothing sound; the divergence premise joins the verification records with the trap contract reference.
- **The unit payload is producer-locked.** `Result<Unit, element>` has exactly one producer (the push operation) and one consumer shape (the `if let Err` rejection); the `ok` constructor rejects it and the pattern binds wildcards only, so the no-value payload cannot fabricate a value.
- **Constant spellings.** The `!0<usize type>` maximum-constant spelling projects to the canonical literal at the adapter; no other constant arithmetic folds, and every other bitwise-negation form fails closed.
- **Unresolved.** Whether `slice_len` should also admit borrowed iterators, whether the iterator's borrow role should ever re-derive from the pull's captures once consumption exists, whether the nested-`from_fn` ban lifts with a defined pull-state story, which further directions to admit beyond the counted and midpoint forms, whether the shared owner-borrow mode should ever gain a parameter spelling, and how the element-bound premises compose with the contract language are left to the increments that introduce those forms.

## External references

Canonical package call record: exact package slot, stable qualified interface name, required InterfaceHash, RequiredContractHash and FunctionSignatureHash. These are semantic inputs. Provider VersionHash, selected import pins, candidate interface revision and selected ImplHash are resolved separately in receipts; they are not fields in the canonical package call. Exact direct calls retain ImplHash and required contract hash and never resolve by name. Internal and intrinsic references are distinct.

For authored paths, split both dot and double-colon separators into nonempty segments (single colon invalid); compare segments with explicit candidate package names and exact qualified interface names supplied by the caller's authorized catalog. A candidate is valid only when the package name is a declared exact native_package slot and a proper segment prefix of the full qualified interface name. Require one unique (slot, interface name) pair, not longest-prefix guessing; zero and multiple matches are errors. No aliases, no implicit latest selection. The helper is a name-resolution primitive, not a replacement for catalog authorization, edition validation or exact package resolution. Existing source dialect may need an adapter for dotted authored names; do not extend historical grammar implicitly.

The current framing and compiler packages retain local callees and
their required contracts in the named records. Their File operations
and append calls carry the full package requirement. Resolve the
`stdlib` slot from the importing publication, then compare the selected
version, provider inputs, target bindings and contracts with the
admitted Linux profile. A source comment cannot select a provider.
The compiler entry checks the digest of the entire stored block before
passing the same bytes to the callable reader.

### Shared byte search delegation

A [shared forwarding body](../src/library/named_function_text/shared_forward.rs)
consists of one terminal package call. Its arguments are the original
parameter slots in declaration order. The caller retains the exact
prototype and the same single postcondition as the imported interface.
The executable case selects a closed byte search on each applicable
target. The [verifier](../src/server/shared_forward/proof.rs) checks each
selected implementation, binding and compatibility obligation before
deriving the caller's sequence proof. Its receipt binds the per-target
contexts even when the equation is unchanged. The [native call](../src/server/shared_forward.rs)
uses the implementation selected for the requested target.

### Byte vector calls in the bootstrap comparison

The caller specializes a generic declaration at `T = U8` and retains
the full declaration's FunctionSignatureHash. Resolve the imported
package, selected version, binding set, target, interface and
implementation before building the v2 requirement. The
[bootstrap provider check](../src/server/dependency_upgrade.rs)
requires the same contract hash on the call, public interface and
selected implementation. Check body conformance and public refinement
against the selected provider's own evidence.

The version 1 `package_call` node keeps its `reference`, `signature`
and ordered `arguments`. The [specialized signature](../src/library/canonical_ast/package_call.rs)
requires `type_arguments`, `parameters`, `argument_roles` and `result`.
The type argument list is `["u8"]`. The generic bound and ordered types
determine the operation. The table gives the current stdlib bindings.

| Qualified interface and exact declaration | Ordered parameters | Ordered argument roles | Result |
| --- | --- | --- | --- |
| `stdlib.to_vec` — `<T>(value: CloneSequence<T>) -> Vector<T>` | `Sequence<U8>` | `shared` | `Vector<U8>` |
| `stdlib.extend_from_slice` — `<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit` | `&mut Vector<U8>`, `Sequence<U8>` | `exclusive`, `shared` | `Unit` |
| `stdlib.push_value` — `<T>(output: MutVector<T>, value: T) -> Unit` | `&mut Vector<U8>`, `u8` | `exclusive`, `value` | `Unit` |

For the three exact declarations above, recover the declaration from
its signature hash and omit `declaration` in the specialization. Reject
redundant text. For any other admitted spelling, store the exact
`declaration`, verify its hash and reconstruct the specialization.
Reject any difference in types, roles, order or result.

A shared input may be a lexical binding or a complete byte string.
The clone reads the full shared input into a new owned vector. Both
append operations borrow a mutable vector exclusively. One takes a
shared sequence and the other takes a byte by value. Preserve the
position of every append, including repeated calls to one interface.

The [bounded append](../src/server/bounded_byte_append.rs) has a
separate signature `{"bounded_append":"bytes"}`. Its reference pins
`(output: "&mut Allocation<U8>", input: Sequence<U8>) -> Bool`.
The caller lends the destination exclusively and the input through a
shared borrow. Check available capacity before copying any bytes.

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

The historical comparison follows clone and sequence append from the
reachable Rust function and its recorded obligations. Other elements,
partial slices and implicit conversions remain outside that comparison.

For unified publication, [check each selected instance](../src/server/publication/vector_instances.rs)
at its call sites. Keep the generic provider's own summary separate.
The [bootstrap byte emitters](../src/server/bootstrap_byte_emitter.rs)
lower admitted graphs with their selected providers. General scalar
lowering rejects a specialized vector call. Verification of the
allocator and runtime remains separate.

### Borrowed direct calls in the bootstrap comparison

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
requires `parameters`, `argument_roles` and `result`.
[`DirectCallSignature::borrowed`](../src/library/canonical_ast/direct_call.rs)
derives the roles from the following signatures. In this table only,
× 3 and × 5 denote consecutive entries. Each `Vector<U8>` result is owned.

| Parameters in order | Argument roles in order | Result |
| --- | --- | --- |
| `Sequence<U8>` | `shared` | `bool`, `u8` or `Vector<U8>` |
| `Sequence<U8>`, `Sequence<U8>` | `shared`, `shared` | `bool`, `i32` or `Vector<U8>` |
| `Sequence<U8>`, `i32` | `shared`, `value` | `i32` |
| `Sequence<U8>`, `usize` | `shared`, `value` | `u8` or `usize` |
| `Sequence<U8>`, `usize`, `Sequence<U8>` | `shared`, `value`, `shared` | `usize` |
| `Sequence<U8>` × 5 | `shared` × 5 | `Vector<U8>` |
| `Sequence<U8>` × 5, `bool` | `shared` × 5, `value` | `Vector<U8>` |
| `Sequence<U8>`, `MutSequence<U8>` | `shared`, `exclusive` | `bool` |
| `Sequence<U8>`, `usize`, `MutSequence<U8>` | `shared`, `value`, `exclusive` | `usize` |
| `Sequence<U8>` × 3, `MutSequence<U8>` | `shared` × 3, `exclusive` | `bool` |
| `MutSequence<U8>`, `usize`, `u8` | `exclusive`, `value`, `value` | `usize` |
| `&mut Allocation<U8>`, `Sequence<U8>` | `exclusive`, `shared` | `bool` |

A matching signature still requires valid arguments, loans and provider
pins in the enclosing body. In particular, the following restrictions apply.

- Only the checked call projector uses the unary `u8` result or the
  three shared inputs with an exclusive output. Both require bounded
  windows of the same input and the exact `BOOTSTRAP_LENGTH_CONTRACT`.
  The output is the complete initialized three-byte array.
- The signed frame reader and layout take a shared binding that has
  never been rebound and an `i32` argument. Resolve the exact provider
  in the selected graph. The two shared inputs returning `i32` require
  the pinned comparator, a bounded 64-byte window and a shared key.
- The two-argument call returning `usize` requires the length-field pin.
  The operand guard and the decimal writer take a disjoint, initialized
  four-byte array as their complete exclusive output. The offset emitter
  resolves the decimal writer in its own graph.
- An exclusive sequence followed by two values requires either a
  complete synchronous reborrow with the original offset and a zero
  byte, or the complete exclusive view of the sole live moved vector
  with both scalar arguments preserved. The guarded fallible copy
  permits one or two successive synchronous loans of the same fresh
  allocation, each with a complete shared input.

A shared parameter always carries its role, including a shared slice
binding passed directly. The comparison reader accepts complete shared views.
A vector requires an explicit `&owner[..]` over a live local initialized
by the byte clone or an owned direct result. Reject replacement of that
local. A complete byte string retains its length and bytes. The computed
operator token `&[op][..]` uses the existing one-element `array_literal`
over a U8 binding. Keep the read of that binding in the argument.
In the scanner comparison, the offset is a Usize binding or an in-range
literal. A tail integer without a suffix may inherit the U8 result type.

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

For [unified publication](../src/library/spg.rs), check the enclosing
body in the selected graph separately. This applies to borrowed direct
calls and literal view joins. For example, the frame layout and validator
resolve their signed calls against the selected providers.
[Scalar lowering](../src/server/unified_source.rs) rejects borrowed
`direct_call` and `byte_string` expressions. These forms require a
lowering path that checks the corresponding body.

The whole guarded-range fragment admits a shared byte literal
comparison after a bounds check on the same input. A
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

## SIMD and register assembly family

The fixed-width SIMD and register assembly surface of [ADR-049](../adr/049-simd-through-builtin.md) projects into the canonical AST as one closed family. The vector type surface admits exactly `Vector<U8,16>`, `Vector<I16,8>` and `Vector<I32,4>` (wire spelling without spaces between the type arguments; the single-payload `Vector<U8>` owner spelling stays a distinct surface), and the `ReadBlock<T,N>`/`WriteBlock<T,N>` parameter surfaces are the shared and exclusive borrow roles over the matching `[T; N]` array — the roles ride the operation nodes, not the type. The expression nodes are: the block operations `simd_load` (copies one shared array block into a vector), `simd_add_sat` (byte and word shapes only), `simd_store` (writes one whole block through its exclusive destination and returns no data), the conversions `vector_from_array`/`vector_to_array`, the `cpu_supports` query over the seven case-sensitive feature literals, and the register insertions `asm_xmm_u64` (`pxor`, `extrq`), `asm_xmm_v128` (`paddb`, `paddusb`, `pshufb`, `paddw`, `paddsw`, `paddd`, `pmulld`, `unpcklpd`, `unpckhpd`, `addpd`, `haddpd` — the template selects the vector shape) and `asm_reg_u32` (`crc32`). Every node keeps its literal template or feature in identity; operand order is identity; typed operands must match the template's or surface's shape and everything outside the closed lists — instructions, shapes, lengths, generic vectors, non-literal arguments — fails closed. Platform premises (the SSE2 baseline, the feature guards for `EXTRQ`, `PSHUFB`, `PMULLD`, `CRC32` and `HADDPD`) stay in the verification context exactly like the primitive-call precedent and never enter the node.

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

## Generic type variables

Owner decision, 2026-12-12: the canonical body of a generic function canonicalizes exactly once — the body hash covers the non-specialized body, and specialization is production admission (ImplHash of the specialized implementation), outside this increment's boundary. The canonical AST therefore admits the function's type variables as a body-surface type: `BodyType::TypeVar { name }`, with the `name` holding the **canonical spelling of the variable's declaration position** — the first declared type parameter canonicalizes to `T`, the second to `U`, and so on through the canonical sequence `T U V W X Y Z` (seven spellings; more declared variables fail closed). The spellings collide with no admitted body-surface name.

**Identity.** The authored variable name is bound to its declaration position at the resolved signature boundary and never reaches the canonical body — the same BodyHash normalization as a bound local's source spelling (010). Renaming the declared variables (`<T>` → `<Q>`) preserves BodyHash; swapping the declaration order and the uses together preserves BodyHash; a use that does not follow the swap binds another position and changes the hash. The declaration position and the arity the uses bind to are identity; the name is not. The signature text (and FunctionSignatureHash) keeps its exact authored spellings unchanged.

**Wire form.** The wire spelling of a variable is its canonical sequence name — exactly like the generic package signature spellings. The wire decode resolves bare names against the canonical sequence and rejects every other bare name, so a stored body cannot carry a noncanonical spelling; `ScalarBody::validate` walks the whole type surface (parameters, result, and every type-carrying node in the statement tree) and fails closed on a noncanonical spelling as the admission backstop over constructed bodies. Historical encodings stay byte-identical: no wire field changes, and no historical body carries a variable spelling.

**Admitted surfaces** — a type variable is admitted wherever a payload type is, by the real generic package signatures:

| Surface | Admitted | Real stdlib shapes |
|---|---|---|
| parameters, results, let bindings | yes | `value: T`, `Result<T, E>`, `Option<T>` |
| sum payloads (recursive) | yes | `Option<T>`, `Result<T, E>`, `Option<USize>` |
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

### Public contract changes on generic sum calls

A concrete caller can retain its exact requirement when an imported
`Option` or `Result` observer changes its public contract. The selected
implementation must be a closed parametric observer with the same
prototype. Its contract can mention the declared scalar inputs and
the scalar result. Tags and payloads remain private to the body proof.

[Verification and commit](../src/server/dependency_upgrade.rs) check
the new public precondition and guarantees against the retained ones.
A separate proof checks the body against its provided contract and
that contract against the selected public one. The
[build](../src/server/dependency_upgrade/selected.rs) repeats the checks
for the selected target. The [specialization obligation](../src/server/obligations.rs)
binds the ordered type arguments, both provided contracts and the
selected public binding. The caller's required contract stays on the
edge. [Direct calls and generic forwarding](../src/server/sum_call.rs)
still require exact contracts.

## Frontend integration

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

Reuse the native frontend’s `syn::Block` visitors and the scalar frontend’s structured JSON IR. Project each into the same typed AST after resolution. Historical native `interface_call` accepts unqualified names and flattens dots. Restrict that behavior to its original profile and require explicit import-slot resolution in the unified profile.
