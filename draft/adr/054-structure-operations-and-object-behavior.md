# ADR-054 — Define structure operations and object behavior

- **Status** — Proposed
- **Date** — 2026-11-30
- **Scope** — Structure authoring, receivers and methods, initialization and cleanup, invariant boundaries, composition and inheritance, and explicit dynamic dispatch
- **Related decisions** — [Exact implementations](020-immutable-objects-and-implhash-calls.md) · [Structure layout](021-structures-and-data-layout.md) · [State contracts](026-structure-contracts-and-invariant-verification.md) · [Structure projection](028-structure-relational-projection.md) · [Verification obligations](029-caller-scoped-verification-obligations.md) · [MCP authoring](031-llmlang-server-mcp-package-authoring.md) · [Memory model](052-ownership-and-memory-model.md) · [Tasks and local storage](053-threads-coroutines-and-local-storage.md)
- **Design sources** — [RT-12 inheritance and composition](../../research/packages-and-ecosystem/RT-12/STRUCTURE-INHERITANCE-COMPOSITION-AND-TEMPLATE-SPECIALIZATION.md) · [RT-20 invariant composition](../../research/toolchain-and-collaboration/RT-20/STRUCTURE-CONTRACTS-AND-ATOMIC-COMMIT-VERIFICATION.md) · [RT-04 callback observation](../../research/language-design/RT-04/RT-04-CALLBACK-CONTRACT-INVARIANT-2026-11-25.md) · [RT-04 conformance ownership](../../research/language-design/RT-04/RESEARCH-SCENARIO-71-INTERFACE-IMPLEMENTATION-OWNERSHIP-AND-COHERENCE.md) · [RT-05 bound receiver state](../../research/semantic-representation/RT-05/RT-05-STATEFUL-BOUND-METHOD-2026-11-25.md)

## Context

The accepted architecture already defines structure data, target layout, exact declaration references and state contracts. LLMLang still needs authoring and execution rules for creating and updating instances, associating functions with a receiver, and selecting behavior from an instance at runtime. The current balance-transfer example represents state with scalars. It provides a workload for demonstrating the complete path with real structure instances.

A structure declaration describes state. An operation contract describes a call, including effects and its result. A state contract describes validity and legal transitions for one structure or a domain of related instances. The same object model serves plain records and structures that expose a class-like API.

## Proposal

### Structure declarations and field access

A structure revision declares ordered named fields, an optional state contract, representation requirements, and any ordered parent subobjects. A value has the exact revision named by its type reference. A field access names a field of that revision, including its parent path when needed. The compiler determines layout for the build target. Runtime field access and ABI lowering use that layout independently of the syntax of the access.

A structure can expose its fields or reserve representation access to its defining package. A package-private representation permits external code to hold, move and borrow an instance under its normal ownership rules. Only the owner can construct it from its fields, destructure it, or project those fields. The owner can expose qualified operations or verified views. Exact hash references and importing a dump give no additional source access. A public C representation exposing those fields cannot be used as the opaque ABI for a restricted representation. A compatible C adapter may expose an opaque handle instead.

Any permitted mutation, including a field write outside a receiver method, creates the same applicable state obligations. Visibility does not discharge a proof or authorize a write. A field projection requires a suitable borrow or ownership right. A shared receiver permits writes only through declared interior-mutability abstractions whose synchronization, effects and state obligations are checked. [Structure contract study](../../research/toolchain-and-collaboration/RT-20/STRUCTURE-CONTRACTS-AND-ATOMIC-COMMIT-VERIFICATION.md)

### Operations, method lookup, and callable receivers

A method is an ordinary LLMLang function with an explicit first parameter named `self`. Supported receiver modes are shared borrow, exclusive borrow, and by-value ownership. A shared receiver reads under its permission, an exclusive receiver permits mutation, and a by-value receiver moves ownership into the call. The same checker handles visibility, lifetimes, effects and transfers for a method and an ordinary function. A static operation, including a factory, has no receiver.

