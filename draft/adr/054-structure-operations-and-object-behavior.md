# ADR-054 — Structure operations, state and automatic cleanup

- **Status** — Accepted for the synchronous profile, parameter-type discovery and scoped cleanup
- **Source decisions** — [ADR-054](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/054-structure-operations-and-object-behavior.md) · [ADR-063](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/063-structure-cleanup.md)
- **Scope** — Structure construction and operations, field and parent projections, and automatic destruction.

## Decision

Logical structure identity in an implementation signature or managed role is
`struct_impl_hash`. A shared interface can defer selection of a structure
declaration to its target. This lets one operation take a value whose fields
and resource representation differ across operating systems.

In a unified interface prototype, `StructureByName<pkg.Record>` denotes
`{"structure_name":"pkg.Record"}`. Keep this qualified name in the canonical
interface signature. The existing `Structure<pkg.Record>` authoring form
resolves immediately to an exact declaration. A bare declaration hash
remains exact. Changing the form changes the prototype. Implementation signatures,
managed roles and field declarations require concrete types. A call in
the logical body may retain its interface's named type until linking.
The compiler must resolve it before any operation that needs the
declaration or its layout.

For each binding, resolve every named parameter and result occurrence
through the declaring publication. The key of `STRUCTURE_BINDINGS` is
the tuple of version hash, qualified structure name and target ABI profile
(ABI name and version). Its required `type_hash` selects one structure type,
whose `layout_hash` selects the exact layout and its `struct_impl_hash`.
Require the same name on that declaration and the same profile on that
layout. Reject absent, duplicate or inconsistent selections. During
publication use the same staged tuples before stamping the version.

Substitute the exact declaration at the original type position, preserving
parameter names and order, ownership, borrow modes, safety, result variants
and all other signature components. Check the whole resulting signature
against the implementation. Two targets may select different declarations,
field sets, invariants and cleanup. A function can use a field only after
resolving its own concrete type. A shared contract must hold for every
binding. Check state, moves, loans and cleanup on each exact declaration.
Values selected for different targets acquire no implicit conversion.

Follow nested layout edges and check the Function ABI Contract separately.
Changing a physical selection invalidates dependent evidence even when the
public signature stays fixed. Historical exact-type signature examples
below describe former implementation evidence only.

Acceptance covers ordinary function calls, parameter-type discovery,
synchronous structure operations, state obligations and managed
publication, and ordered parent subobjects. Coroutine-dependent
observation, suspension, and integration rules remain proposed and
require a separately accepted runtime decision. This does not claim
implementation of the adopting edition or discovery query, or general
interprocedural proof coverage.

### Structure declarations and field access

A structure revision declares ordered named fields, an optional state contract, and any ordered parent subobjects. A value has the exact revision named by its type reference. A field access names a field of that revision, including its parent path when needed. The edition fixes representation to the target C ABI. Runtime field access and ABI lowering use the derived target layout independently of the syntax of the access.

Any package that can name the exact structure revision may use its fields and parent aliases for projection, literal construction and destructuring. A projection requires the corresponding ownership or borrow permission. Construction and each mutation create the same applicable state obligations across package boundaries and through exact hash references. A [resource profile](065-affine-resource-contracts.md) can require its checked operations for the field that carries resource authority. A shared borrow permits writes through declared interior-mutability abstractions with checked synchronization, effects and state obligations. Packages may expose factories and verified operations as abstractions over ordinary field access. [Structure contract study](../../research/toolchain-and-collaboration/RT-20/STRUCTURE-CONTRACTS-AND-ATOMIC-COMMIT-VERIFICATION.md)

### Ordinary calls and discovery

The adopting edition uses ordinary function calls only. A structure
operation is a function that can take a structure by value, by shared
borrow, or by exclusive borrow in any parameter position. There is no
distinguished receiver, special `self` parameter, dot-call syntax,
type-directed method lookup, or bound-method form. Field projection with
a dot is unchanged. To call a callable stored in a field, select it
explicitly and use the ordinary call form where the edition supports
callable values. An ordinary closure can capture a value subject to the
existing ownership and callable rules; it is not a bound method.

A function can take zero, one, or several structure arguments. For
example, `do_some(a, b)` preserves the declared argument positions, with
no preference for either type as a receiver. The compiler checks
arguments and evaluates them in source order. Qualified names and exact
implementation pins resolve by the existing function, contract, and
target binding rules. No result from discovery changes how a call resolves.
Inheritance supplies no implicit parent conversion or method lookup; pass
an explicit parent projection when one is required. Derive applicable
state obligations for every affected argument and place, not only the
first parameter.

