# Implementation tasks for structures and class-like behavior

Implement the proposed [ADR-054](draft/adr/054-structure-operations-and-object-behavior.md) in the current LLMLang package, server, compiler, and verification pipeline. The first deliverable is a real structure and verified operation authored through MCP. The final deliverable adds inherited subobjects and instance-based dynamic dispatch. Structure declarations, function implementations, and contracts keep separate identities.

ADR-054 is Proposed. This plan assigns implementation work and does not change the decision's status. Follow the existing [structure layout](draft/adr/021-structures-and-data-layout.md), [state contract](draft/adr/026-structure-contracts-and-invariant-verification.md), and [SPG projection](draft/adr/028-structure-relational-projection.md) decisions. Reuse common ownership and effect work from [plan-threads.md](plan-threads.md) and native ABI work from [plan-libc.md](plan-libc.md). The [ADR acceptance order](draft/ARCHITECTURE-DECISIONS.md#acceptance-order-for-memory-concurrency-and-object-semantics) distinguishes synchronous object semantics from coroutine-dependent acceptance.

## How to execute the plan

- Take one assignment and use its acceptance cases as tests. Exercise the real feature entry points. A handcrafted SPG, generated Rust fixture, or research oracle can test an isolated component. The corresponding end-to-end gate uses the published MCP interface and server compiler.
- Keep LLMLang source in `functions.canonical_body` and canonical signatures in `function_signatures`. Store derived call and verification data in the ordinary SPG relations. Exclude standalone `.llmlang` sources and compiler output from the package.
- Keep exact identity pins, version selection, ABI derivation, and proof evidence separate. Build in temporary storage. Add logical fields and records only where the ADR specifies them.
- Record the affected paths, exact test commands, observed results, and any unsupported cases in each task's handoff. When a required behavior cannot be implemented under the published rules, report a minimal conflicting program and the relevant rule. Do not replace a required proof with a best-effort runtime check.

## Order and common dependencies

| Task | Deliverable | Depends on |
| --- | --- | --- |
| C01 | Versioned records, canonical structure references, and identities | Existing SPG and language-version pipeline |
| C02 | MCP structure and state-contract operations | C01 |
| C03 | Record construction, field access, ownership, and layout | C01, C02, shared ownership checks |
| C04 | Static methods and bound receivers | C03 |
| C05 | State contract obligations and verifier integration | C02, C03 |
| C06 | Composition and observation checks | C04, C05, shared effect checks |
| C07 | Managed regions and atomic publication | C06, synchronization boundary |
| C08 | Multiple inheritance and explicit parent projections | C03, C05, C06 |
| C09 | Protocol records, authoring, and conformance | C01, C02, C04, C05 |
| C10 | Dynamic handle lowering, dispatch, and reachability | C09, shared ownership checks |
| C11 | Examples, ABI checks, CI, and release evidence | C01–C10 |