Use the convention `<package>.<local-structure-name>.<operation>` for a version-selected public structure operation. Resolve `Type::operation(...)` through this qualified name and its normal binding. Resolve `value.operation(...)` from the receiver's exact declaration, the owning package's selected operation catalog, and the spelling of the operation. The selected provider must have a first parameter with exactly that structure revision and a compatible receiver mode. Evaluate the receiver once, then the remaining arguments in source order. The dot form supplies a checked borrow or move according to the selected signature. An explicit qualified call can supply it directly. Conflicting candidates, missing providers, and attempts to use a mode with insufficient permissions are diagnostics.

For the first edition, operation names have one declared callable shape per selected version and target. There is no lookup through parent methods, argument overloading, field-to-method fallback, or implicit conversion of a receiver to a parent. A parent operation can be called explicitly on a checked parent projection. A structure can delegate an operation to a component by writing an ordinary function. For a name-bound call, select the target through the existing binding. A direct hash-pinned call remains subject to the normal platform-independence rule.

Lower dot and qualified calls to the same typed call with an explicit receiver. Preserve the exact selected `ImplHash` and applicable required contract. Derive call obligations from the source and store them in the existing verification relations. For every mutation, independently derive the affected state obligations. A structure identity has no dependency on the implementations of its methods. Methods can pin the structure revision without creating a hash cycle.

A bound method is an explicit callable value combining the selected code and the actual borrowed or owned receiver. Its lifetime, aliasing, and ability to be copied or moved follow those of the capture. A compilation cache may key code separately from its environment. Any future persistent bound receiver must preserve its captures and their shared location relationships, and requires a separately specified runtime snapshot format. [Receiver state study](../../research/semantic-representation/RT-05/RT-05-STATEFUL-BOUND-METHOD-2026-11-25.md)

### Construction, ownership, and destruction

Field construction uses a private partially initialized place. Evaluate parent initialization first in declared parent order, then own field initialization in field declaration order. Reject duplicate, missing, or out-of-order initializers. Parent initialization is explicit. It can move an already initialized value from a parent factory into the parent's distinct subobject, including when the parent's fields are private to another package. An initialized field can be used by later initializers when the access is valid. Initialized subobjects are tracked individually. An incomplete receiver cannot escape, be used for an ordinary method call, or become visible to a callback. Publish a new instance only after its required contracts have been established.

The ordinary factory is a function returning the structure or a fallible result. Successful construction establishes the invariant before the value crosses the factory boundary. On failure, destroy only initialized parts in reverse order. At ordinary destruction, release own fields in reverse declaration order, then parents in reverse declaration order. Component destruction is recursive. A move transfers ownership of the complete value and its cleanup obligations. Copy is permitted only if every field and parent is copyable and neither the declaration nor an inherited rule forbids copying. Shared borrows preserve their referents when copied. An exclusive borrow transfers its permission when moved.

Release of non-memory resources belongs to their owned types. Use explicit consuming operations such as `close(self)` for fallible or suspending teardown. An owning field can supply already-defined automatic cleanup; this proposal chooses structural drop for records and defines no arbitrary record-wide automatic hook. An edition that adds a custom hook must specify its signature, effects, identity and once-only interaction with structural drop. Structural drop completes before thread or task completion where their lifecycle specifies cleanup.

### Invariants, operation effects, and publication

The checker computes the write footprint through direct access, checked aliases, nested projections, receiver calls, and imported effects. A change to a field can affect the instance's contract, a component or parent contract, and a relation owned by an enclosing structure or registered domain. For a managed domain, the owner establishes a finite, typed mapping of contract roles to live instances at admission. The runtime tracks the active domain rules associated with each participating place, and the checker consults that relationship before it authorizes a write. A write into a managed instance must use the domain's update protocol. An unknown effect that might access managed state conservatively includes all reachable affected places or is rejected when the obligations cannot be established. Unknown foreign code may observe any place its declared effects allow.

Use the following boundaries. A rule due at a later boundary remains subject to every earlier observation of its affected state. A transition is checked over the entry and published state of the declared interval. Construction establishes validity without assuming a valid before-state.