A structure contract's existing `self` role names an instance in its
state predicate; it is not a function parameter. Automatic cleanup
continues to use its explicit version and target binding. In the
adopting edition the chosen ordinary cleanup provider still takes
exactly one exclusive borrow of the exact owning type and returns
`Unit`, but its parameter name is not special. For supported historical inputs, preserve their original parameter spelling and identities under the release policy.

Previously published editions retain their current dot, explicit
qualified and bound-method behavior, signature forms, and hashes.
Register a new edition before rejecting those constructs for new
packages. A qualified function name that includes a structure name can
remain an ordinary name; it confers no receiver semantics or access
privilege. Within the adopting edition, dynamic dispatch is outside
this decision.

### MCP: find functions by parameter types

Expose a read-only Toolchain query through MCP as
`find_functions_by_parameter_types`. Its input has required
`scope` and `parameters` fields and optional `target`, `limit`,
and `cursor`. Reject unknown fields and malformed descriptors.

| Field | Shape and behavior |
| --- | --- |
| `scope` | Select the current unified publication with `{package_name: String}`, a historical package with `{snapshot_id: String}`, or a workspace with `{workspace_id: String, expected_revision: Revision}`. Supply exactly one scope. Reject stale revisions. The query is read-only. |
| `parameters` | An array of selectors `{type: TypeSelector, passing?: "any" \| "value" \| "shared" \| "exclusive"}`. The count is the required arity; `[]` asks for zero-argument functions. The default `passing` is `any`. |
| `TypeSelector` | Exactly `{descriptor: TypeDescriptor}` using an exact canonical signature type descriptor without an outer parameter borrow, or `{name: QualifiedIdentifier}` for a named type. Resolve a name in the requesting package and its pinned dependency context for the selected target. Reject absence or ambiguity rather than selecting a different revision. |
| `target` | Optional existing build-target identifier. If omitted, include only target-independent selections; never assume the server host target. |
| `limit`, `cursor` | Optional page size in 1 through 100 (default 50) and an opaque continuation token. The token binds to the pinned scope, target, normalized selector multiset, and order; reject reuse with a different query or revision. |

Match the **whole parameter list as a multiset**. There must be a
one-to-one assignment from selectors to parameter positions. Compare
resolved type descriptors for equality, retaining exact nominal and layout
pins where they belong to the type. Only the outer parameter passing mode
is ignored by `any`. No implicit coercion, subtype conversion,
structural lookalike matching, or generic inference is performed. Return
only concrete signatures already resolved in scope. For example, a query
for `A, B` matches `f(A, B)`, `g(B, A)`, and, with the default passing
mode, `h(&A, &mut B)`. It does not match `k(A, B, C)` or `m(A, A)`.
Two requested occurrences of `A` require two distinct positions. If
passing modes make a position match several selectors, test whether a
complete assignment exists rather than taking the first greedy match.

```json
{
  "scope": {"package_name": "example"},
  "parameters": [
    {"type": {"name": "example.A"}},
    {"type": {"name": "example.B"}}
  ]
}
```

Search callable functions visible from the chosen scope, including the
requester's visible local functions and selected public dependency
interfaces. Do not expose hidden dependency implementations. Use
existing version, authorization, dependency closure and target selection;
a candidate need not already be reachable from an entry point.
Catalog entries with unresolvable signatures are not candidates.
Return `{matches: Match[], next_cursor?: String}`. Each match contains
`impl_hash: Hash`, `function_signature_hash: Hash`,
`function_signature_content: String` in its **original argument order**,
`package_name: String`, `contract_hash: Hash`, and optionally
`binding_version: String` and `interface_name: String`. For an interface
match, the contract is its public contract; for a visible local exact
function it is its provided contract. Keep distinct visible interface
bindings distinct even when they select the same implementation. Sort
by package name, binding version and interface (absence first), then implementation
and signature hash. Use exact signature enumeration or a rebuildable
index; there is no new persisted SPG data. A result is a candidate for use,
not proof that its contracts, effects or argument permissions hold at a
particular call site. The query does not insert a call, change bindings,
or trigger specialization.

### Construction, ownership, and destruction

Field construction uses a private partially initialized place. Evaluate parent initialization first in declared parent order, then own field initialization in field declaration order. Reject duplicate, missing, or out-of-order initializers. Parent initialization is explicit. It can move an already initialized value from a parent factory into the parent's distinct subobject. An initialized field can be used by later initializers when the access is valid. Initialized subobjects are tracked individually. An incomplete owner cannot escape, be passed as a complete instance, or become visible to a callback. Publish a new instance only after its required contracts have been established.

