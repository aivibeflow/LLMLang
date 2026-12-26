# Implementation tasks for structures and class-like behavior

Implement the accepted synchronous profile and discovery query in [ADR-054](draft/adr/054-structure-operations-and-object-behavior.md) in the current LLMLang package, server, compiler, and verification pipeline. The first deliverable is a real structure and verified operation authored through MCP. The release gate covers ordinary functions, read-only parameter-type discovery, ordered parent subobjects and the managed example. Dynamic dispatch is outside this plan. Structure declarations, function implementations, and contracts keep separate identities.

ADR-054 is accepted for the synchronous profile and parameter-type discovery. Coroutine-dependent behavior remains proposed. This plan tracks implementation and conformance separately from ADR acceptance. Follow the existing [structure layout](draft/adr/021-structures-and-data-layout.md), [state contract](draft/adr/026-structure-contracts-and-invariant-verification.md), and [SPG projection](draft/adr/028-structure-relational-projection.md) decisions, including the [exact-layout amendment](draft/adr/068-network-byte-order-in-structure-layouts.md) for adopting profiles. Reuse common ownership and effect work from [plan-threads.md](plan-threads.md) and native ABI work from [plan-libc.md](plan-libc.md). The [ADR acceptance order](draft/ARCHITECTURE-DECISIONS.md#acceptance-order-for-memory-concurrency-and-object-semantics) distinguishes synchronous object semantics from coroutine-dependent acceptance.

## How to execute the plan

- Take one assignment and use its acceptance cases as tests. Exercise the real feature entry points. A handcrafted SPG, generated Rust fixture, or research oracle can test an isolated component. The corresponding end-to-end gate uses the published MCP interface and server compiler.
- Keep canonical signatures in `function_signatures`. Preserve historical source and foreign body encodings under their original profiles. In the [unified profile](draft/adr/implementation-073-075-unified-profile.md), store canonical AST envelope bytes in `functions.canonical_body` and check `body_hash` on import. Store derived call and verification data in the ordinary SPG relations. Exclude standalone `.llmlang` sources and compiler output from the package.
- Implement class libraries and the managed-region runtime in LLMLang packages wherever existing language facilities can preserve the required checked contracts. Keep record identity, layout, borrow and effect checks, and invariant obligations in the compiler and verifier. [Primitive admission](draft/adr/034-built-in-function-prefix.md)
- Keep exact identity pins, version selection, ABI derivation, and proof evidence separate. Build in temporary storage. Add logical fields and records only where the ADR specifies them.
- Record the affected paths, exact test commands, observed results, and any unsupported cases in each task's handoff. When a required behavior cannot be implemented under the published rules, report a minimal conflicting program and the relevant rule. Do not replace a required proof with a best-effort runtime check.

## Order and common dependencies

| ID | Status | Depends on | ADRs | Edition / profile | Acceptance | Negative control | Evidence | Remaining |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| C01 | partial | - | 021, 028, 061, 068, 075 | v15, v16, unified | Preserve exact pins through isolated replay | Reject conflicting versions or layouts | v16 nested layouts survive import | Test atomic replacement at unchanged VersionHash |
| C02 | partial | C01 | 026, 028, 031, 068 | v15, v16 | Commit profile-specific bindings atomically | Reject stale selection without revision change | MCP round-trips exact type selections | Check stale pins in both profiles |
| C03 | partial | C01, C02, T02, T03, L01 | 019, 021, 052, 063, 068 | v15, v16 | Verify ownership, cleanup and ABI layout | Reject projections after move | Imported parents survive a move | Cover partial initialization across profiles |
| C04 | partial | C03 | 054, 063, 079 | legacy, adopting | Discover and call ordinary functions | Reject adopting-edition dot calls | Legacy discovery preserves argument order | Verify ordinary cleanup and multiple arguments |
| C05 | partial | C02, C03 | 026, 054 | v15, v16 | Prove construction and state transitions | Block publication on unknown required proofs | Negative constructor yields a witness | Prove computed initializers |
| C06 | partial | C04, C05, T02, T03 | 026, 052, 054 | synchronous v15, v16 | Check enclosing invariants before observation | Reject observable invalid intermediate states | Projected calls expose invalid midpoints | Extend checks across nested mutators |
| C07 | partial | C06, T05, T06 | 026, 052, 054 | v15 shared, v16 local | Publish balances and journal atomically | Preserve old state on journal failure | v16 local rollback passes O0/O3 | Complete concurrent publication and isolation checks |
| C08 | partial | C03, C05, C06 | 021, 026, 054, 063, 068 | v15, v16 | Preserve distinct ordered parent paths | Reject ambiguous diamond access | C probe confirms exact parent bytes | Extend proofs beyond private observers |
| C11 | partial | C01, C02, C03, C04, C05, C06, C07, C08 | 019, 032, 054, 060, 068 | Linux x86-64, adopting | Match standalone CLI output and status | Require exit 2 on /dev/full | Managed C driver matches CLI cases | Admit exact main and stream providers |

C08 can proceed alongside C07 after their prerequisites pass. The shared ownership work is T02–T03 in [the threads plan](plan-threads.md). Use the effect checks from T07 for the suspension gate and the synchronization semantics from T05–T06 for the concurrent publication gate. Synchronous record and contract fixtures can run before coroutine support. Derive record layout with the shared rules from [the C ABI plan](plan-libc.md#1-define-data-representation-at-the-c-boundary). A C ABI acceptance test is due when that build path is available.

## C01. Canonicalize and resolve structure declarations

**Existing evidence.** The v16 structural profile supports authoring a declaration, deriving
its layout and type, and selecting the type in a versioned target
binding. The MCP fixture verifies the selected graph, commits and
imports it fresh, then selects another layout in a new package version.
The admitting graph checks nested layout pins and rejects forged
geometry. Native leaf functions pin exact types in their signatures and
record constructors. The C ABI test exchanges a nested network-order
record after fresh import at O0 and O3. The fixture rejects a second
reachable layout for the same declaration and ABI profile alongside
the nested layout and reports both paths. A statically pinned source call to
a dependency also contributes the layouts reached by its callee body.
The fixture rejects a conflicting layout through that call and rebuilds
the accepted call after fresh import. The current managed balance-transfer
proof uses its existing v15 profile.
[Exact structure layouts](draft/build/server/README.md#exact-structure-layouts)

**Implement.** Use the [record mappings](draft/src/library/record.rs),
[graph loader](draft/src/library/graph.rs), [signature parser](draft/src/library/signature.rs)
and [language version registry](draft/src/library/language_version.rs).
Keep fields and parent aliases ordered and preserve copy policy and exact
contract and component pins. Compute C layout for the target ABI. Apply
the identity rules of the selected edition and storage profile.

| Profile | Identity inputs and bindings | Acceptance control |
| --- | --- | --- |
| v15 declaration model (`2.5.8.1.1`) | The ordered logical shape gives `identity_hash`. The shape and ordered member types determine `type_hash` for the same representation. The named declaration and its pins, together with the type, determine `struct_impl_hash`. Signatures pin the declaration. Derive `layout_hash` separately from the type, target ABI profile and resolved descriptor. | Changing only the target ABI profile changes the layout hash and preserves the declaration. Changing only a field name or an attached contract preserves shape and type hashes and changes the declaration hash. A call pinned to the original declaration cannot substitute the other declaration. |
| v16 exact layouts (`2.5.9.1.1`) | `identity_hash` represents logical shape, including the ordered logical member types. `struct_impl_hash` commits to the named logical declaration and its pins. `layout_hash` commits to that declaration, target ABI profile, geometry, byte orders and nested layouts. `type_hash` pins that layout. Signatures and constructors select the exact type. | Changing a field name or a contract preserves the shape hash and changes the declaration, layout and type hashes. Changing only a field's byte order from host to network preserves the shape and declaration and changes the layout and type hashes. |

Compare hashes **within** a profile. Preserve the existing hash domains
on replay. Resolve authored names against the selected graph, round-trip
canonical references in signatures, constructors, borrows and nested types,
and include structure bindings in the version selection. Reject missing
pins, mismatched fields, duplicate names, by-value cycles and circular
references from declarations to operation implementations. Retain the
earlier scalar package identity and dump checks.

**Acceptance across versions.** Under the [single active package rule](draft/adr/075-content-addressed-binding-versions.md),
each server resolves at most one active version and one current snapshot
per exact package name across workspaces and targets. Stage the replacement
in isolation. Revalidate affected consumers and require the expected
current state before switching atomically. Check that a stale or incompatible
replacement leaves the prior state unchanged. For the unified profile,
repeat with a compatible change to an import version alone. Check that the
importer's `VersionHash` stays fixed and the Snapshot ID changes. A receipt
for the superseded snapshot must fail against the current catalog. For replay
within this profile or for a supported release, restore the exact inputs
on a fresh isolated server. Fail when those inputs are unavailable. A missing or mismatched
active dependency must fail without consulting historical versions.

Keep two negative cases separate. A dependency diamond demanding different
versions of the same name must report both paths and required pins. A
single-version closure reaching two different layouts for one declaration
and ABI profile must report both layout paths, including paths through
a direct callee. The [historical layout fixture](https://github.com/aivibeflow/LLMLang/blob/524a4c50cdf9bc03fb497ac4e31e5201c5def3f7/draft/build/server/tests/exact_layout_target.py#L298-L407)
also exercises a multi-version catalog. Retain its observations separately
from acceptance of the single active version rule.

## C02. Add structure and state-contract authoring through MCP

**Implement.** Use [Change Set operations](draft/src/server/changes.rs).
Both paths use `put_state_contract` and `put_structure`. A structure contract
has a matching `self` view. A domain contract has named typed roles. Check
`invariant` and `transition` predicates and their boundaries. Resolve typed
local IDs and exact imported references. Compute hashes on the server.

- In the v15 declaration path, `bind_structure` selects `structure` for
  the name and target scope. Require `expected_structure` to be null for
  initial selection or the prior declaration hash for replacement.
  `unbind_structure` requires the existing declaration hash. Unbinding
  removes the selection for new lookups and preserves historic exact pins.
- In the [v16 exact path](draft/build/server/README.md#exact-structure-layouts),
  use `put_structure_layout` with `structure`, `target_abi_profile` and
  `fields`, then `put_structure_type` with the exact `layout` reference.
  Use `bind_structure_type` with `name`, `target_abi_profile`, `chosen_type`
  and `expected_type` (null initially, prior type hash on replacement).
  Check the selected layout and nested pins against the same ABI.
  Reject the legacy declaration bind and unbind operations in this path.

**Acceptance.** In each profile use one atomic Change Set to create a
state contract, declaration and profile-specific selection alongside a
supported ordinary scalar function. Start with an invariant over known
fields and no instances. Read the canonical objects and dependency edges,
verify, commit and reimport the dump on a fresh server. Compare exact pins
and selection. Extend the batch with a factory and reader in C03, then
check the resulting obligations in C05. Separately test a mismatched
contract kind, incompatible state signature, wrong local reference kind,
unauthorized selection, stale expected pin and stale workspace revision.
Every rejected batch leaves the previous revision intact.

## C03. Lower owned records, field access, and lifecycle

**Implement.** Extend the typed frontend and [native compiler](draft/src/server/native.rs) for record literals, checked field projections, reads and writes, owned and borrowed record values, and target layout. Document the minimal source grammar with concrete valid and invalid examples. Apply the same ownership and contract rules to fields across project, dependency, exact-call and imported-dump paths. Use the shared ownership checker for moves and borrows. Track initialization per own field and parent subobject. Expose only fully initialized values that satisfy the obligations from C05. Interim compilation tests can use contract-free records. Destroy only initialized values on failure, in reverse order. Move the aggregate together with its cleanup obligations. Honor the declared Copy guarantee and reject copyable declarations with a non-copyable member.

**Acceptance.** Construct and read a record through a function admitted by the server. Test declaration-ordered initializers with observable effects, duplicate and missing initializers, reads of uninitialized fields, use after move, unauthorized mutation through a shared borrow, and a field projection by an external package. Check construction and projection in a dependent package. A failed initializer destroys each earlier initialized field once in reverse order. Copyable records are usable after a copy. A record with an owning resource or prohibited Copy moves once and destroys each component once. Compare size, alignment, offsets and stride of supported C-layout records with a separately built C fixture.

The [dependent record fixture](draft/build/server/tests/dependent_record_target.py)
constructs an exact imported record with two same-type parent subobjects.
It observes each parent and the own field separately, checks that their
values survive a move, and rejects projection from the moved-from record.
It imports both packages into a fresh server before both native builds.

## C04. Use ordinary calls and add MCP parameter-type discovery

**Implement.** Register the adopting edition after integrating
[automatic cleanup](draft/adr/063-structure-cleanup.md). Use ordinary
functions with structure arguments at any position. A function can take
several such arguments. Evaluate arguments in source order and check
every affected place. The structure contract's `self` names an instance
in a state predicate and grants no receiver semantics. Preserve published
method syntax, canonical signatures and hashes in legacy editions.

Scope the read-only `find_functions_by_parameter_types` Toolchain/MCP
query to an exact snapshot or workspace revision. Include only
target-independent selections when the target is omitted. Match the
entire parameter multiset. Retain the original argument list and exact
contract and implementation identities in the result. Discovery leaves
the workspace and call resolution unchanged.

**Acceptance.** For a pinned `A, B` query, find both `(A, B)` and
`(B, A)`. Exclude `(A, B, C)` and `(A, A)`. Check two copies of one
type, exact revision mismatch, passing-mode constraints, target and
visibility boundaries, stable pagination and stale workspace revisions.
The compiler still checks order, ownership and call contracts when a
discovered function is used. Reimport and build applicable
[release cases](draft/adr/079-release-only-package-migration.md). Use current
fixtures for legacy call forms without rebuilding an old development revision. The adopting edition rejects dot calls and bound methods.
Test an ordinary function with a structure in second position and another
with two affected structure arguments. Reject implicit parent conversion.
For cleanup require one exclusive borrow of the exact owner and a `Unit`
result. Accept an arbitrary parameter name in the adopting edition and
preserve the existing `self` spelling and signatures in legacy cleanup.
Check that dot field projection remains available.

The [parameter discovery fixture](draft/build/server/tests/parameter_discovery.py)
checks whole-list multiset matching, exact revisions, passing modes,
visibility, targets, pagination, stale revisions and read-only behavior.
A dependent package uses a binding discovered with selectors in reverse
order. A qualified call in declared order runs at O0 and O3. A separate
native build with reversed arguments is refused and reports both exact
record types. These calls use the existing legacy edition. The [qualified
operation profile](draft/build/server/README.md#qualified-structure-operations)
continues to exercise legacy dot calls and bound methods. The adopting
edition still needs its rejection and cleanup conformance cases.

## C05. Generate and discharge state obligations

**Implement.** Extend [obligation derivation](draft/src/server/obligations.rs), the typed contract verifier, and [verification diagnostics](draft/src/server/verification_report.rs). Derive typed access and write footprints from source, including direct writes and mutations through calls and aliases. Emit exact structure and domain obligations at the ADR's boundaries. For invariants bind the relevant state. For transitions bind the states before and after the declared interval. Validate the invariant on construction without assuming it at entry. Reuse existing rule and declaration pins and version verification contexts with the exact footprints, rules, declared boundaries and verifier semantics. Implement compatibility modes with a fail-closed static default. Even when compatibility analysis is disabled, individual rules remain due. Unsupported required proof blocks publication.

**Acceptance.** A valid account initializes with a nonnegative balance. A negative constructor or mutator fails verification and blocks commit. Demonstrate both a passing transition and a counterexample with old and new states. Test contradictions, an unknown static compatibility result, and each explicitly requested supported alternative. An unknown proof or timeout cannot silently succeed. A report names the exact function, structure revision, violated contract/rule, boundary and affected field or role. Change a rule, provider, or footprint and verify that stale evidence is ineligible.

The [MCP regression](draft/build/server/tests/mcp_e2e.py) checks an
invariant proof for a flat constructor with literal fields, rejection
with the actual violating initial state, and native compilation only
after verification. For a flat v15 constructor, an immutable scalar local
can copy a typed literal, a matching parameter, or a previously resolved
local into the returned record. Verification uses the resolved values
without assuming an invariant at entry. The fixture proves and commits a
positive value, reports the negative balance and exact rule before refusing
commit, and checks symbolic signed and unsigned parameter copies. Mutable
locals, shadowing, calls in initializers, and computed expressions remain
outside this constructor profile. The fixture also checks unsupported proof
reports for an embedded contracted record and a call that receives contracted
state. The [transition fixture](draft/build/server/tests/state_mutation_target.py)
checks invariant preservation and before/after transition rules for
sequential direct writes through an exclusive receiver. It compares read and
write paths, observes the proven provider after fresh import, and
checks rejection after rebinding its interface. A lower-first update
fails a write rule at the intermediate state and passes an operation-exit
rule at the final state. Straight-line mutations can copy scalar fields,
parameters and locals into initialized scalar bindings. Mutable scalar
locals support reassignment. The fixture checks that a saved field value
survives a later field write and that only actual field reads and writes
appear in the state footprint. Interprocedural footprints remain pending.

The same MCP suite tests static compatibility on a record-only package
with the invariant `self.balance >= 0`. Real Z3 provides a witness and
commit succeeds. An injected SMT-LIB `unknown` for the same contract and
rule produces a compatibility diagnostic and blocks commit. The workspace
stays open at the same revision and no package is published.

The [composition fixture](draft/build/server/tests/state_composition_target.py)
checks one before-and-after rule for an exclusive literal write through a
qualified parent path. It proves an operation-exit rule, reports a rejected
write rule with the preceding and updated states, and checks the enclosing
and component invariants independently.

The same write can carry two transition rules at separate boundaries. The
fixture checks independent outcomes and separate receipts. Writing zero
preserves the sibling field and its operation-exit transition, but violates
the monotonic write rule and blocks publication.

The composed fixture also checks two direct literal writes to the same
qualified parent field. Separate write goals use the adjacent states and
an operation-exit goal uses the initial and final states. Rejection reports
either the failing write ordinal or the whole operation boundary.

Two direct writes can also target distinct fields of one exact parent. The
fixture checks that the second write sees the reserve set by the first,
and that the failing second write reports the updated reserve.
[C08](#c08-implement-ordered-parent-subobjects) covers
the separate case of writes through two disjoint exclusive scalar loans
on named parent paths.

The MCP state-contract fixture also checks per-contract static compatibility with Z3,
including an exact role, a satisfying witness, conflicting rule hashes,
and the recorded deferred and disabled modes.

## C06. Propagate composition and observation obligations

For straight-line mutations of a flat record, the [transition fixture](draft/build/server/tests/state_mutation_target.py)
checks that dereferences of direct shared and exclusive field borrows carry
the field's exact read and write paths. It exercises cached successful
proofs, a counterexample for an invalid aliased write, and refusal of
overlapping aliases, writes through shared aliases, and indirect reborrows. Valid
providers execute after fresh import at both optimization levels.

A synchronous scalar observation can also call an exact pinned flat reader
through a shared borrow of a parent or embedded component, including a
nested projection carried by one local shared alias. The [composition fixture](draft/build/server/tests/state_composition_target.py)
checks invariants for the complete receiver and its subobjects at that
observation, with distinct paths for subobjects sharing a declaration pin. The report and
receipts retain the selected read path and the exact implementation and
required contract, plus the exact declaration of each projection segment.
This proof profile has one call, static invariants, an unchanged copyable
receiver, a flat I64 reader, and no escaping references. The fixture checks
proof reuse, refuses an observation through chained local aliases,
and executes the supported paths at O0 and O3 after a fresh import.

**Implement.** Derive affected paths for embedded values, checked aliases, nested calls, and ownership projections. Include enclosing obligations that depend on a component. Place checks at a write, operation exit, or an earlier actual observation when applicable. Track exposure by callback, reference escape, shared publication, or suspension. A proven disjoint effect can run during private staging. Treat a missing foreign effect declaration conservatively. Use the shared callable-effect mechanism for suspension. Apply the same affected-state analysis to field access, ordinary calls and any legacy method syntax admitted by the selected edition.

**Acceptance.** Use bounds initially `[0,0]` and finally `[1,1]`. A callback after the lower-first write would observe `[1,0]`; reject it even when the return state or rollback is valid. An upper-first update permits that observation, and a provably disjoint callback can run during private staging. Reject an enclosing invariant violation caused by a direct component field write. Verify nested field footprints, an alias crossing publication, a safe suspension with no reachable invalid state where supported, and an invalid escape across await. [Callback observation fixture](research/language-design/RT-04/RT-04-CALLBACK-CONTRACT-INVARIANT-2026-11-25.md)

The [composition fixture](draft/build/server/tests/state_composition_target.py)
checks static compatibility across exact parent and embedded paths. An
outer invariant and a component invariant can be satisfiable on their
own while contradicting each other when applied to the same field.
Verification reports the exact contract, rule, declaration, and path for
each conflicting invariant. Publication refuses a contradiction even
when the exported function never touches the structure. Explicit runtime
compatibility remains deferred.

The composition fixture also proves a closed native constructor with
literal `I64` leaves and two occurrences of an exact imported component.
The enclosing and component rules are checked independently at their
complete paths. Rejection names either the root or the failing component
and its actual values. The package retains separate receipts for both
occurrences and executes after fresh import at O0 and O3.

The same fixture checks one exclusive literal assignment to a directly
embedded `I64` field. The enclosing invariant depends on a separate
component invariant at entry. The fixture checks refusal for a violated
component or enclosing invariant, and executes the successful update after
fresh import at O0 and O3.

One local mutable borrow can carry a literal assignment to an `I64` field
reached through parent projections or embedded components. Verification
reports the original path and applies the enclosing and component rules.
The fixture checks an embedded transition rule, runs accepted direct and
alias writes after fresh import at O0 and O3, and verifies refusals for a
violating value and a reborrow.

The [exact observer fixture](draft/build/server/tests/state_observation_target.py)
checks a whole-receiver shared reborrow at an exact synchronous call in a flat
exclusive update. The callee projects a scalar field directly. The verifier
keeps its implementation and required contract pins, checks invariants at the
observation, and reports the invalid midpoint even when both endpoint rules
pass. The same fixture checks a synchronous v15 exclusive update with
direct literal `I64` writes and one or more exact shared reads of the
same nested component. The sequence starts and ends with a write.
Each call checks the component and enclosing invariants at its source
position. Even consecutive calls with identical pins have separate
proof evidence. The fixture verifies and commits the upper-first order
and executes it at O0 and O3 after reimport. The lower-first order reports
the enclosing invariant failure at the first observation `[1,0]`, while
the later observations and exit rules pass. Evidence identifies each
call, its projection and read path, and the write positions. Unmodeled
callees and borrowed write paths remain outside this profile.

The same fixture stages the bounds while an exact shared callee reads
`left.base.audit`, a scalar outside both the write paths and the bounds
invariant. The upper-first write keeps the midpoint valid. Verification
records the disjoint read path, and the committed build leaves the audit
value intact at O0 and O3 after fresh import. An opaque callee with the
same intended read leaves the proof unsupported. A lower-first control
using the exact audit reader still fails the enclosing invariant at the
observation. Both refusals preserve the existing publication. Skipping
that observation check for a proved disjoint callback remains open.

The [projected exclusive call fixture](draft/build/server/tests/state_exclusive_call_target.py)
checks a sole exact call through mutable parent and embedded projections to
an independently verified assignment-only operation. The call establishes the
entry observation, applies each literal `I64` write at its exact path, and
checks enclosing and component exit rules over the common entry and exit
states. The fixture checks the exact callee and required contract, the
declaration pin for each projection segment, and the callee write ordinal.
It rejects a caller invariant failure with the intermediate state and
executes accepted code after fresh import at O0 and O3. A caller can also
write literals to the same component before and after the call. The
verifier checks observation at the actual call entry and uses separate
intervals for the callee and the enclosing operation. A staged state that
violates an invariant at entry blocks commit even when both exits pass.
An invalid caller transition also blocks commit when the callee transition
passes over its narrower interval.
Calls through an exclusive alias, multiple calls, and guarded calls remain
outside this proof profile. The fixtures check that refusal retains the
exact call pins.

The [exact exclusive call fixture](draft/build/server/tests/state_exclusive_call_target.py)
replays one direct whole-receiver reborrow into a synchronous assignment-only
leaf for the same flat record revision. It checks valid entry, the leaf's
write and exit boundaries, and the caller's own exit. The leaf's transition
uses the state at the call site for `before`. Evidence retains the exact
callee and required contract, the caller step, and the leaf write ordinal.
The fixture rejects a failing leaf transition even when the caller restores
a valid endpoint. Calls through a second mutator remain outside this fragment.

## C07. Implement managed regions and all-or-nothing updates

**Implement.** Expose admission, a scoped read view, and a non-suspending exclusive candidate update. Admission takes ownership, validates role mappings, establishes the initial domain rules and returns a handle. For the first publication mechanism, protect the region through a single shared-memory synchronization boundary. In an update, take an independent candidate of admitted stageable state, apply writes, finish all due checks, then publish as one version. A reader acquires one version for the lifetime of its bounded view. Failure destroys the candidate and preserves the prior version. Reject mutable backing shared between candidate and published values, overlapping or nested transactions, a view escaping its callback, suspension with a tentative reference, and raw/native access without an admitted contract. Keep irreversible external effects after publication.

**Acceptance.** With balances 9 and 4, move 3 and append one matching journal record. Readers see either the complete old state or balances 6 and 7 with the new record. Inject journal failure after both candidate writes and observe old balances and old journal together. Use barriers to force reads during an update and after publication. Test insufficient funds, credit overflow, an invalid role mapping, and nested entry. The sum check uses arithmetic that cannot overflow its verification representation. [Managed-state research](research/toolchain-and-collaboration/RT-20/STRUCTURE-CONTRACTS-AND-ATOMIC-COMMIT-VERIFICATION.md)

The [local managed-region fixture](draft/build/server/tests/region_admission_target.py)
checks a runtime-compatible domain with exact child revisions. Admission
requires a copyable, contract-free candidate and maps its domain roles to
distinct members. An invalid initial invariant returns no handle. A local
read takes a shared handle and evaluates a scoped field projection. The
fixture checks graph pins, bad mappings, refusal of an escaping view,
fresh import, and native execution at both optimization levels. Authoring
rejects raw field reads or writes on handles bound by `match`, `if let`,
or `let … else` from local admission, including through a local alias.

`region_update(&mut region, input, |candidate, request| { …; true })`
uses exclusive local access, an `I64` request, and an inline sequence of
field assignments followed by a Boolean decision. The edit can read the
candidate and request. The runtime checks invariants on the resulting
copy and transitions against the previous version before replacing the
published value. The fixture checks a transfer from balances 9 and 4 to
6 and 7 with a journal change. Invariant failure, transition failure,
and an explicit refusal each preserve the published balances and journal.
Nested calls, escaping views, and suspension in the edit are rejected.
The [static publication fixture](draft/build/server/tests/region_static_proof_target.py)
proves one exact local admission and exclusive literal `I64` update. It checks
the initial invariant and all publication rules, reuses successful proofs and
persists phase-specific evidence. Rejected admission and publication cases
show the before and candidate values. A checked-arithmetic edit outside this
literal proof profile blocks commit as unsupported. The proved package
rebuilds after fresh import at optimization levels 0 and 3.

The guarded symbolic variant forwards one `I64` parameter unchanged to the
update. A leading runtime range check returns false before admission for
out-of-range inputs. The fixture proves an interval with multiple accepted
inputs, executes both endpoints after fresh import, and reports a concrete
input and candidate for a weaker guard. Missing guards, empty ranges and a
different update request block commit as unsupported.

The guarded transfer variant subtracts the request from one field and adds
it to another. Each assignment uses the field's own known `I64` value.
The fixture proves both arithmetic bounds and conservation, shows the
precise addition step when the destination would overflow, and reports
the concrete candidate when a contract fails with representable values.
A fresh build proves the five obligations. The optimized build reuses
them and executes the same boundary cases.

The chained transfer fixture proves two consecutive arithmetic assignments
to each field, so the second uses the first assignment's result. It checks
a concrete overflow at the second credit and a separate intermediate
overflow followed by mathematical cancellation. The report identifies a
reachable failing step and its evaluated operands. A third
consecutive arithmetic assignment is outside this proof profile.
The optimized build reuses all seven successful obligations.

A synchronous scalar reader can borrow an admitted region through an exact
`managed_region` parameter. The signature pins the record and domain plus
the complete role mapping. Its body reads one mapped scalar from the
published snapshot. The MCP fixture calls the reader from another function,
and checks the exact graph pins after authoring. Incomplete mappings,
unmapped or escaping projections, and a mutation body are rejected.
A separately built candidate with the same record and swapped roles
fails the native call type check. The [package boundary fixture](draft/build/server/tests/region_package_read_target.py)
imports an independently authored reader and its consumer in a fresh server.
It checks the exact graph call, signature pins and role mapping. It rejects
a different domain, a structurally equivalent record, and swapped roles.
Both optimization modes execute the selected reader without emitting the
unused provider. A typed reader can return mapped scalars as a copyable
record from one published version. The package fixture checks both result
fields, the exact result pin, and refusal for an unmapped read or swapped
roles. A synchronous scalar reader can instead take the exact branded
handle by value and share it only during its bounded scalar read. The
caller transfers ownership of the admitted region to the selected reader.
The fixture checks the same exact signature and graph pins after fresh
import, both optimization modes, a brand with swapped roles, and rejection
of use after move. A separate exact forwarding profile returns the owned
parameter unchanged and by value. The result pins the same record, domain
and complete role mapping. A fixture builds the forwarding library alone,
then uses its returned handle from a separate package at O0 and O3. It
rejects a changed result mapping, reuse of the original binding, and C
export of the forwarding signature. A parameterless factory can directly
admit a complete literal record and return the optional owned handle
across a package boundary. The result preserves the exact record revision,
runtime domain and complete role mapping. The package fixture executes
both successful admission and invariant refusal after fresh import at O0
and O3. It rejects mismatched pins, computed candidates and C export.

The hosted runtime also accepts `region_update_shared(&region, input, edit)`
with the same bounded checked edit. Scoped workers can read one published
version as a tuple of field projections. A single writer stages and checks
the whole candidate while readers can still observe the prior version.
The hosted v15 MCP fixture uses release/acquire handoffs to read one
complete tuple before the shared update, after a journal addition
overflows following both staged balance writes, and after a successful
retry. It verifies before commit, imports into a separate catalog, and
preserves authoring refusal for a view that returns a field reference.
The runtime fixture uses barriers to hold a read across publication and
force a competing writer during staging, then observes the whole published
or rolled-back state. The authored edit permits only its checked field
operations, so its synchronization handoffs occur between edits.
Both fixtures run at optimization levels 0 and 3.

The exact-layout v16 profile admits a local bounded `region_read` and
exclusive `region_update`. [Signature validation](draft/src/library/signature.rs)
limits the branded `managed_region` parameter to callable-effects v15,
where its record identity is a `struct_impl_hash`. Assigning it to v16
requires a decision on the exact type and layout identity used to brand
the handle and which scoped worker can borrow it. Independently, the
[exact managed body checker](draft/src/server/native_region/runtime_checked.rs)
rejects `region_update_shared` even on its admitted local handle. A read
callback must be a direct field projection, so authored code cannot
pause it across publication. The native runtime can hold a copied view
across publication without holding the publication mutex. Its existing
barrier test is evidence for that runtime behavior.

The [exact transfer fixture](draft/build/server/tests/exact_managed_transfer_target.py)
exercises the signature, shared update and read callback refusals
without changing the workspace revision. The local signed journal
projection remains the passing control.

**Proposed v16 handle identity.** Keep the v15 descriptor and hashes.
Its native brand combines the record type selected by `struct_impl_hash`
with the digest of the domain contract and complete role mapping. A v16 descriptor should require a `type_hash` in the record
slot. Resolve it through the imported graph to its `layout_hash`, logical
declaration, target ABI, and selected nested layouts. The server derives
the layout hash from that type pin.
Reusing the generic `Region<Record, DomainAndMapping>` is sufficient in
native code when its record parameter is the generated exact type. The
public descriptor would still be a new checked v16 profile because the
logical declaration alone can name more than one physical layout.

**Proposed v16 scope.** The owner lends a shared read capability to a
scoped worker joined before the loan ends. A read returns owned scalar
projections from a copy of one published version. Take that copy under
the existing publication mutex and release the mutex before invoking the
callback. A retained view continues to read that copy after publication.
Its lifetime ends with the callback, which excludes escape and suspension.
A shared read conveys only read permission. The updating caller reserves
one writer and checks the private candidate against the existing publication
and rollback rules. This requires no public generation counter.

The imported fixture resolves two type and layout pins for one ledger
declaration and distinguishes their nested journal layouts. It rejects
a matching logical declaration with the wrong candidate type, a
non-host journal encoding, and a callback returning an embedded record
reference. If the v16 profile is approved, extend this fixture to check
changed domain and role-map pins, worker escape and suspension, and a
held read across a successful publish and a refused edit. A later read
must see the complete new version only after successful publication.

The local edit profile supports checked scalar addition, subtraction and
signed negation, and a pure `if condition { return false; }` guard. Overflow
or a triggered guard refuses the update before publication. The MCP fixture
covers insufficient funds, a credit overflow after earlier staged writes,
negation overflow, and short-circuit Boolean expressions. It compares all
published fields after refusal.

The [exact managed transfer fixture](draft/build/server/tests/exact_managed_transfer_target.py)
also reads balances and journal fields as one tuple of copied projections
from a single v16 publication. On the same handle, a successful transfer
publishes balances 6 and 7 and the first journal entry. A second edit
stages both balance writes and a new journal entry. The matching credit
publishes balances 4 and 9 with the second entry. The mismatched credit
refuses publication and the next tuple read returns the prior balances
and journal together. A tuple containing a borrowed field is rejected at
authoring. The native C client checks both outcomes after fresh import
at O0 and O3. The same exact runtime profile can return a copied
`U64` balance from a bounded read. The C caller sees 7 after the
candidate publishes and 4 after a mismatched journal credit rolls it
back. Authoring rejects a borrowed projection, a signed field used
as the unsigned result, and an unsupported function postcondition without
advancing the workspace revision. An exact runtime body can also return
the existing `region_update` Boolean. The native fixture uses a
journal-only candidate whose runtime domain preserves both balances.
The caller observes true and a published debit for the matching journal,
and false and the prior debit for a mismatched credit. The fixture
rejects an integer result and an unsupported Boolean postcondition
without advancing the workspace revision.

## C08. Implement ordered parent subobjects

**Implement.** Use the ordered parent aliases and exact declaration pins in C01. Derive recursive member paths and layout for LLMLang targets. Reject inheritance and by-value layout cycles. Preserve each parent subobject and its contract under its complete path. Resolve an inherited unqualified name only when one path matches, and check ownership and contract obligations along the whole path. Explicit parent borrows retain applicable enclosing obligations. Initialize parents explicitly in declaration order, then own fields. On an ordinary early construction error apply the [ADR-063](draft/adr/063-structure-cleanup.md) partial order below. Preserve the established destruction tree of each complete value. No implicit upcast, inherited method selection, virtual base, or C++ class ABI is introduced.

**Acceptance.** Build a two-parent record with duplicate field names and a diamond. Qualified access reaches distinct base subobjects and the unqualified ambiguous form fails. Mutate one base path and prove any affected child invariant. Reject an implicit parent conversion, a projection that violates ownership rules, a redefined inherited field, incompatible parent rule, and a cycle. Instrument parent and child initialization and cleanup including failure partway through construction. [Inheritance and composition candidate](research/packages-and-ecosystem/RT-12/STRUCTURE-INHERITANCE-COMPOSITION-AND-TEMPLATE-SPECIALIZATION.md)

The MCP structure fixture rejects an own field that redefines a direct or
transitively inherited field. A diamond can keep both paths to the same
ancestor. The SPG loader applies the same name rule to imported packages.
The native record fixture records the initialization of two parent
subobjects followed by the child's own fields after a fresh import.
Early returns from the second parent or first own field leave only the
preceding initialization events. Writing through one qualified parent
path preserves the other parent's field, even when both share one
declaration pin. The fixture runs at both optimization levels.

The [cleanup fixture](draft/build/server/tests/structure_cleanup_target.py)
records four early returns while initializing two parent subobjects and two
own fields. The initialized prefix cleans up in reverse order. An early
return from the last field cleans the completed own field first, then the
second parent and first parent. The complete owner cleanup runs when all
fields finish initialization. In the nested case, an outer record's
second parent fails in its final own initializer. Its initialized own
field and parent are cleaned in reverse order before the earlier outer
parent. Neither incomplete owner runs its cleanup operation. A later
failure after the nested parent completes runs that parent's cleanup
once before unwinding the earlier outer parent. The full success trace
checks exactly one cleanup per initialized part in the legacy edition's
declaration order. The fixture supplies the initializers out of order,
and a pinned native observer checks the complete traces after fresh
package import at O0 and O3.

The [composition fixture](draft/build/server/tests/state_composition_target.py)
checks an exclusive literal write through one explicit parent path. Its
write rule depends on an invariant of the other parent, even though both
parents pin the same imported type. The verifier retains both paths and
flags either an enclosing or a parent violation with the witnessed states.
The verified update runs after fresh package import at O0 and O3.

The diamond variant selects `left.base.amount` through two explicit parent
aliases. The proofs distinguish the two paths to the same imported base
revision. The accepted update uses the unchanged `right.base` invariant.
Counterexamples retain the full path, before-state and after-state, and
publication is refused for an invalid write.

The same fixture extends the path to `left.branch.base.amount` with three
named parent steps. Each step resolves against the current exact parent
declaration. The update runs after fresh import at O0 and O3. Unknown
aliases and omitted intermediate steps leave the required proof unsupported
and prevent publication.

The composition fixture also checks two literal assignments through one
exclusive scalar loan of a transitive parent field. The verifier checks
each write transition against its immediate before-state and checks the
operation-exit transition against the entry and final states. A matching
negative case blocks commit for a write transition that fails even though
the operation-exit transition passes. A fresh import executes the accepted
path at O0 and O3.

Two exclusive scalar loans may also target different named parent paths
in the composed mutation fixture. Both loans are live before the first
write. The enclosing write invariant and the rules on that write's
parent path are checked before the next assignment. Reversing the two
writes preserves the final values but violates the enclosing rule at
the first write. A separate negative violates only the left parent's
rule. Both failures prevent publication.

The proof reuse fixture changes a write from `left.amount` to `right.amount`
in one workspace. The two imported parents have equal type hashes and
separate exact contracts. The new path must prove the stronger bound before
commit. Both the original and corrected versions execute after fresh import
at O0 and O3.

The [exact v16 parent-layout fixture](draft/build/server/tests/exact_parent_layout_target.py)
resolves a uniquely inherited scalar through the selected parent layouts
in contract-free exact field operations. A diamond reports both
`z_left.base.port` and `a_right.base.port` for an unqualified `port`.
A projection qualified through one branch reads that branch's network-order
field even when the final base alias is omitted. The same fixture reads
a unique tag and writes another through an exclusive scalar borrow.
The C probe checks the exact bytes and unaffected subobjects at O0 and O3
after fresh import. A direct local borrow of a named parent is also
supported in the contract-free exact profile. It retains that branch's
layout for scalar reads and writes. The fixture holds exclusive borrows
of both disjoint base subobjects simultaneously and checks the resulting
bytes. A second live exclusive borrow of the same subobject, a write
through a shared parent borrow, and returning the borrow as an independent
record all fail authoring without advancing the workspace revision.
The fixture also reborrows both branches through one common exclusive
parent loan. It checks the independent writes and all other bytes in the
enclosing record, and rejects both a live ancestor loan overlapping its
descendant and an attempt to return a transitive loan as an owned value.
A closed exact observation also supports one literal `I64` write
through an exclusive loan of a named parent of a fresh owned record.
Each hop of a transitive loan must name a parent and select its exact
layout. The loan ends before the pinned private observer receives the
owner. The proof distinguishes equal parent declarations at the left
and right paths and checks the initial state, the enclosing write
transition, and the applicable parent and enclosing invariants before
observation. The fixture rejects a shared write and an overlapping
ancestor loan at authoring. Separate leaf-parent, intermediate-parent,
and enclosing violations block commit. Direct and transitive writes run
after fresh import at
O0 and O3.

A closed exact observation can reach the same scalar projection through
a chain of private synchronous tail forwards of the same owned value.
The bound is eight call edges, including the caller's observation
edge. The checker rejects cycles and chains beyond that bound. Each
callee still requires a local implementation, an unchanged owned
input type, and its exact empty contract. The same invariant jobs
record every edge in source order. Binding an intermediate observer
as a public function is refused. The observation fixture checks the
full chain in the verification report and retains the write and
invalid-observation controls.

### Current C03, C05 and C08 scope

The current signature uses logical `struct_impl_hash`. Verify the selected
type, physical layout and function ABI separately. These are scoped Linux
x86-64 unified MCP cases. Native traces remain unchecked.

* [Typed integer relations](draft/reports/implementation-074-typed-result-paths.md)
  cover signed leaves and explicit paths in the sole complete `record_result`
  postcondition. [Inherited paths](draft/reports/implementation-074-inherited-relations.md)
  distinguish argument slots, repeated ancestors and each invariant boundary.
  Check arithmetic intermediates and provider conformance independently.
  Callers get only the required public equations.
* [Mixed arguments](draft/reports/implementation-074-mixed-relations.md)
  permit one value and shared record sources. Fresh construction requires
  recursive Copy. Whole forbidden-copy transfer requires the live owner
  on every return. [Qualified loans](draft/reports/implementation-074-parent-loans.md)
  check affected ancestors and siblings under each declared boundary.
  Bare parent extraction and implicit conversion remain forbidden.
* [Guarded assembly](draft/reports/implementation-074-owned-assembly.md#repeated-diamonds-across-a-guarded-exit)
  destroys initialized locals in reverse initialization order, then live
  owned parameters in reverse signature order. Exclude moved parameters
  and the incomplete root. Staging b then a leaves c and d outstanding,
  so Err destroys a,b,d,c. Each diamond keeps both Base occurrences.
  This establishes ordinary guarded exits only, without panic or unwinding.

**Next acceptance case.** The [single-release transfer](draft/reports/implementation-074-transfer-release.md#imported-caller-boundary)
checks a local mixed call. Before admitting its imported equivalent,
retain the provider's exact release selection, receiver ABI and contract
through graph recovery, require independent release verification, and
emit exactly one selected release after transfer. Rebind the provider
under an unchanged caller and reject stale evidence on both stores.
Keep foreign resource authority separate. C07 and C11 still require
[managed runtime evidence](draft/reports/implementation-074-managed-protocol.md)
and the integrated executable. Neither follows from class cleanup.

## C11. Integrate production examples and release checks

**Implement.** Port [0010-balance-transfer](draft/examples/0010-balance-transfer) after C07, preserving its user-visible behavior. Use real `Account` values and contracts in that package. Keep a fixture for the managed journal and publication failure. Add focused SPG fixtures for C08. Run authoring, verification, commit, dump and fresh import, native build, and execution through the production pipeline. Attach the structure ABI comparison and independently compiled C client to the supported native interop configuration. Run both debug and optimized builds where the behavior depends on lowering, memory layout or observation. Record target, language edition, toolchain, relevant exact inputs and proof coverage.

**Acceptance.** All earlier task gates pass under CI on the initial configuration. The scalar and existing native package suites stay green. Imports reject forged structure and function references, build leaves package contents intact, and artifacts omit unreachable provider code. Demonstrate one verified passing structure contract, one rejected violation with resolved state evidence, and one identified unsupported required proof that prevents commit. Report simulated and actual C ABI coverage separately. General template constraints, foreign class layout and persistent object graphs retain the scope stated in ADR-054.

The [managed balance-transfer variant](draft/examples/0010-balance-transfer/README.md#managed-transaction-variant)
uses MCP authoring, verification and commit, followed by fresh import
and native C ABI execution with and without optimization. The case
table covers the existing CLI behavior. A C probe checks publication of
the balances and journal and rollback when the staged credit fails journal reconciliation.
The domain checks use runtime compatibility, and the C driver handles
argument parsing and output.

The managed example also exports one statically verified C ABI transfer for
fixed signed balances and an amount in `1..=100`. The native fixture checks
admission, both arithmetic steps and publication proofs, then calls the
export over the entire interval and tests the source guard at O0 and O3.
A staged credit mismatch yields a concrete publication failure and blocks
commit. A second verified C ABI export accepts guarded signed source and
destination balances as inputs. Its proof records each input range, uses
the initial balances in the arithmetic and publication obligations, and
reports concrete initial and candidate balances for a journal mismatch.
The C probe exercises both balance and amount bounds at O0 and O3. The
general CLI uses the runtime-checked transfer above.

The [exact managed transfer fixture](draft/build/server/tests/exact_managed_transfer_target.py)
replays the guarded transfer in v16 with exact host-layout pins for the
ledger and its nested accounts and journal. The solver checks the
logical domain roles and records the exact type and layout alongside
the initial, arithmetic and publication obligations. An independent C
client runs the verified transfer at O0 and O3 after fresh import.
Verification presents a concrete staged journal for a wrong credit and
blocks publication.

The same v16 fixture exercises runtime publication through the exact host
layouts. A second runtime domain adds a transition that limits the
destination balance after commit to 75. A transfer of 25 from balances 100
and 50 commits at the limit. A transfer of 26 commits under the ordinary
domain and is refused under the limited domain. Both calls stage a matching
journal credit without activating fault injection. The refused call returns
the original balances and empty journal. Both optimization levels use a
freshly imported snapshot and the build preserves its package bytes.

The native suite also rebuilds the exact managed example from binary SPG
dumps, indices and manifests in a fresh server. The ordinary CLI and
journal probe run at O0 and O3. Verification from the imported snapshot
checks the published Account and journal role pins and the guarded
function's static proof phases. An imported workspace that rebinds the
guarded export to a bad journal credit fails verification and commit with
a concrete ledger witness. The package bytes remain intact.

ADR-032 defines ordinary `main` startup. The exact-layout native
profile still needs a decision that assigns `LaunchArgs` and
`ExitStatus` to its checked function signature and lowering rules,
including how the public interface binds to the hosted startup adapter.
Legacy `set_entry_point` remains outside the exact operation allowlist.
The existing System V shared library and C driver provide the supported
path for the exact managed example while those startup rules are pending.
The [managed driver command](draft/examples/0010-balance-transfer/README.md#build-a-relocatable-exact-managed-driver)
publishes through one local MCP daemon and reimports only the binary
package files through another. It links the existing C driver against a
copied shared library using the executable's relative library path. The
native fixture moves both files, runs the existing CLI cases at O0 and
O3, and confirms that missing proof tooling leaves no runnable bundle.
The native suite's `--suite balance-transfer` route checks the historical
executable, both managed C driver profiles, and the relocated exact bundles
against the same CLI cases. Isolated publications must reproduce the
binary source tables, result-type pin and proof outcomes across
optimization levels on the same toolchain. Each build retains its
own verified snapshot and run-specific receipts. The bundle retains
the binary publication so a fresh catalog can verify and build the same
snapshot at either optimization level. The deployment suite checks the
replayed proof outcomes and result-type pin. A mismatched snapshot or
missing required solver leaves the input package intact and produces
no runnable bundle.

### Exact hosted output gate

The first output boundary in the historical `0010` entry is acquiring
`stdlib.io.stderr()` for the invalid-input diagnostic. The success and
business-refusal branches acquire `stdlib.io.stdout()` and write the
formatted result using `stdlib.io.write_all`. The [historical package manifest](https://github.com/aivibeflow/LLMLang/blob/4a8804cde1e275a051e9d50f27db9ead5a515cfd/draft/examples/0010-balance-transfer/manifest.json)
pinned `stdlib` 0.9.41 in edition `2.5.8.1.1`. The
[example manifest](draft/examples/0010-balance-transfer/manifest.json)
and [provider selection](draft/packages/stdlib/versions.json) at
[the review baseline](https://github.com/aivibeflow/LLMLang/commit/524a4c50cdf9bc03fb497ac4e31e5201c5def3f7)
use `stdlib` 0.9.42 in that edition. Resolve the actual checkout's pins
for new runs and record them with the evidence. The exact-layout
consumer uses `2.5.9.1.1`, and the dependency exception covers older
registered system packages only for the callable-effects consumer.
The private hosted fixture also requires dependency-free authoring for
its unshadowed slice operations.

[ADR-060](draft/adr/060-stdlib-io-sync-files.md) already specifies the
Linux stream owner, shared byte input, and typed write errors. The
exact-layout authoring allowlist omits `put_import`, and exact
`put_function` requires source. Its ordinary direct-call lowering
also excludes C imports, borrowed record arguments, and shared byte
slice types. A raw writer or a Rust stream wrapper would bypass the
selected provider and effect evidence required by
[ADR-040](draft/adr/040-native-primitive-contracts.md).

The smallest proposed edition assignment is a same-edition Linux x86-64
provider for the existing `stdout`, `stderr`, and `write_all`
contracts. It should pin the selected provider, owner and result types,
and the checked native boundary. Keep descriptor ownership and cleanup,
prefix-progress errors, and source-byte immutability. Report write
failure as exit 2. Invalid input still returns exit 2 if writing the
diagnostic fails. A general foreign-writer or cross-edition dependency
exception would admit a wider surface. Pure bounded formatting can be
tested independently against the historical report bytes. The hosted
fixture can compose formatting and transfer results once an ordinary
writer is admitted in the exact edition. At O0 and O3, the current
private transfer fixture matches the historical success, insufficient
funds and invalid-input statuses with captured streams, but leaves
both streams empty. For a successful transfer with stdout redirected
to `/dev/full`, the historical entry exits 2 and the private fixture
exits 0.

The [balance-transfer deployment suite](draft/build/server/tests/native_build_e2e.py)
checks that the historical dependency and both foreign authoring forms
are refused without changing the exact workspace. It also checks that
the same workspace can still author an ordinary exact source function.

### C11 acceptance evidence

| Gate | Scenario | Evidence |
| --- | --- | --- |
| C01–C03 and C08, declaration and layout round trip | Verify and import the seven v16 declarations, retaining signedness, offsets and nested pins. Reject a journal layout selected for an account member. Exercise same-type parent subobjects in the v15 dependent-record fixture. | [Managed layout migration](draft/build/server/tests/managed_layout_migration.py) · [Dependent record fixture](draft/build/server/tests/dependent_record_target.py) |
| C04, legacy call compatibility | Qualified and dot calls select the same legacy provider, evaluate an effectful receiver once, and reject incompatible exact revisions. | [Associated operations fixture](draft/build/server/tests/associated_operations_target.py). [MCP discovery and ordinary call order](draft/build/server/tests/parameter_discovery.py) cover the read-only query and the legacy compiler's positional type checks. Adopting-edition conformance remains open. |
| C05, construction proof | An exact record with a known balance passes its invariant. A negative balance yields a concrete state witness and blocks commit. A dynamic initializer requires additional proof. | [Exact construction fixture](draft/build/server/tests/exact_construction_target.py) |
| C06, observation and write boundaries | A v15 projected call observes staged state at entry. An invalid midpoint blocks publication even when both exits pass. A separate case fails the caller transition while the narrower callee transition passes. In v16, one typed alias writes to a known owned record before a private observer reads it. Separate violations of the enclosing write transition and the component exit transition report the exact before and after states and block publication. | [Projected call fixture](draft/build/server/tests/state_exclusive_call_target.py) · [Merged PR #927](https://github.com/aivibeflow/LLMLang/pull/927) · [Exact private observer fixture](draft/build/server/tests/exact_private_observation_target.py) |
| C07 and C11, managed publication | The v15 C client exercises static symbolic balances and a bad journal yields a solver witness. An unsupported static update blocks commit. The v16 C client observes the guarded transfer and both runtime rollback paths at O0 and O3. | [Native package suite](draft/build/server/tests/native_build_e2e.py) · [Static region proof fixture](draft/build/server/tests/region_static_proof_target.py) · [Merged PR #931](https://github.com/aivibeflow/LLMLang/pull/931) · [Exact managed transfer fixture](draft/build/server/tests/exact_managed_transfer_target.py) |

The layout migration compares declaration metadata with independently
compiled C geometry. The exact managed transfer exercises actual calls
across the System V C ABI and checks the published fields. Its guarded
proof covers the fixed signed balance profile. Runtime compatibility runs
the declared domain checks on the unsigned transfer's admitted state and
candidate. Concurrent readers, suspension and broader receiver effects
have their own gates in C06 and C07.

The v16 guarded path also checks a declaration-attached Account invariant
on each mapped direct member. The fixture uses flat host-layout `I64`
accounts and a static `transaction_commit` balance cap of 150. It proves
admission and publication for each component with its own path and exact
declaration, type, layout and contract pins. A binary-only reimport
replays these proofs, and the System V C client exercises the guarded
transfer at O0 and O3. Increasing the starting destination balance from
50 to 51 preserves admission and journal reconciliation. The verifier
rejects publication at destination balance 151 for a transfer of 100 and
refuses to commit the revision. This slice leaves deeper, unmapped,
runtime-compatible and non-transaction attachments outside the managed
profile. The checked-in CLI still requires the adopting exact-layout
entry-point model before it can use the managed package.

The focused Linux x86-64 CLI parity runner builds the checked-in
`0010-balance-transfer` native executable and the v16 managed shared
library with its existing C driver at O0 and O3. Both run the same
output and exit-status cases, including insufficient funds, overflow,
invalid input and a failed output write. The managed fixture also
verifies the journal and mapped Account invariants after binary reimport
and rejects proposed revisions with a bad journal credit or balance cap.

The startup witness takes the actual `(args: LaunchArgs) -> ExitStatus`
signature from the checked-in `main` binding and tries to bind it in an
imported v16 workspace. MCP rejects the ordinary public binding during
exact function type validation. Explicit `set_entry_point` is also
rejected by the exact edition's operation allowlist. Both failed batches
preserve the workspace revision and the published package. The C driver
continues to supply argument parsing and process status for the managed
library.

```sh
python3 -B draft/build/server/tests/native_build_e2e.py <server> --suite balance-transfer
```

Use the existing suites as entry points. Build the server before running the Python integration clients.

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml
cargo test --locked --manifest-path draft/build/server/Cargo.toml
cargo build --locked --manifest-path draft/build/server/Cargo.toml
python3 -B draft/build/server/tests/mcp_e2e.py draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/native_build_e2e.py draft/build/server/target/debug/llmlang-server
```

**Release decision.** Record each C01–C08 gate by edition, target and
profile. The C driver demonstrates ABI and CLI parity for the managed
library. An independent exact-layout executable still needs a supported
`main` binding and same-edition stream providers. Check stdout, stderr and
status at O0 and O3, including exit 2 for a failed write to `/dev/full`,
before claiming that port. Keep the v15 concurrent publication results and
the v16 local update results distinct from the proposed v16 shared handle.

For full plan acceptance, require the C11 gates above and an independently
authored package through the normal server path in the adopting edition.
Demonstrate ordinary functions with explicit structure arguments, read-only
discovery, invariant checks at observation boundaries and ordered parent
subobjects. Legacy receiver tests alone cannot establish C04. Report partial
results and any narrower compiler handoff against the precise capabilities
exercised. Coroutine-dependent object behavior remains separate.

### Current logical managed selection

The December 26 decision supersedes the separate v16 release target above.
Keep the older exercises as historical evidence. For C05, C07, C08 and C11
use the [current managed transfer report](draft/reports/implementation-074-logical-transfer.md).
The current package exercises a private ledger, distinct physical Account
paths, both guarded operations and the runtime receipt. The maintained CLI
is still a separate executable. A library client receives only the declared
contract. The application proof and bounded native observations do not
close general object, cleanup or concurrent publication gates.