| Boundary | Required behavior |
| --- | --- |
| `write` | Establish the applicable invariant after the individual write. A transition rule admitted at this boundary uses the old and new state for that write. |
| `operation_exit` | Allow temporary private inconsistency. At an observable return, both success and error must expose valid state. At any earlier exposure, establish the applicable invariant first. |
| `transaction_commit` | Stage updates to all affected managed places. Verify preconditions, transition rules, invariants and the selected outcome. On failure discard the candidate. On success publish the complete update as one observable change. Earlier exposure still requires a valid state. |

An exposure includes returning a value or reference, giving a callback an alias, publishing through shared synchronization, or suspending with an alias accessible from another task. A verified effect that cannot access the affected state allows unrelated operations during private staging. In the first transaction implementation, stage data in an owned candidate and protect the managed public region through its synchronization boundary. Readers see one whole version. No lock or tentative managed reference crosses suspension. Reject overlapping or nested managed transactions and callback reentry into the transaction in this slice. Cells shared or addressed through native pointers require an explicit admissible synchronization and rollback contract. Delay irreversible effects until successful publication. A later failure cannot make an earlier observation valid retroactively. [Callback observation counterexample](../../research/language-design/RT-04/RT-04-CALLBACK-CONTRACT-INVARIANT-2026-11-25.md)

The initial managed-region API has three operations. Admission takes ownership of the initial values and an explicit mapping from each required role to a place. It establishes domain validity before producing the managed handle. A read supplies a shared read-only view of one published version for the bounded duration of a callback. An update supplies exclusive access to a private candidate for a non-suspending operation. Neither view can escape its callback. The first slice stages only values whose state can be copied without duplicating resource ownership or causing effects. A candidate never shares mutable backing storage with the published state. Resources that cannot be safely staged require an admitted update strategy before use in a managed region.

Apply ADR-026's compatibility policy. A contradiction is rejected. An unknown compatibility result requires its explicit supported policy. Runtime compatibility, when allowed, checks the proposed operation's actual predicates before publication. Disabling the separate compatibility analysis does not skip any individual invariant or transition obligation. A proof timeout or unsupported required obligation blocks publication under the existing verifier policy. Managed execution commit and MCP package publication are separate boundaries. The first controls live values. The second admits an immutable version after validating its implementation and evidence.

### Composition, inheritance, and specialization

Composition uses ordinary named fields. Each embedded object retains its exact type, ownership, contract, and cleanup. The enclosing structure may add a rule that refers to component fields. A component update checks every applicable enclosing rule. By-value cycles are rejected because they have no finite layout. Supported reference cycles follow the ownership rules and must separately satisfy representability and exact dependency rules.

Inheritance composes ordered named parent subobjects. Each parent entry gives a unique alias in the child, a pinned parent revision, and a distinct path. The inheritance graph is acyclic. A diamond has two base subobjects identified by their paths. A child can add fields and rules while preserving each parent's guarantees. An own field cannot redefine an inherited field. An inherited name with one matching path can be used without qualification. An ambiguous name requires a parent-qualified path, for example `value.left.base.id`. Contracts refer to fully resolved paths so obligations remain separate for each subobject even if their predicates are textually equal. Parent initialization and destruction follow the ordering above.

Nominal access and representation are checked separately. Inheritance supplies explicit parent projections and no implicit subtype coercion, method override, or foreign class ABI. An explicit borrow of a parent subobject preserves the complete object's applicable obligations and permissions. The parent alias is not a movable base object. Taking an independent owned parent value requires an explicit valid construction or conversion. Multiple inheritance initially uses LLMLang layout. Foreign class layout and C++ virtual-base semantics require their own ABI design.

Concrete type arguments select a structure specialization by exact identity. An admitted specialization retains template-level contracts and can add compatible obligations. Full or partial specialization candidates from RT-12 require explicit selection of the chosen specialization, with no implicit most-specific search. General constraints, canonical template declarations, and their instantiation rules remain part of the type-system work. Retain the rules of the selected edition for function generic inference. [RT-12 candidate](../../research/packages-and-ecosystem/RT-12/STRUCTURE-INHERITANCE-COMPOSITION-AND-TEMPLATE-SPECIALIZATION.md) · [Parametric functions](046-generic-user-functions.md)