The ordinary factory is a function returning the structure or a fallible result. Successful construction establishes the invariant before the value crosses the factory boundary. On failure, destroy only initialized parts in reverse order. For the adopting edition, the cleanup decision releases own fields in reverse declaration order, then parents in reverse declaration order. The current native backend destroys initialized members in layout declaration order. Component destruction is recursive. A move transfers ownership of the complete value and its cleanup obligations. Shared borrows preserve their referents when copied. An exclusive borrow transfers its permission when moved.

On an ordinary early construction error, first destroy initialized
local parts in reverse order of completed initialization. Then destroy
still-owned input parameters in reverse signature declaration order.
Exclude moved parameters. Each live owner is destroyed exactly once,
with its established complete-value cleanup order. The incomplete root
has no cleanup call. For parameters a, b, c, d with b staged before a,
the error order is a, b, d, c. This rule adds no unwind, panic or
foreign disposal behavior.

The closed native constructor profile also accepts exact composed record literals with `I64` leaves. The proof checks the enclosing invariant and each embedded or parent instance's invariant at its own path, including an instance whose declaration is imported from a dependency. Each obligation records the root revision, component path, component revision and contract. Separate occurrences of the same declaration have separate obligations. The constructor returns the value only after these construction obligations have been proved.

The exact-layout native profile also admits a closed observation through one private function in the same package. The caller initializes an owned record from a complete exact literal and passes that local directly to the pinned implementation with its exact empty function contract. The callee projects one scalar from the record or a nested component. The caller proves each enclosing and component invariant before the call, with the callee, contract, projected path and type and layout pins in the proof context. The private callee cannot be an interface binding or a C export.

The caller can also bind one typed `&mut I64` alias to a host-order scalar of the owned record and make one literal assignment through it before the call. The alias ends at the write. The proof checks the complete initial state, the affected invariants due at the write, and each enclosing and component invariant against the resulting state before observation. For every affected structure, a write transition sees the states immediately before and after the assignment. Its operation-exit transition sees the state after initialization and the state at return. The observer only reads a scalar, so the return state is also the state after the assignment. Failed transitions report both states with their exact layout and type pins. Other alias uses and external record inputs require separate proof models.

The required copy policy is either `copyable` or `forbidden`. A `copyable` declaration guarantees that assignments and arguments passed by value can copy the record. Every field and parent subobject must be copyable, recursively through their exact declaration pins. Authoring and package admission reject a `copyable` declaration when any member fails this requirement. With `forbidden`, passing the record by value transfers ownership, even when every member is copyable. The policy belongs to the exact declaration and applies independently of field access and target layout.