C08 and C09–C10 can proceed alongside C07 after their prerequisites pass. The shared ownership work is T02–T03 in [the threads plan](plan-threads.md). Use the effect checks from T07 for the suspension gate and the synchronization semantics from T05–T06 for the concurrent publication gate. Synchronous record and contract fixtures can run before coroutine support. Derive record layout with the shared rules from [the C ABI plan](plan-libc.md#1-define-data-representation-at-the-c-boundary). A C ABI acceptance test is due when that build path is available.

## C01. Canonicalize and resolve structure declarations

**Implement.** Start in [the SPG record mappings](draft/src/library/record.rs), [graph loader](draft/src/library/graph.rs), [signature parser](draft/src/library/signature.rs), and [language version registry](draft/src/library/language_version.rs). Encode the proposed declaration payload using exactly the ADR's named fields, ordered types and parent pins, field access and copy policy, and optional structure contract. Store representation requirements in the existing type row. Compute structural identity from representation-independent shape, type identity from shape and representation requirements, and declaration identity from exact named payload and dependencies. Derive target layout separately. Include structure bindings in the version selection digest.

Parse authored names against the selected catalog. Canonicalize them to exact structure references in signatures and body source. Supply golden examples for the chosen hash-reference spelling and round-trip it through declaration, field construction, receiver, and nested types. Pin imported type references in the dependency closure. Keep the rules and grammar edition-gated. A canonical declaration cannot include method implementation pins that would introduce a cycle.

**Acceptance.** Two structures with the same ordered field types and representation share a type identity while differing by field names or contracts in their declaration identities. Changing target layout changes its layout identity without changing the language declaration. Bind two package versions to different declarations with the same name. A caller authored against the old version resolves the original hash after fresh import. Reject missing pins, type/field mismatches, duplicate fields, and by-value cycles. Verify earlier scalar package identities and dumps.

## C02. Add structure and state-contract authoring through MCP

**Implement.** Extend [ChangeSet operations](draft/src/server/changes.rs) with `put_state_contract`, `put_structure`, `bind_structure`, and `unbind_structure` using the inputs and output identities in the ADR. Validate typed local IDs and exact imported references. Compute hashes on the server. A structure attachment accepts a `structure` contract with a matching `self` view. A domain contract has named typed roles. Validate `invariant` and `transition` predicates and their declared boundaries. Keep the candidate binding selection revision-scoped and enforce the nullable expected binding when setting it. Treat these operations and ordinary function operations as one atomic ChangeSet.

**Acceptance.** In a fresh workspace, create a state contract, declaration and name binding alongside an ordinary scalar function in one ChangeSet. Use a well-typed invariant whose attached field shape is obvious and create no runtime instances in this fixture. Read the canonical objects and dependency edges, verify and commit, and import the dump into a fresh server. Compare the exact selection and identity. C03 adds a factory and reader in the same batch and C05 verifies the resulting state obligations. In separate negative cases, submit mismatched contract kind, incompatible state signature, wrong local reference kind, unauthorized selection, and stale expected binding. Each failed ChangeSet leaves the prior revision intact. Unbinding a name preserves exact historic pins and prevents new lookup through that selection.

## C03. Lower owned records, field access, and lifecycle

**Implement.** Extend the typed frontend and [native compiler](draft/src/server/native.rs) for record literals, checked field projections, reads and writes, owned and borrowed record values, and target layout. Document the minimal source grammar with concrete valid and invalid examples. Treat package-restricted fields as accessible only to the declaring owner across project, dependency, exact-call, and imported-dump paths. Determine owner from the admitted package context. Use the shared ownership checker for moves and borrows. Track initialization per own field and parent subobject. Expose only fully initialized values that satisfy the obligations from C05. Interim compilation tests can use contract-free records. Destroy only initialized values on failure, in reverse order. Move the aggregate together with its cleanup obligations. Derive Copy from components and policy.

**Acceptance.** Construct and read a record through a function admitted by the server. Test declaration-ordered initializers with observable effects, duplicate and missing initializers, reads of uninitialized fields, use after move, shared receiver mutation, and a field projection by an external package. Exact hash pins do not bypass visibility. A failed initializer destroys each earlier initialized field once in reverse order. Copyable records are usable after a copy. A record with an owning resource or prohibited Copy moves once and destroys each component once. Compare size, alignment, offsets and stride of supported C-layout records with a separately built C fixture.

## C04. Implement receiver operations and bound methods

**Implement.** Resolve associated operations through `<package>.<local-structure-name>.<operation>` in the owning package's selected operation catalog. A value's exact declaration determines the lookup. Check that the first parameter is the matching `self` in shared, exclusive, or owning mode, and lower the dot form to the same typed call as the explicit operation. Evaluate the receiver once, then arguments in order. Keep the resolved `ImplHash` and required contract in the standard call obligations. Build both forms using the ordinary target bindings. Implement explicit bound method values using the exact operation and a captured receiver with the ordinary ownership and lifetime rules. Constructors remain ordinary factories with no receiver.

**Acceptance.** An explicit qualified call and its equivalent dot call have the same selected provider, contract, and result. A receiver expression with a side effect runs once. An owning method consumes the receiver. Reject a stale receiver revision, an incompatible borrow, an ambiguous operation, and a bound method whose receiver borrow escapes. Bind the same code to two separate receivers and verify that mutating one changes only that one. Add a separate case for intentionally shared backing state. [Bound receiver study](research/semantic-representation/RT-05/RT-05-STATEFUL-BOUND-METHOD-2026-11-25.md)

The [qualified operation profile](draft/build/server/README.md#qualified-structure-operations)
documents qualified calls, dot calls and local bound values for safe
synchronous operations. The linked fixture checks exact revisions,
ownership, and equivalent call obligations after fresh import.

## C05. Generate and discharge state obligations

**Implement.** Extend [obligation derivation](draft/src/server/obligations.rs), the typed contract verifier, and [verification diagnostics](draft/src/server/verification_report.rs). Derive typed access and write footprints from source, including direct writes and mutations through calls and aliases. Emit exact structure and domain obligations at the ADR's boundaries. For invariants bind the relevant state. For transitions bind the states before and after the declared interval. Validate the invariant on construction without assuming it at entry. Reuse existing rule and declaration pins and version verification contexts with the exact footprints, rules, declared boundaries and verifier semantics. Implement compatibility modes with a fail-closed static default. Even when compatibility analysis is disabled, individual rules remain due. Unsupported required proof blocks publication.

**Acceptance.** A valid account initializes with a nonnegative balance. A negative constructor or mutator fails verification and blocks commit. Demonstrate both a passing transition and a counterexample with old and new states. Test contradictions, an unknown static compatibility result, and each explicitly requested supported alternative. An unknown proof or timeout cannot silently succeed. A report names the exact function, structure revision, violated contract/rule, boundary and affected field or role. Change a rule, provider, or footprint and verify that stale evidence is ineligible.

The [MCP regression](draft/build/server/tests/mcp_e2e.py) checks an
invariant proof for a flat constructor with literal fields, rejection
with the actual violating initial state, and native compilation only
after verification. It checks unsupported proof reports for a local
value, an embedded contracted record, and a call that receives
contracted state. The [transition fixture](draft/build/server/tests/state_mutation_target.py)
checks invariant preservation and before/after transition rules for
sequential direct writes through an exclusive receiver. It compares read and
write paths, observes the proven provider after fresh import, and
checks rejection after rebinding its interface. A lower-first update
fails a write rule at the intermediate state and passes an operation-exit
rule at the final state. Interprocedural footprints remain pending.
The MCP state-contract fixture also checks per-contract static compatibility with Z3,
including an exact role, a satisfying witness, conflicting rule hashes,
and the recorded deferred and disabled modes. Compatibility across
composed contracts remains pending.

## C06. Propagate composition and observation obligations

**Implement.** Derive affected paths for embedded values, checked aliases, nested calls, and ownership projections. Include enclosing obligations that depend on a component. Place checks at a write, operation exit, or an earlier actual observation when applicable. Track exposure by callback, reference escape, shared publication, or suspension. A proven disjoint effect can run during private staging. Treat a missing foreign effect declaration conservatively. Use the shared callable-effect mechanism for suspension. Ordinary field access and method calls must use the same affected-state analysis.

**Acceptance.** Use bounds initially `[0,0]` and finally `[1,1]`. A callback after the lower-first write would observe `[1,0]`; reject it even when the return state or rollback is valid. An upper-first update permits that observation, and a provably disjoint callback can run during private staging. Reject an enclosing invariant violation caused by a direct component field write. Verify nested field footprints, an alias crossing publication, a safe suspension with no reachable invalid state where supported, and an invalid escape across await. [Callback observation fixture](research/language-design/RT-04/RT-04-CALLBACK-CONTRACT-INVARIANT-2026-11-25.md)

## C07. Implement managed regions and all-or-nothing updates

**Implement.** Expose admission, a scoped read view, and a non-suspending exclusive candidate update. Admission takes ownership, validates role mappings, establishes the initial domain rules and returns a handle. For the first publication mechanism, protect the region through a single shared-memory synchronization boundary. In an update, take an independent candidate of admitted stageable state, apply writes, finish all due checks, then publish as one version. A reader acquires one version for the lifetime of its bounded view. Failure destroys the candidate and preserves the prior version. Reject mutable backing shared between candidate and published values, overlapping or nested transactions, a view escaping its callback, suspension with a tentative reference, and raw/native access without an admitted contract. Keep irreversible external effects after publication.

**Acceptance.** With balances 9 and 4, move 3 and append one matching journal record. Readers see either the complete old state or balances 6 and 7 with the new record. Inject journal failure after both candidate writes and observe old balances and old journal together. Use barriers to force reads during an update and after publication. Test insufficient funds, credit overflow, an invalid role mapping, and nested entry. The sum check uses arithmetic that cannot overflow its verification representation. [Managed-state research](research/toolchain-and-collaboration/RT-20/STRUCTURE-CONTRACTS-AND-ATOMIC-COMMIT-VERIFICATION.md)

## C08. Implement ordered parent subobjects

**Implement.** Use the ordered parent aliases and exact declaration pins in C01. Derive recursive member paths and layout for LLMLang targets. Reject inheritance and by-value layout cycles. Preserve each parent subobject and its contract under its complete path. Resolve an inherited unqualified name only when one path matches, and enforce representation access along the whole path. Explicit parent borrows retain applicable enclosing obligations. Initialize parents explicitly in declaration order, then own fields, and observe the reverse order during destruction. No implicit upcast, inherited method selection, virtual base, or C++ class ABI is introduced.

**Acceptance.** Build a two-parent record with duplicate field names and a diamond. Qualified access reaches distinct base slots and the unqualified ambiguous form fails. Mutate one base path and prove any affected child invariant. Reject an implicit parent conversion, inaccessible projection, redefined inherited field, incompatible parent rule, and a cycle. Instrument parent and child initialization and cleanup including failure partway through construction. [Inheritance and composition candidate](research/packages-and-ecosystem/RT-12/STRUCTURE-INHERITANCE-COMPOSITION-AND-TEMPLATE-SPECIALIZATION.md)

## C09. Persist protocols and check exact implementations

**Implement.** Extend the versioned package format with only the ADR's `PROTOCOLS` and `PROTOCOL_IMPLEMENTATIONS` rows. Update [Protobuf](draft/build/library/proto/spg.proto), the table registry, graph loading, typed record keys, index and dump validation. Add `put_protocol` and `put_protocol_implementation` to ChangeSets. Validate the total provider map in slot order, the restricted `Self` receiver placeholder, and exact type and contract references. Substitute the known receiver revision for verification. Check callable compatibility, provided/public contract refinement, state obligations and platform-independence of providers. A portable provider may call an existing target binding. Use exact explicitly selected conformance; resolve no implicit implementation by method shape or link order.

**Acceptance.** Round-trip a protocol and its implementation with deterministic hashes and complete typed dependencies. Independently reject missing or duplicate slots, unresolved methods, a wrong receiver, a platform-scoped direct provider, unsupported `Self` placement, a stronger precondition and a weaker guarantee. A new provider changes the implementation hash and the matching evidence. Earlier formats continue to load with the supported reader. An older reader reports its format boundary for the new wire format.

## C10. Lower dynamic handles and dispatch

**Implement.** Construct a handle only from an exact admitted implementation and a receiver that matches its declaration. Carry lifetime and ownership through shared, exclusive and owning views. Lower selected slots to the exact code and instance using the target's native representation. Keep native addresses out of semantic hashes. A consuming slot consumes the owning handle. Derive candidate call obligations for each reachable exact provider and include the protocol, slot, implementation identity and required contract in their context. Retain the reachable metadata and callees when producing artifacts. Restrict any C-facing view to the separately checked opaque ABI boundary.

**Acceptance.** Run two providers for a common protocol through the same call site. Validate per-instance state, alternate selection, rejection of an exclusive slot through a shared handle, and rejection of reuse after consumption. Exercise the same provider with independent receivers and with explicitly shared referenced state. Check that compiled artifacts retain both possible callees and omit an unreachable provider. Rebind the chosen provider through a new explicit implementation identity and confirm fresh evidence and runtime behavior.

## C11. Integrate production examples and release checks

**Implement.** Port [0010-balance-transfer](draft/examples/0010-balance-transfer) after C07, preserving its user-visible behavior. Use real `Account` values and contracts in that package. Keep a fixture for the managed journal and publication failure. Add focused SPG fixtures for C08 and C10. Run authoring, verification, commit, dump and fresh import, native build, and execution through the production pipeline. Attach the structure ABI comparison and independently compiled C client to the supported native interop configuration. Run both debug and optimized builds where the behavior depends on lowering, memory layout or observation. Record target, language edition, toolchain, relevant exact inputs and proof coverage.

**Acceptance.** All earlier task gates pass under CI on the initial configuration. The scalar and existing native package suites stay green. Imports reject forged structure and protocol references, build leaves package contents intact, and artifacts omit unreachable provider code. Demonstrate one verified passing structure contract, one rejected violation with resolved state evidence, and one identified unsupported required proof that prevents commit. Report simulated and actual C ABI coverage separately. General template constraints, foreign class layout and persistent object graphs retain the scope stated in ADR-054.

Use the existing suites as entry points. Build the server before running the Python integration clients.

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml
cargo test --locked --manifest-path draft/build/server/Cargo.toml
cargo build --locked --manifest-path draft/build/server/Cargo.toml
python3 -B draft/build/server/tests/mcp_e2e.py draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/native_build_e2e.py draft/build/server/target/debug/llmlang-server
```

The artifact for this plan is complete when an independently authored package follows the normal server path with structures, explicit receivers, observed invariant boundaries, ordered parent subobjects, and conforming dynamic calls. A partial milestone records which of those behaviors actually passed.