### Explicit dynamic protocols

A protocol is a versioned set of named callable slots with receiver modes, exact callable signatures, and public operation contracts. Ordinary package bindings still select providers independently of object identity at build time. A dynamic handle combines one receiver and one exact admitted protocol implementation for that receiver. This makes provider selection per value. Inheritance supplies no protocol implementation by itself.

A protocol slot accepts an explicit `Self` receiver placeholder under its shared, exclusive or owning mode. The initial protocol subset permits `Self` only in the receiver, uses concrete other types, and allows no generic slots. A protocol implementation selects exactly one platform-independent function for each slot. Substitute its concrete structure revision for `Self` at verification. Check signature and effects, prove the provided operation contract refines the slot contract, and prove applicable receiver state obligations. A public slot contract can refer to the concrete other arguments, result and allowed receiver effects. It cannot name fields from an implementation-specific representation. Reject a provider that strengthens a public precondition or weakens its guarantees. A protocol that needs a joint, multi-operation state promise requires an explicit admitted state contract in the relevant design. The initial gate covers separately specified slots. Platform-specific adaptation can occur through ordinary target-selected bindings called by the portable provider.

Construct a dynamic handle explicitly from a receiver and a named or hash-pinned protocol implementation in the admitted dependency closure. Explicit construction selects the implementation even when several are available. There is no silent structural conformance or discovery by link order. A handle borrows or owns its receiver. A shared view can invoke only shared slots. An exclusive view may reborrow or invoke exclusive slots. An owning slot consumes an owning handle, and all other views obey ordinary lifetime and alias checks. Dispatch passes the actual receiver to the exact method selected from the handle. The compiler may lower the handle to native data and a slot table for a single build. Their addresses and offsets do not enter SPG identities. An exported C ABI uses a separately checked adapter and opaque handle.

Calling a dynamic slot records the exact protocol, slot and required contract in the verified context. Reachability includes all slot providers for protocol implementations that can flow to the call in the admitted build, conservatively when necessary. Admit each reachable protocol implementation and use one existing call compatibility obligation per candidate exact provider, scoped to the protocol revision and implementation identity. A reachable call with no eligible provider is an error. The build retains only the provider, protocol, and receiver metadata reachable from the selected roots. A changed provider yields a new protocol implementation identity and invalidates evidence that depends on it. A dynamic call proves only the admitted slot guarantee without further knowledge of the receiver. [Explicit conformance research](../../research/language-design/RT-04/RESEARCH-SCENARIO-71-INTERFACE-IMPLEMENTATION-OWNERSHIP-AND-COHERENCE.md) · [Dispatch identity study](../../research/semantic-representation/RT-05/RT-05-GUARDED-DISPATCH-IDENTITY-2026-11-25.md)

### SPG and authoring

Use the existing signature, function, binding, structure and contract tables for the static slice. A canonical function signature or body identifies each resolved structure by an exact declaration reference. References authored by name resolve once under the candidate version. The exact references are serialized in the canonical text using the edition's grammar. The function body remains source text. The compiler derives typed access and call metadata and rebuilds obligations on import. All structural pins enter the appropriate identity and dependency closure.

The proposed structure declaration payload has these complete logical fields. Lists preserve order and use an empty list where a category has no entries. The declaration's separate `type_hash` and optional `contract_hash` columns retain the meaning in ADR-028.

| Payload field | Logical type and constraints |
| --- | --- |
| `name` | Required qualified identifier. It is unique among selected structure names in its package version. |
| `fields` | Required ordered list of entries `{name: Identifier, type: TypeDescriptor}`. Own names are unique. The descriptor is canonical for the edition and contains exact nested structure references where needed. |
| `parents` | Required ordered list `{name: Identifier, struct_impl_hash: Hash}`. Aliases are unique and do not collide with own fields. Parents must resolve, have an acyclic by-value graph and satisfy representation constraints. |
| `field_access` | Required enum `open` or `owner`. Effective access at a projected path must satisfy each restricted declaration on the path. |
| `copy_policy` | Required enum `structural` or `forbidden`. Parent prohibitions propagate. |
| `contract_hash` | Optional exact reference to a `structure` contract. Its presence and value agree with the row column. Validate the contract state signature against the resolved declaration. |