Release of non-memory resources belongs to their owned types. Use explicit consuming operations such as `close(file)` for fallible or suspending teardown. An owning field can supply automatic cleanup. A structure can also declare a synchronous [cleanup operation](054-structure-operations-and-object-behavior.md#automatic-cleanup). Structural drop completes before thread or task completion where their lifecycle specifies cleanup.

### Typed component paths in record postconditions

Accepted 2026-12-26. Extend the complete `record_result` mapping to signed
fixed-width integer fields and qualified input and result leaves. A target
names the physical path relative to the returned value. An operand names
a parameter followed by its complete path. Resolve each segment from the
logical declaration, checking the selected type and layout independently.
Keep every occurrence, even when two parents share a revision. Reject
unknown, ambiguous, duplicate, missing, noninteger or ill-typed leaves.

For two I32 components, the sole ensures predicate
`record_result(left.x = input.left.x + 1, right.x = input.right.x)`
promises both increment and preservation. The provider must separately
establish its body, all intermediate program arithmetic and each required
invariant at its declared boundary. An input invariant can constrain
the initial value. A result invariant is a goal at construction. With
input `(7,7)`, the equations permit `(8,7)` while the result invariant
`left.x <= right.x` forbids it. Reversing an overflowing intermediate
does not discharge its check.

A caller substitutes ordered actuals into the exact required mapping.
No equality follows from a hidden write or a coincident component type.
Require independent selected body and refinement evidence. This decision
adds no statement, implicit conversion, borrowing, disposal or transaction
semantics.

### Invariants, operation effects, and publication

Use the [state contract boundaries](026-structure-contracts-and-invariant-verification.md#invariants-operation-effects-and-publication) when a structure operation changes managed state.

### Composition, inheritance, and specialization

Composition uses ordinary named fields. Each embedded object retains its exact type, ownership, contract, and cleanup. The enclosing structure may add a rule that refers to component fields. A component update checks every applicable enclosing rule. By-value cycles are rejected because they have no finite layout. Supported reference cycles follow the ownership rules and must separately satisfy representability and exact dependency rules.

Inheritance composes ordered named parent subobjects. Each parent entry gives a unique alias in the child, a pinned parent revision, and a distinct path. The inheritance graph is acyclic. A diamond has two base subobjects identified by their paths. A child can add fields and rules while preserving each parent's guarantees. An own field cannot redefine an inherited field. An inherited name with one matching path can be used without qualification. An ambiguous name requires a parent-qualified path, for example `value.left.base.id`. Contracts refer to fully resolved paths so obligations remain separate for each subobject even if their predicates are textually equal. Parent initialization and destruction follow the ordering above.

Nominal identity and target representation are checked separately. Inheritance supplies explicit parent projections and no implicit subtype coercion, inherited dispatch, or foreign class ABI. An explicit borrow of a parent subobject preserves the complete object's applicable obligations and permissions. The parent alias is not a movable base object. Taking an independent owned parent value requires an explicit valid construction or conversion. Multiple inheritance initially uses LLMLang layout. Foreign class layout and C++ virtual-base semantics require their own ABI design.

Concrete type arguments select a structure specialization by exact identity. An admitted specialization retains template-level contracts and can add compatible obligations. Full or partial specialization candidates from RT-12 require explicit selection of the chosen specialization, with no implicit most-specific search. General constraints, canonical template declarations, and their instantiation rules remain part of the type-system work. Retain the rules of the selected edition for function generic inference. [RT-12 candidate](../../research/packages-and-ecosystem/RT-12/STRUCTURE-INHERITANCE-COMPOSITION-AND-TEMPLATE-SPECIALIZATION.md) · [Parametric functions](046-generic-user-functions.md)

### SPG and authoring

The authoring form `Structure<pkg.Record>` selects a declaration once for
the candidate and the authored function's target. Retain that exact pin
in the canonical implementation signature. A shared interface can instead
retain `StructureByName<pkg.Record>` in its prototype. A package call keeps
the public prototype and its required contract. Resolve each named leaf in
the selected supplier before checking the implementation, field access or
resource operations. Rebuild the typed call metadata and obligations on
import. Include all selected structural dependencies in the closure.

An owned structure type is encoded as `{"struct_impl_hash":"<Hash>"}`. A parameter can borrow an exact record using `{"borrow":"shared","type":<TypeDescriptor>}` or the corresponding `"exclusive"` mode. The same borrow forms support a `{"slice":"U8"}` operand. An owned result uses `{"result":[<SuccessType>,<ErrorType>]}`, in that order. Either payload can have an exact record pin or another supported owned result descriptor. For authoring, `Result<Structure<pkg.Entry>,I32>` resolves to the corresponding result descriptor with an exact record pin. These descriptors preserve the existing scalar spellings in canonical signatures.

The structure declaration payload has the following logical fields.
Lists preserve order and use an empty list where a category has no entries.
The declaration's optional contract pin agrees with its row.

| Payload field | Logical type and constraints |
| --- | --- |
| `name` | Required qualified identifier. Each binding version and target scope can select one revision for the name. |
| `fields` | Required ordered list of entries `{name: Identifier, type: TypeDescriptor}`. Own names are unique. The descriptor is canonical for the edition and contains exact nested structure references where needed. |
| `parents` | Required ordered list `{name: Identifier, struct_impl_hash: Hash}`. Aliases are unique and do not collide with own fields. Parents must resolve, have an acyclic by-value graph and satisfy representation constraints. |
| `variants` | Optional closed-enum form. Its presence selects the declaration rules in [ADR-066](066-closed-enums.md). |
| `copy_policy` | Required enum `copyable` or `forbidden`. A `copyable` declaration requires all fields and parent subobjects to be copyable. |
| `cleanup` | Optional unqualified identifier naming an associated operation. Requires `copy_policy: forbidden`. |
| `resource` | Optional object `{field: Identifier, profile: ResourceProfile}`. The identifier names an own field. The initial `linux_file_descriptor` profile requires an `I32` field, forbidden copying, and cleanup. |
| `contract_hash` | Optional exact reference to a `structure` contract. Its presence and value agree with the row column. Validate the contract state signature against the resolved declaration. |

The logical shape derives from the ordered types of parent subobjects
followed by own fields. The declaration digest covers the canonical
declaration, including names and semantic pins. Layout and type selection
are separate from this logical identity.

| Table | Required fields and relationships |
| --- | --- |
| `structures` | `struct_impl_hash: Hash` is the primary key. `canonical_declaration: StructureDeclaration` holds the qualified name, ordered named logical fields, and exact semantic pins. `identity_hash: Hash` identifies the logical shape. An optional `contract_hash: Hash` references `contracts.contract_hash` and agrees with the declaration. An inline record member pins its logical `struct_impl_hash`. |
| `structure_layouts` | `layout_hash: Hash` is the primary key. `struct_impl_hash: Hash` references `structures`. The row contains `target_abi_profile: {abi: String, version: U64}` and `layout_descriptor: LayoutDescriptor`. |
| `structure_types` | `type_hash: Hash` is the primary key. `layout_hash: Hash` references `structure_layouts`. |
| `structure_bindings` | The primary key is `(version_hash: Hash, structure_name: String, target_abi_profile: TargetAbiProfile)`. `version_hash` references `versions`. `type_hash: Hash` references `structure_types`. The name and profile agree with the declaration and layout selected by the type. |

The unified binding requires all four columns. The selected manifest
contains the qualified name, complete ABI profile and type hash. Hash that
selection with the other roots, then stamp the resulting version on each
binding. Only the supplying package can bind its own name. An unselected
layout in the same catalog cannot replace the selected type, even if it
belongs to the same declaration. The lookup requires an exact ABI profile.

In the historical declaration-only profile, `STRUCTURE_BINDINGS` stores the required columns `version_hash: Hash` referencing `VERSIONS`, `name: QualifiedIdentifier`, and `struct_impl_hash: Hash` referencing `STRUCTURES`. The name equals the selected declaration's name. Optional `arch: String` and `os: String` are both absent for a portable selection, whose key is `(version_hash, name)`. They are both present for a target selection, whose key adds `arch` and `os`. One dimension can be empty to match any registered value in that dimension. At least one dimension is present and nonempty. The binding version digest covers structure selections alongside function selections.

In that profile an exact target selection takes precedence over either matching partial selection. Conflicting architecture-only and OS-only matches require an exact selection. The portable selection is the fallback. A function without a target constraint can author names through portable selections. A partially constrained function can use the selection for that dimension or the portable fallback. After authoring, the compiler uses the resolved pin. A target selection never alters an existing canonical reference.

State contract payloads use the existing `CONTRACTS` and `CONTRACT_RULES` columns. A state contract's canonical payload in `state_signature` has two required fields. `roles` is an ordered nonempty list of `{name: Identifier, shape: StateShape}` with unique names. `compatibility` is one of `static`, `runtime` or `disabled` and selects the explicitly requested compatibility analysis. `StateShape` is either a named-field view with canonical field paths and types, or an exact admitted structure reference. The sole role of a structure contract is `self`, described by a view when the owning structure hash is being constructed. A domain contract can declare several roles. Attach a role to an instance only if its fields and types meet that shape. New state rule kinds are `invariant` and `transition`, with required typed predicate and required check boundary from the table above. Invariant predicates read one state. Transition predicates can read `before` and `after` for each role. Predicates are pure and checked against the common state signature. Choose static compatibility by default at authoring. Use a separate edition-versioned hash domain for state contracts and rules, with the canonical state payload and sorted unique rule hashes identifying the contract. Existing function contract identities keep their canonical representation.

Add these operations to `apply_change_set`. `Reference` means an exact hash or a typed local ID resolved in the same batch. Own identifiers, constraints and payloads are checked before a revision is installed. The server computes canonical hashes, and clients never supply a replacement layout or derived proof record.

| Operation | Input and effect |
| --- | --- |
| `put_state_contract` | `id`, `kind` (`structure` or `domain`), `state_signature`, and ordered `rules` carrying the predicate and boundary. Returns a local exact contract identity. |
| `put_structure` | `id` and the canonical declaration inputs above, with references permitted. Computes a new exact declaration and its logical shape. |
| `put_structure_layout` | `id`, `structure: Reference`, `target_abi_profile: TargetAbiProfile`, and an optional list `fields` defaulting to empty. Each item names a unique field and supplies an ordered list of options for byte order or a nested layout reference. Derive and check the target layout. |
| `put_structure_type` | `id` and `layout: Reference`. Computes the type for that exact layout. |
| `bind_structure_type` | `name: QualifiedIdentifier`, `target_abi_profile: TargetAbiProfile`, `chosen_type: Reference`, and required nullable `expected_type: Hash?`. Select the local type for this name and ABI. A null expectation requires an absent binding. Otherwise the current type hash must match. |
| `bind_structure` | `name`, `structure: Reference`, required nullable `expected_structure: Hash?`, and optional `arch` and `os` strings defaulting to empty. Selects the exact declaration for this scope in the candidate version, requiring the expected current selection for that key. The replacement name agrees with the declaration. |
| `unbind_structure` | `name`, `expected_structure: Hash`, and optional `arch` and `os` strings defaulting to empty. Removes that scope's selection while preserving existing exact pins. |

In the unified profile, `bind_structure` and `unbind_structure` require a
target that determines one supported ABI profile. Binding by declaration
requires exactly one registered type for that declaration and profile.
When several types qualify, use `bind_structure_type` to select one
explicitly. In every case check the expected prior selection before
updating the candidate. A selected resource type still requires its own
checked cleanup binding.

Existing functions, contracts and binding operations author factories and ordinary functions that operate on structures. Resolve all local references in dependency order. Reject cyclic semantic definitions without an admitted recursive identity representation. A failed ChangeSet leaves the workspace revision unchanged. Every accepted change validates structure and call shape and derives required obligations, including those affected by a different structure revision. Verify and commit use the normal revision-scoped verifier. A failed required proof leaves the version unpublished. Reimport reproduces exact pins, proof context and target layout without trusting client-supplied derived data.

## Implementation order and acceptance

Use the ordinary transfer operation as the first end-to-end example.
The following is illustrative source notation. The initial managed
fixture holds `source`, `destination`, and `journal` in one region.

```text
Account { balance: I64 }             invariant self.balance >= 0
balance(account: &Account)          -> I64
deposit(account: &mut Account, amount: I64) -> Result<Unit, TransferError>
transfer(source: &mut Account, destination: &mut Account, amount: I64)
                                     -> Result<Unit, TransferError>
```

The operation rejects a negative amount, an amount above the available
balance, or a credit that would overflow. Success debits and credits
the exact amount. The sum comparison uses non-overflowing contract
arithmetic. In the managed fixture the journal operation must record
the same amount before publication. From balances 9 and 4, transferring
3 publishes balances 6 and 7 and one new journal entry. Repeating from
the original state with an injected journal failure leaves balances 9
and 4 and the old journal. A concurrent reader may observe either
admitted version on the success path. Mixed balances or a journal from
the other version are forbidden.

| Slice | Acceptance examples |
| --- | --- |
| Authoring and owned records | Create a structure and a state contract through MCP, bind its version name, and build a factory and reader. Dump and import in a fresh server. Reject a field type mismatch, missing exact pin, bad state signature, stale binding expectation, and a `copyable` declaration with a non-copyable field or parent. Verify that changing a field name or state contract changes the declaration identity, and callers pinned to the earlier revision preserve it. |
| Ordinary calls, discovery, and lifecycle | Verify ordinary calls with structure arguments in different positions and reject a dot or bound-method call in the adopting edition. Find both ordered signatures with the same multiset, reject extra and missing argument positions, retain duplicate-type multiplicity, and return original call order. Accept construction and projections from a dependency and reject writes through a plain shared borrow. On a failed factory, destroy only initialized parts in reverse order. A moved owner cleans up once. |
| Managed update and composition | Port the balance-transfer example to construct two `Account` values. A transfer checks debit bounds, unchanged total, and both account invariants. Add a journal component with a consistency rule in the managed fixture. Force failure before commit and verify that readers see both old balances and the old journal. Reject a direct component write that breaks an enclosing rule. |
| Observation and suspension | Run the bounds fixture with a callback after the first field write. Refuse the path that exposes an invalid interval even if return or rollback is valid. Exercise an unrelated callback with a proven disjoint footprint and reject a suspension that exposes staged state. |
| Inheritance | Use two parents with the same field name and a diamond. Check qualification, distinct base storage, parent and child obligations, and initialization and destruction traces. Reject a cycle, an implicit parent conversion, an ambiguous read and a conflicting inherited invariant. |
| Target and verification | Compile the acceptance packages through the normal server, compare supported C record layouts against a separate compiler, and verify provider reachability. A missing state proof reports the exact function, declaration, contract, failed boundary and affected path or role. Rebuild the deterministic dumps and preserve unaffected earlier package editions. |

## Alternatives and consequences

A class keyword could group storage and methods under one declaration. The decision gives structure revisions, function implementations and contracts independent identities. Ordinary calls cover both single-instance and multi-instance operations without assigning receiver priority. Tooling supplies discoverability rather than a second call syntax. Composition and verified domain updates still govern mutations that affect several instances.

Exact foreign class layouts, persistent object snapshots, virtual bases, arbitrary custom destruction, distributed transactions and general template constraint resolution require separate decisions.

## Automatic cleanup

### Decision

#### Declaration and binding

Store the optional cleanup operation and resource profile in the exact structure declaration. The row and payload contract references must agree. Follow the declaration, layout and type relations in [ADR-021](021-structures-and-data-layout.md).

| Payload field | Type and constraints |
| --- | --- |
| `name` | Required qualified identifier selected by the binding version's structure binding. |
| `fields` | Required ordered list of `{name: Identifier, type: TypeDescriptor}`. Member types are supported scalars or exact structure references of the form `{struct_impl_hash: Hash}`. |
| `parents` | Required ordered list of `{name: Identifier, struct_impl_hash: Hash}`. Each hash resolves to an exact parent. Field and parent names are distinct, and the by-value dependency graph is acyclic. The combined member list is nonempty. |
| `copy_policy` | Required enum `copyable` or `forbidden`. Copyable records require copyable members. Cleanup requires `forbidden`. |
| `contract_hash` | Optional exact structure contract reference. |
| `cleanup` | Optional unqualified identifier naming an associated operation of this structure. MCP `put_structure` accepts the same field. Omit it for structural cleanup alone. |
| `resource` | Optional object `{field: Identifier, profile: ResourceProfile}`. The identifier names one own field. The profile `linux_file_descriptor` requires an `I32` field, `copy_policy: forbidden`, and `cleanup`. MCP `put_structure` accepts this field. |

For a structure named `pkg.Resource` and `cleanup: "dispose"`, select
`pkg.Resource.dispose` through the declaring package's ordinary version
and target binding. The binding selects the exact `ImplHash`. The
provider is a synchronous, concrete source function defined by the
declaring package, with one ordinary parameter, an exclusive borrow of this exact structure revision, and a `Unit` result.
A unified interface can defer selection of the exclusive receiver. For example, its canonical prototype is
`(value: {"borrow":"exclusive","type":{"structure_name":"pkg.Resource"}}) -> Unit`.
Select the structure by its declaring version, name
and target ABI profile. Follow the bound type and layout to the declaration.
Its hash must equal both the concrete receiver's and the value's exact
declaration hash. Require the layout and resource profile to apply on this
target. Derive the release operation and its obligations from that declaration.
Missing or conflicting selections block publication and implicit destruction.
Neither the public nor the provided contract may impose an ordinary
precondition or a `safety_requires` rule. Implicit destruction has
no additional caller-supplied premises: it supplies an exclusive
borrow of a fully initialized owner. The provider must establish
all additional premises of operations in its body, including local
`unsafe` operations, under the checked edition's rules. Any admitted
native assumption remains explicit in evidence. A lexical block does
not supply a proof. A missing or incompatible selected provider prevents
native lowering. In the adopting edition, an undischarged required
safety check also blocks publication.

The cleanup operation name contributes to `StructImplHash`. The exact physical type selects the layout independently of the function signature. Keeping the implementation hash in the binding allows the provider's signature to pin the structure without a hash cycle. The operation body lives in `FUNCTIONS.canonical_body`.

#### Lifetime and release

A move transfers the cleanup obligation; it does not trigger cleanup
of the moved-out owner. When destruction of a fully initialized
owner begins, invoke its selected cleanup operation once with
exclusive access, then recursively destroy its components. A type
without an operation still destroys its initialized components.

| Case | Order in the adopting edition |
| --- | --- |
| Fully initialized owner | Owner's cleanup operation, if any; then own fields in reverse declaration order; then parent subobjects in reverse parent declaration order. |
| Construction ends before the complete owner exists | No owner cleanup operation. Destroy only components that finished initialization, in reverse order of completed initialization. |

On an ordinary early construction error, first destroy initialized
local parts in reverse order of completed initialization. Then destroy
still-owned input parameters in reverse signature declaration order.
Exclude moved parameters. Each live owner is destroyed exactly once,
with its established complete-value cleanup order. The incomplete root
has no cleanup call. For parameters a, b, c, d with b staged before a,
the error order is a, b, d, c. This rule adds no unwind, panic or
foreign disposal behavior.

Parent subobjects initialize in declaration order before own fields
in declaration order. A failure during nested construction applies
the same partial-initialization rule inside the failing component
before the containing construction unwinds. The cleanup order is a
language rule; it does not depend on target offsets or on the order
in which the backend drops physical fields. A fully initialized owned
component recursively follows its own language edition's cleanup
rules when an admitted compatibility profile composes the editions.

The existing edition `2.5.8.1.1` retains native Rust drop-scope
behavior for complete owners: the cleanup operation runs first,
then members are destroyed in layout declaration order, parents
before fields. Partial construction already cleans only the
initialized prefix in reverse initialization order. Do not silently
reinterpret legacy packages, reorder their observable cleanup, or
rewrite their signatures or identities. An adopting edition must
select the new cleanup ordering explicitly.

Direct moves of owned fields out of a structure with cleanup remain
invalid. A caller may use an operation that replaces a field with a
valid value. Process abort carries no cleanup guarantee.

Automatic cleanup is synchronous and has no ordinary failure result. An explicit consuming operation can report a result and update the owner's state before release. For a Linux descriptor, take the live descriptor, set the record to an empty state, then call close once. The automatic operation sees the empty state and skips release after either explicit outcome. Resource acquisition, ownership checks, and the meaning of the empty state belong to the resource API.

A synchronous cleanup operation is not necessarily non-blocking.
Where a coroutine can reach destruction, the compiler checks the
selected cleanup and all recursively destroyed components under the
coroutine's scheduling-effect bound on every reachable exit.
Reject a potentially thread-blocking cleanup on that coroutine
path; synchronous cleanup does not gain an implicit offload.
Give a blocking cleanup obligation to a suitable native owner
through an explicit transfer and settlement protocol.

#### Linux file descriptor ownership

The selected `linux_file_descriptor` profile ties the owner to the recorded
Linux x86-64 `openat`, `fcntl(F_DUPFD_CLOEXEC)`, and `close` boundaries. The native compiler checks the
selected wrapper implementation and its selected raw syscall primitive
against the syscall registry. A numeric descriptor in ordinary code is
copyable. The exact record owns the affine capability and moves it with its
value. The native representation stores the descriptor in one private
`I32` field. A hidden constructor and release operation are available only
to generated code for the declaring package. The other fields are accessible
inside that package. An arbitrary scalar or C aggregate cannot initialize a
live owner. The existing C ABI by-value checks exclude noncopyable records.

- `resource::acquire(record::pkg::Resource { ... }, unsafe { syscalls::openat(...) })` supplies all ordinary initializers and omits the resource field. Acquisition also accepts `syscalls::fcntl(fd, 1030u32, 3u64)` in the unsafe block, with a literal descriptor 0, 1, or 2. This fixed command duplicates the descriptor with close-on-exec. The compiler evaluates the other initializers before the syscall. On a nonnegative result, it creates exactly one live owner. A negative result is returned as `Err(I64)`, with no owner.
- `resource::get(&owner)` borrows the owner and returns a copy of the numeric descriptor. The copy conveys neither ownership nor authority to release the descriptor. Unsafe code that invokes descriptor operations is responsible for preserving the owner's contract.
- `resource::release(&mut owner, |fd| unsafe { linux::syscalls::close(fd) })` requires exclusive access and the authority of the declaring package. The compiler validates that the closure calls the exact close boundary on its own parameter. It clears the stored ownership state before invoking that call. An already empty owner returns zero and performs no syscall.

The resource profile requires a cleanup body consisting of an unconditional
`resource::release(self, ...)` statement or an equivalent result-discarding
`let _` statement. This associated provider is callable only by destruction.
The explicit consuming release operation can map the raw close result for
its caller. The empty state prevents its destructor from issuing a second
close, including when a close reports an error.

```mermaid
stateDiagram-v2
    [*] --> Live: Recorded acquisition succeeds
    [*] --> [*]: Recorded acquisition fails
    Live --> Live: Move owner or read descriptor
    Live --> Empty: Take descriptor and attempt recorded close
    Empty --> [*]: Drop without another close
```

The check is structural and is part of native lowering. It relies on the
recorded operating-system semantics, exact call selection, and Rust's
enforcement of field privacy and moves. The formal verifier does not yet
prove arbitrary resource predicates, track logical tokens through all
control-flow and alias paths, or model implicit resource cleanup calls.

### Example

The source implementation of `stdlib.io` uses this canonical Linux declaration. The bound operation is `stdlib.File.dispose` with an explicitly safe `(self: &mut File) -> Unit` signature.

```json
{
  "name": "stdlib.File",
  "fields": [{"name": "fd", "type": "I32"}, {"name": "access", "type": "U8"}],
  "parents": [],
  "copy_policy": "forbidden",
  "cleanup": "dispose",
  "resource": {"field": "fd", "profile": "linux_file_descriptor"}
}
```

### Implementation and limits

The adopting edition is not implemented. Before release, cover full
and partial construction with distinguishable effects from an owner,
two own fields and two parent subobjects. Check the legacy and new
traces independently, including failure in a nested initializer,
early return, moved owners, and explicit release followed by implicit
cleanup. Reject providers with caller preconditions and providers that
cannot establish their own required safety premises. Run the tests
through authoring, commit or the applicable negative check, fresh
import and native builds at O0 and O3.

The [native integration test](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/build/server/tests/structure_cleanup_target.py) saves and imports a package and exercises a real Linux descriptor through an owner move, a nested owner, an early return, and explicit close on success and failure. It also checks reachability of the cleanup provider through a C ABI export. The descriptor path still lacks general verification of automatic cleanup. [Static record cleanup](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/reports/implementation-070-static-cleanup.md) checks a separate closed set of non-resource owners and associated scheduling contracts. The [resource ownership test](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/build/server/tests/resource_ownership_target.py) checks that foreign callers can read the descriptor number and cannot forge, modify, or prematurely release a file owner. The earlier `stdlib.io` release retains its native owner.
