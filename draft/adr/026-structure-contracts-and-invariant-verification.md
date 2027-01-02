# ADR-026 — Structure contracts and invariant verification

- **Status** — Accepted
- **Accepted** — 2026-11-26
- **Date** — 2026-11-26
- **Decision owners** — LLMLang project
- **Related features** — [F-REQ-003–006 and F-LANG-006–012](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/FEATURE-REGISTRY.md)
- **Scope** — Structure and domain contracts, invariant preservation, and state check boundaries.

## Context

Several functions may create or modify values of the same structure. Some operations must update multiple related values before their result is consistent. LLMLang needs a declaration shared by those functions that describes valid state, legal transitions, and when each check is due. This decision draws on the [structure contract model](../../research/toolchain-and-collaboration/RT-20/STRUCTURE-CONTRACTS-AND-ATOMIC-COMMIT-VERIFICATION.md) and the [inheritance and composition model](../../research/packages-and-ecosystem/RT-12/STRUCTURE-INHERITANCE-COMPOSITION-AND-TEMPLATE-SPECIALIZATION.md).

## Decision

For a local managed operation bind each domain role to its physical component path under the selected layout. Check admission on the initial state and each due publication rule against the actual staged candidate and previous state. A failed edit or failed publication retains the previous state. A scoped read observes one publication. Several reads need a separate exclusion argument to refer to one state.

1. **Attach behavioral contracts to structure declarations.** A contract can define invariants over fields and related managed instances, permitted transitions, and when to check each invariant. An invariant is a predicate that must hold at its applicable check boundary. A domain contract can express rules spanning several structures, such as agreement between a balance and its transaction history. External assumptions such as service availability belong in operation or interaction contracts.
2. **Check both the operation and its affected structures.** An ordinary function may update several structures where ownership, borrowing, and authority permit. Verify the function's own preconditions, postconditions and effects alongside the applicable structure obligations. Field visibility and invariant verification serve separate purposes. Establish applicable invariants before exposing a newly constructed instance as valid.
3. **Combine applicable invariants and retain their provenance.** All obligations that are due must hold together. Reject proven contradictions. If static compatibility analysis is inconclusive, reject by default. A contract may explicitly request runtime compatibility checking or disable compatibility analysis where the supported profile permits it. Individual invariant obligations still apply. Equivalent declarations remain independently traceable and may share proof evidence when equivalence and evidence applicability are established.
4. **Allow explicit deferral and verify before atomic publication.** A contract may defer a check to an explicit boundary, such as return from a function, completion of an enclosing operation, or commit of a managed-state transaction. A deferred violation may exist in private preparation state. Any applicable invariant must hold whenever that state can be observed through a callback or by a concurrent reader. Use conservative dependency analysis to identify all affected obligations, including cross-structure rules. At a transaction commit, publish the entire verified change or keep the preceding state. Stage irreversible external effects until verification succeeds in the default profile. Atomicity across external systems requires a separate protocol.
5. **Preserve guarantees through structure composition.** When a profile supports inheritance, a child satisfies all inherited guarantees and may add compatible obligations. An embedded component retains its own contract, and its enclosing structure may add relationships involving that component. A template contract applies to every specialization, which may add compatible requirements while preserving the template guarantees.

The diagram illustrates a multi-structure update at a transaction boundary. A bank transfer can prepare changes to two balances and a transaction record in private. Publication requires the account invariants, the domain consistency rule, and the operation contract to hold together.

```mermaid
flowchart LR
    U["Prepare changes privately"] --> D["Find affected contract obligations"]
    C["Operation, structure, and domain contracts"] --> D
    D --> V{"Required checks pass?"}
    V -->|Yes| P["Publish the complete managed-state change"]
    V -->|No| R["Keep the preceding state"]
```

### Shared contract storage

Extend the existing `CONTRACTS` and `CONTRACT_RULES` relations from ADR-027. Add `contract_kind` with values `function`, `structure`, and `domain`. Function rules are checked against their exact subjects under ADR-037. Structure and domain contracts use a `state_signature` that declares the names and types of the state variables used by their rules. A structure contract can declare `self` by its required named fields and their types, so its hash can be computed before the owning `StructImplHash`. Validate that requirement against the declaration at attachment time. Apply the same acyclic dependency requirement to any other state variables.