The type row derives ordered member types from parent subobjects followed by own fields and stores the representation requirements. Structural identity excludes names and contracts. The declaration hash includes the derived type hash, canonical payload and its semantic pins. Concrete type identity used by operations includes the exact declaration reference. Version-selected structure names use existing `STRUCTURE_BINDINGS`. The version binding digest covers these selections as well as its ordinary function selections. A layout is derived for the build target and validated on reuse.

State contract payloads use the existing `CONTRACTS` and `CONTRACT_RULES` columns. A state contract's canonical payload in `state_signature` has two required fields. `roles` is an ordered nonempty list of `{name: Identifier, shape: StateShape}` with unique names. `compatibility` is one of `static`, `runtime` or `disabled` and selects the explicitly requested compatibility analysis. `StateShape` is either a named-field view with canonical field paths and types, or an exact admitted structure reference. The sole role of a structure contract is `self`, described by a view when the owning structure hash is being constructed. A domain contract can declare several roles. Attach a role to an instance only if its fields and types meet that shape. New state rule kinds are `invariant` and `transition`, with required typed predicate and required check boundary from the table above. Invariant predicates read one state. Transition predicates can read `before` and `after` for each role. Predicates are pure and checked against the common state signature. Choose static compatibility by default at authoring. Use a separate edition-versioned hash domain for state contracts and rules, with the canonical state payload and sorted unique rule hashes identifying the contract. Existing function contract identities keep their canonical representation.

The dynamic dispatch slice adds the following logical tables. All listed columns are required. `Hash` is an exact digest in the corresponding row's domain. Payload lists are canonical, and slot maps are stored in protocol slot order.

| Table and key | Columns and constraints |
| --- | --- |
| `PROTOCOLS`, PK `protocol_hash: Hash` | `name: QualifiedIdentifier` and `slots: List<{name: Identifier, function_signature_hash: Hash, public_contract_hash: Hash}>`. The list is nonempty and slot names are unique. The signature references `FUNCTION_SIGNATURES` and uses the restricted receiver placeholder. The public contract references a function contract in `CONTRACTS` and is type-checked in that slot context. Hash the canonical name and slots under the edition's protocol domain. |
| `PROTOCOL_IMPLEMENTATIONS`, PK `protocol_impl_hash: Hash` | `protocol_hash: Hash` FK to `PROTOCOLS`, `struct_impl_hash: Hash` FK to `STRUCTURES`, and `providers: List<{slot: Identifier, impl_hash: Hash}>`. Each protocol slot occurs exactly once. Each provider references `FUNCTIONS` and must satisfy callable, contract and target-scope checks. The protocol, receiver and provider list determine the protocol-implementation hash. |

Protocol identities are referenced explicitly. The initial slice adds no implicit type-to-protocol catalog or version-dependent provider search. Include transitive slot and provider pins in import, reachability and verification. Use a versioned package-format extension for these tables and keep old readers on the formats they support. New authoring syntax and semantic checks are gated by the language edition. Existing scalar and structure rows keep their table framing.

Add these operations to `apply_change_set`. `Reference` means an exact hash or a typed local ID resolved in the same batch. Own identifiers, constraints and payloads are checked before a revision is installed. The server computes canonical hashes, and clients never supply a replacement layout or derived proof record.