Store normalized invariant and transition rules in `CONTRACT_RULES` with a typed predicate and a check boundary where required by the profile. A transition predicate can refer to the before and after state declared by the profile. Use the [contract identity rules](037-scalar-contract-language.md#contract-identity-and-attachment). State contract identity includes kind, owning language definition, state signature, and sorted unique rule hashes. Rule identity includes kind, typed predicate, and any check boundary. Preserve clause provenance according to ADR-026.

Each declaration has at most one directly attached contract of kind `structure`. That contract can contain multiple rules. Inherited, embedded, specialized, and domain obligations continue to apply through the relevant SPG relations under ADR-026. A domain contract can cover several structures.

### Invariants, operation effects, and publication

The checker computes the write footprint through direct access, checked aliases, nested projections, ordinary calls, and imported effects. A change to a field can affect the instance's contract, a component or parent contract, and a relation owned by an enclosing structure or registered domain. For a managed domain, the owner establishes a finite, typed mapping of contract roles to live instances at admission. The runtime tracks the active domain rules associated with each participating place, and the checker consults that relationship before it authorizes a write. A write into a managed instance must use the domain's verified update operation. An unknown effect that might access managed state conservatively includes all reachable affected places or is rejected when the obligations cannot be established. Unknown foreign code may observe any place its declared effects allow.

The native composed mutation profile covers a single literal `I64` assignment to a scalar field of a directly embedded record or explicitly named parent subobject through an exclusive structure parameter. The structure and all its components are copyable. The prover uses the conjunction of the exact enclosing and component invariants as the operation entry state. The updated path receives the literal and all other fields retain their entry values. A named parent field can also be written through one local mutable borrow, when the body consists solely of the borrow binding and one or two literal assignments through it. The verifier resolves the assignment to the same exact path and applies the same rules. Each due invariant is checked at its declared write or operation-exit boundary. Two direct literal writes can target fields of the same named parent subobject. Two simultaneously held exclusive scalar loans may each write one literal `I64` when their paths start at distinct named parents, and every component of either path is an explicit parent. At each write, check the write rules of the enclosing record and of the parent subobjects on the written path. A write rule observes the states immediately before and after each assignment. An operation-exit rule observes the entry state and the final state. A write through named parent subobjects checks each transition rule belonging to the enclosing structure or to a parent on the written path. Each rule uses the before and after states of its declared write or operation-exit boundary and receives a separate proof outcome. A transition outside this scope leaves the required proof unsupported. Failure reports the root and component revision, exact path, and the witnessed states before and after the write.

Use the following boundaries. A rule due at a later boundary remains subject to every earlier observation of its affected state. A transition is checked over the entry and published state of the declared interval. Construction establishes validity without assuming a valid before-state.

| Boundary | Required behavior |
| --- | --- |
| `write` | Establish the applicable invariant after the individual write. A transition rule admitted at this boundary uses the old and new state for that write. |
| `operation_exit` | Allow temporary private inconsistency. At an observable return, both success and error must expose valid state. At any earlier exposure, establish the applicable invariant first. |
| `transaction_commit` | Stage updates to all affected managed places. Verify preconditions, transition rules, invariants and the selected outcome. On failure discard the candidate. On success publish the complete update as one observable change. Earlier exposure still requires a valid state. |

An exposure includes returning a value or reference, giving a callback an alias, publishing through shared synchronization, or suspending with an alias accessible from another task. A verified effect that cannot access the affected state allows unrelated operations during private staging. In the first transaction implementation, stage data in an owned candidate and protect the managed public region through its synchronization boundary. Readers see one whole version. No lock or tentative managed reference crosses suspension. Reject overlapping or nested managed transactions and callback reentry into the transaction in this slice. Cells shared or addressed through native pointers require an explicit admissible synchronization and rollback contract. Delay irreversible effects until successful publication. A later failure cannot make an earlier observation valid retroactively. [Callback observation counterexample](../../research/language-design/RT-04/RT-04-CALLBACK-CONTRACT-INVARIANT-2026-11-25.md)

The initial managed-region API has three operations. Admission takes ownership of the initial values and an explicit mapping from each required role to a place. It establishes domain validity before producing the managed handle. A read supplies a shared read-only view of one published version for the bounded duration of a callback. An update supplies exclusive access to a private candidate for a non-suspending operation. Neither view can escape its callback. The first slice stages only values whose state can be copied without duplicating resource ownership or causing effects. A candidate never shares mutable backing storage with the published state. Resources that cannot be safely staged require an admitted update strategy before use in a managed region.

The hosted runtime profile supports shared borrows of a locally admitted region in scoped workers. The invocation `region_update_shared(&region, input, edit)` reserves one writer for the region and evaluates the existing non-suspending edit and contracts against a private copy. A second writer is refused while the reservation is active. The invocation `region_update(&mut region, input, edit)` retains the exclusive local borrow. Both forms publish the complete candidate at the same synchronization boundary after all checks pass. The reader copies a published version at that boundary, then evaluates the read callback on the copy. A callback can project several fields as a tuple from that one version. A reader can finish during staging and see the previous version. The scope of the projection or edit excludes external effects and visible references to tentative state.

A synchronous managed projection takes one exact region parameter. Its canonical signature type is a `managed_region` object containing `mode` equal to `shared` or `owned`, an exact `domain_contract_hash`, a `record` object with the exact `struct_impl_hash`, and the complete `role_mapping` from role identifiers to distinct top-level member identifiers. These entries are part of the existing signature identity. The runtime view carries the same domain and mapping identity from admission. The caller supplies a handle admitted with the exact same domain, record and mapping. The authoring gate rejects incomplete mappings, unmapped field access, mutation and an escaping borrow. Native compilation rejects a handle with mismatched pins.

For `shared`, the caller supplies `&region` and the projection directly returns `region_read(handle, |view| view.member.field)` for a mapped `I64`, `U64`, or `Bool`. One callback can also copy mapped scalar fields into a complete exact record with copyable scalar fields, no parent subobjects, no cleanup and no attached contract. It returns the record by value after reading one published version. For `owned`, the caller moves `region` and the projection directly returns one mapped scalar from `region_read(&handle, |view| view.member.field)`. The callee borrows the handle only for that read and drops it on return. A later use of the moved handle fails native compilation.

A synchronous function with one `owned` managed-region parameter and
a runtime domain contract can return that exact handle by value. The result has the identical
`managed_region` type, including the record revision, domain contract and
complete role mapping. The entire body directly returns the parameter,
either as the sole tail expression or through a single `return`.
The caller can operate on the returned owner. The move consumes the original
binding and preserves the published value and the admission identity.
This profile is a LLMLang source boundary. Its managed handle signature has
no C ABI representation.

A synchronous factory with no parameters can return an optional owned
region for a runtime domain contract. Its result has an `option` object
whose sole value is the exact owned `managed_region` type. The entire body
is one direct `region_admit` expression with the same domain, record
revision and complete role mapping. It admits a complete record literal
whose scalar leaves are explicit `I64` literals. Admission returns
`Some(handle)` only when the initial invariants hold. Otherwise it returns
`None`. This signature has no C ABI representation.

The first static publication profile is a closed synchronous Boolean function that matches one direct admission of an exact record literal. All scalar leaves are explicit `I64` literals. The successful arm exclusively updates that region with a sequence of literal field assignments and accepts the candidate. The absent arm returns false. The verifier derives the exact mapped initial and candidate values from the same source executed by the runtime. Z3 proves the admission invariants and all domain rules due at publication. Each proof records the implementation, domain, record, mapping, rule and phase. A failed rule reports the concrete before and after values. Unsupported static update shapes block commit, and native compilation of a selected implementation requires all its static proofs. The runtime keeps the admission and publication checks and synchronization in this profile.

The guarded variant accepts exactly one `I64` function parameter and a leading `if input < low || input > high { return false; }`, with explicit `I64` literals and `low <= high`. The update receives that same parameter and can assign its callback request directly to scalar fields. Admission still uses the exact record literal. The verifier quantifies over the inclusive range of the runtime guard and records the parameter and bounds with each rule. A counterexample includes the input and the resulting candidate values. In addition to literal and direct request assignments, the guarded variant accepts `draft.member.field = draft.member.field + request` and the corresponding subtraction when the field starts with a literal or a direct assignment of the request. The profile admits two successive arithmetic assignments to one field. The second uses the value produced by the first. Z3 proves the result stays within `I64` for each step, under the guard and the range obligations of earlier steps. This obligation is retained if a later assignment replaces the field or reverses the arithmetic. An arithmetic failure records the input, evaluated operands, field and step. Publication rules are evaluated on candidates whose arithmetic is proved representable. The runtime keeps its checked arithmetic and publication checks.

Apply the compatibility policy above. A timeout or unsupported required proof blocks admission of the implementation.

## Alternatives and boundaries

Operation-only contracts require every mutating entry point to restate or reference shared obligations. Constructor and method encapsulation can centralize checks, with a narrower mutation interface. Checking all invariants on every write simplifies timing and can rule out valid multi-step updates. The chosen model permits coordinated updates and requires explicit observation boundaries and conservative dependency tracking.

The surface syntax, effect and observation model, supported check boundaries, proof calculus, and runtime implementation remain open. In particular, nested transactions, aliases, reentrant callbacks, isolation, and recovery require explicit semantics. The commit described here applies to managed runtime state. Git publication and native ABI layout follow their own specifications.

## Validation before claiming support

- Check construction, direct and indirect mutation, contradictory and unknown compatibility, and preservation of declarations and evidence across inheritance, composition, and specialization.
- Exercise valid deferred updates, observable invalid intermediate states, and failed commits. Include independently valid writes that jointly violate an invariant.
- Use the bounded [callback study](../../research/language-design/RT-04/RT-04-CALLBACK-CONTRACT-INVARIANT-2026-11-25.md) and the [runtime commit review](../../research/research-management/RT-00/RT-00-B-COMPONENT-IMMUTABILITY-AND-RUNTIME-COMMIT-2026-11-25.md) as starting cases. They cover particular observation and publication failures. End-to-end LLMLang validation is pending.