| Operation | Input and effect |
| --- | --- |
| `put_state_contract` | `id`, `kind` (`structure` or `domain`), `state_signature`, and ordered `rules` carrying the predicate and boundary. Returns a local exact contract identity. |
| `put_structure` | `id`, canonical declaration inputs as listed above with references permitted, and `representation_requirements` as the edition's validated representation descriptor. Computes the type row and a new exact declaration. It does not bind the name. |
| `bind_structure` | `name`, `structure: Reference`, and required nullable `expected_structure: Hash?`. Selects the exact declaration in the candidate version, requiring the expected current selection. The replacement name agrees with the declaration. |
| `unbind_structure` | `name` and `expected_structure: Hash`. Removes that selection while preserving existing exact pins. |
| `put_protocol` | `id`, qualified `name`, and ordered `slots` as above. Supply canonical signature strings and public contract references. The server computes signature identities and returns the protocol identity. |
| `put_protocol_implementation` | `id`, `protocol: Reference`, `structure: Reference` and the total `providers` map. Computes the implementation identity, with each provider referenced by local ID or exact hash. |

Existing functions, contracts and binding operations author factories and receiver functions. Resolve all local references in dependency order. Reject cyclic semantic definitions without an admitted recursive identity representation. A failed ChangeSet leaves the workspace revision unchanged. Every accepted change validates structure and call shape and derives required obligations, including those affected by a different structure or protocol revision. Verify and commit use the normal revision-scoped verifier. A failed required proof leaves the version unpublished. Reimport reproduces exact pins, proof context and target layout without trusting client-supplied derived data.

## Implementation order and acceptance

Use the ordinary transfer operation as the first end-to-end example.
The following is illustrative source notation. The initial managed
fixture holds `source`, `destination`, and `journal` in one region.

```text
Account { balance: I64 }             invariant self.balance >= 0
Account.balance(self: &Account)      -> I64
Account.deposit(self: &mut Account, amount: I64) -> Result<Unit, TransferError>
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
| Authoring and owned records | Create a structure and a state contract through MCP, bind its version name, and build a factory and reader. Dump and import in a fresh server. Reject a field type mismatch, missing exact pin, bad state signature, and stale binding expectation. Verify that changing a field name or state contract changes the declaration identity, and callers pinned to the earlier revision preserve it. |
| Receivers and lifecycle | Add a verified mutator and compare the dot and explicit forms against the same call obligation. Reject mutation through a shared receiver and a field projection through package-private representation from a non-owner. On a failed factory, observe reverse cleanup only for initialized fields. Move a resource-containing record and observe each owned cleanup once. |
| Managed update and composition | Port the balance-transfer example to construct two `Account` values. A transfer checks debit bounds, unchanged total, and both account invariants. Add a journal component with a consistency rule in the managed fixture. Force failure before commit and verify that readers see both old balances and the old journal. Reject a direct component write that breaks an enclosing rule. |
| Observation and suspension | Run the bounds fixture with a callback after the first field write. Refuse the path that exposes an invalid interval even if return or rollback is valid. Exercise an unrelated callback with a proven disjoint footprint and reject a suspension that exposes staged state. |
| Inheritance | Use two parents with the same field name and a diamond. Check qualification, distinct base storage, parent and child obligations, and initialization and destruction traces. Reject a cycle, an implicit parent conversion, an ambiguous read and a conflicting inherited invariant. |
| Dynamic dispatch | Construct two handles for the same protocol using distinct instances. Verify provider and receiver selection, mutate one and distinguish shared from independent receiver state. Reject an incomplete slot map, a stronger provider precondition, and an attempt to call an exclusive slot through a shared view. Change a provider and verify identity and evidence invalidation. |
| Target and verification | Compile the acceptance packages through the normal server, compare supported C record layouts against a separate compiler, and verify provider reachability. A missing state proof reports the exact function, declaration, contract, failed boundary and affected path or role. Rebuild the deterministic dumps and preserve unaffected earlier package editions. |

## Alternatives and consequences

A class keyword could package storage, privacy and methods under one syntax. The proposal gives each mechanism a checkable contract and an independent identity. Ordinary calls remain sufficient for static object behavior. Composition and verified domain updates support cases that cross several receivers. Explicit dynamic handles cost a checked receiver and dispatch descriptor per value. They allow alternate providers without making class inheritance a global selection rule. Phase validation independently for owned structures, stateful updates, inheritance and dynamic dispatch.

Exact foreign class layouts, persistent object snapshots, virtual bases, arbitrary custom destruction, distributed transactions and general template constraint resolution require separate decisions.
