# Native C callback boundary on Linux x86-64

This focused implementation check for ADR-073 rows 052, 102, 133 and 134 starts at
`50671aae5615bd80af067419c2546ba82904aa4e`. The code under test is
`1258d7cd3a42fa69774eff0d7e0d766c7f98e598`. The host used rustc 1.85.1, GCC 14.2.0, and GNU binutils 2.44.

## Reproduction

Run from the repository root.

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- abi_contract native_candidates
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- unified_callback_export unified_shared_provider_is_bound unified_foreign_declaration unified_native:: unified_build_receipt_records unified_archive_staging unified_transitive_foreign linux_shared_imports abi_evidence_is_canonical a_foreign_declaration_migrates
```

The library run passed 25 tests with 355 filtered out. The server run passed 21 tests with 658 filtered out. Neither run had failures or ignored tests. These are focused checks. They exercise the MCP tool handlers in process, without the HTTP transport.

## What the checks establish

- [ABI computation](../src/library/abi_contract.rs) retains each function pointer's position, exact spelling and independently classified C signature. Each callback starts with fresh register pools. Empty callback lists are omitted. The two target models exercise C and reject incompatible conventions and layouts.
- [Provider selection](../src/library/native_candidates.rs) checks actual selected artifacts across all 16 native policy and availability combinations. [Discovery](../src/server/unified_native.rs) reports conflicting forms sharing a digest so the selector can reject an archive copied to the shared path. Failure after selection terminates the build.
- The [server controls](../src/server/lib.rs) use ordinary tool calls to author, verify, commit and build a unified foreign export. A C client compiles against the generated header and passes a nullable function pointer with integer and floating operands. The selected provider invokes it and returns it to the client. The client checks pointer identity, values and invocation count with each linkage. A changed nested convention invalidates replay. The native implementation remains an external assumption.
- A separate retained-interface control checks the exact caller-owned signature against the selected Linux provider. It rejects changed pointer mutability, a changed callback result and an unavailable target binding. The authoring controls reject unsupported conventions, malformed function pointers and a safety override.

## Integration limits

The native boundary uses an ordinary foreign export root. The follow-up below extends this to direct qualified source calls. Indirect target closure, lifetime and ownership proofs and general source expressions remain open. A retained prototype alone grants no execution authority. ELF checks establish file form and symbol availability, without proving a binary's source-level signature or behavior. Darwin native execution and the combined cold matrix are deferred.

## Qualified source calls through a pinned foreign interface

The follow-up starts at `abf0efb6a205e398fd20308a8cffa1f84f80c38b`. It covers the direct source-call subset of U052, U102, U133 and U134. For example, the caller can use the following body with an explicit unsafe signature, a retained `vendor.adapt` prototype and an exact native package import.

```rust
{ return unsafe { vendor::adapt(arg, n) }; }
```

[Named source](../src/library/named_function_text/foreign_tail.rs) must reconstruct the [same typed call](../src/library/canonical_ast/foreign_tail.rs) from its prototype and retained requirement. The operands must permute the caller parameters exactly once. The synchronous caller, retained interface and selected foreign declaration must agree on the argument and result types and have identical rule-free contracts. The implementation requires the Linux x86-64 target and C convention. By-value records require identical copyable, native-byte-order layouts. Retention of a foreign declaration is limited to the selected provider's identical record used directly in that requirement.

[Verification](../src/server/foreign_tail.rs) recomputes the selected dependency obligation, validates the provider artifact and records a conditional implementation check. The proof context includes the native receipt. Commit rechecks the selection and rejects changes since successful verification. A build can replay the exact selection with `expected_native_resolutions`. Without that input, the existing build policy discovers providers afresh.

[Server tests](../src/server/foreign_tail_tests.rs) issue ordinary in-process MCP operations to create, verify and publish two packages. They reopen the file store and build the caller as a C shared library. Both a real archive and a shared provider are available. C clients compile against the generated header and exercise both provider preferences. The calls reorder parameters and check a two-integer record result, data-pointer identity, nullable function pointers and provider invocation through a callback. Negative cases cover operand order, missing unsafe syntax, absent interface, pointer mutability disagreement with the pinned provider, unsupported convention and target, a selected shared library missing its symbol despite an available archive, a provider switch between verification and commit and stale symbol or layout evidence.

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- abi_contract native_candidates foreign_tail
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- typed_foreign_tail unified_callback_export unified_shared_provider_is_bound unified_foreign_declaration unified_native:: unified_build_receipt_records unified_archive_staging unified_transitive_foreign linux_shared_imports abi_evidence_is_canonical a_foreign_declaration_migrates dependency_upgrade::tests
```

The follow-up library run passed 26 tests with 355 filtered out. The server run passed 34 tests with 648 filtered out. Both had zero failures and zero ignored tests. The wrong retained pointer prototype failed during graph membership validation, before native lowering.

The C implementation, pointer validity and callback behavior remain external assumptions. This path does not invoke an indirect target in LLMLang. It does not admit arbitrary expressions, ownership transfer, dereferencing, lifetime or nonempty contract proofs. Closed indirect sets, lifecycle roots, other profiles, Darwin execution and the combined cold run remain separate obligations.

## Closed callback applications at the native boundary

Merge `648b2660` has parents `3335a9cb27e119a99fba61bca8f86d03b4a1eecb` and `3a3580bfd84b42a1d916612d191e935eac256cf1`. The second parent supplies the graph's exact checked application and startup support. This integration uses the graph's existing target and contract checks.

A new explicit source operand introduces a C entry point for one exact, portable checked application. In the example the two strings stand for the application's implementation and required contract digests.

```rust
{ return unsafe { vendor::adapt(CFunction(|v| call("application_hash", "contract_hash", v)), n) }; }
```

The closure takes a single value, passes it unchanged, captures nothing and cannot retain a borrow. Its entry point has the lifetime of the loaded native artifact. The adapter takes its ABI from the exact retained foreign parameter. A checked error terminates the process as for a C export. Remaining operands still have to use every caller parameter exactly once. There is no implicit conversion from a general checked callable to a C pointer.

[Native lowering](../src/server/native/checked_callback.rs) emits the application, consumer and selected scalar target. The consumer invokes the passed function pointer with the checked result channel. The C adapter calls the application. The checked consumer remains ineligible as a standalone entry. The graph retains both original edges and the indirect-call feature. A package target must resolve through the selected owner's exact interface, version, input hash and target-specific binding. The conditional foreign check includes the adapter's direct obligation, application body and callback slot ABI. Provider resolution and checking of the selected bytes remain independent of application identity.

The [MCP tests](../src/server/foreign_tail_tests.rs) exercise C clients against Linux static and shared providers. A provider invokes the adapter through a pointer, updates an integer and returns the same pointer. The C client calls the returned pointer again after the original call has finished. The aggregate case passes and returns a record by value. An imported checked target returns 42 while a same-signature local decoy returns 13. The other scalar case passes 0 and 255 to a C provider whose callback returns 1000. This checks a U8 argument and an I32 result on the same function pointer. Tests also reject missing or mistyped targets, a scalar function substituted for an application, altered contract pins, captures, an incompatible C callback type, record policy and layout changes, and stale nested ABI evidence.

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- abi_contract native_candidates foreign_tail checked_callback
cargo test --locked --manifest-path draft/build/library/Cargo.toml --test graph -- callback
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- typed_foreign_tail unified_callback_export unified_shared_provider_is_bound unified_foreign_declaration unified_native:: unified_build_receipt_records unified_archive_staging unified_transitive_foreign linux_shared_imports abi_evidence_is_canonical a_foreign_declaration_migrates dependency_upgrade::tests checked_callback native_static_mcp
```

The integrated run passed 26 library unit tests, 3 graph integration tests and 41 server tests. The corresponding filtered counts were 355, 34 and 653. No tests failed or were ignored. The server suite includes the startup diamond control, all three closed callback cases and the earlier direct foreign and provider-selection controls.

The graph tests cover the 81 scalar input/result shapes. Native cross-language evidence here is for I32 → I32 and U8 → I32 callbacks on Linux x86-64 GNU with C convention. The record and data pointer cross the surrounding foreign call. They are outside the checked unary callback signature. Captures, multiple generated callbacks per call, arbitrary expression evaluation, borrowed or owning record transfer, pointer dereference, proof of external behavior, general contract implication, Darwin execution and the combined cold matrix remain outside this check.

## Native scalar callback matrix and conditional forwarding

Merge `35d1ea1f5e4f4f950937353a7a3d738a7926e407` preserves the previous native work at `83c5a6c8d98a5a2ea139097198839dd4f0f57437` and the solver checkpoint at `36d50465878eced9df6ac3ffd942f172b52e6abb`. The integrated profile supersedes the narrower counts and one-adapter restriction above.

### Tested surface

[The matrix](../src/server/callback_matrix_tests.rs) creates a fresh pair of packages per input through the ordinary in-process MCP handlers. It publishes the provider, authors local functions and retained requirements, applies checked consumers, verifies and commits the caller, and builds a C shared library. The C client compiles with the generated header. For each input, each provider receives the value and 18 callback pointers. Each adjacent pair has identical ABI shape but different local and imported behavior. The C providers call all slots and check both result mappings. The archive returns the local Bool function pointer and the shared provider returns the imported one. The client invokes them again after the foreign calls return.

The input and result axes each contain Bool, I8, I16, I32, I64, U8, U16, U32 and U64. Each combination runs with a local direct target and a version-pinned package target through both `static_library_only` and `shared_library_only`. Every row uses inputs 0 and 1. Integer results include values using the high byte of the declared width. The two implementations reverse their result mapping, which makes swapping same-signature targets observable. Each test replays the verification receipts and rejects swapped callback ABI slots. The [other cross-language controls](../src/server/foreign_tail_tests.rs) keep exercising both first-preference policies, missing symbols, stale receipts, template mismatches and restored package state.

### Authorization and scope

The [graph walk](../src/server/publication.rs) issues a transient selection only for a checked caller, retained package reference, target binding, implementation and provider inputs. When an interface has changed, the graph's existing solver gate must first prove the candidate against the retained requirement. [Lowering](../src/server/native/checked_callback.rs) checks that exact selection. The shared record control uses a stronger provider guarantee and checks the Boogie evidence before native execution. A stronger precondition or weaker guarantee remains subject to the existing refusal controls.

Each noncapturing adapter remains a separate ABI slot and a direct application reference. Repeated references share a graph edge. The proof records the ordered slot list, including the nested function contract and direct obligation for each slot. A returned pointer is used only while its defining library is loaded. Foreign code, pointer validity and behavior outside its declared contract remain external assumptions.

The typed argument subset additionally accepts `if flag { left } else { right }` with a Bool parameter and two identical data-pointer types or the same exact by-value record. Every input must occur exactly once in the syntax. The implementation reads only the selected arm, never dereferences a raw pointer and never materializes a borrow. Replayed layout selection checks copy permission, native byte order and the absence of resources or cleanup responsibilities in the entire record closure. The C clients check both arms, pointer identity including null, and both fields of record results. Negative cases exercise incompatible branches, duplicate operands and attempted dereference.

The matrix covers Linux x86-64 GNU and C convention. Checked callbacks remain unary scalar-to-scalar. Records and raw C pointers cross the surrounding call. Captures, borrowed LLMLang references, ownership transfer, implicit cleanup, general expressions, adapters that retain storage, pointer invocation in LLMLang from an untrusted return, and checked callback signatures containing aggregates or pointers remain unsupported in this fragment. The checks do not establish a general lifetime proof for external code. Darwin native execution and the combined cold run remain deferred.

### Reproduction on the integrated source

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- abi_contract native_candidates foreign_tail checked_callback
cargo test --locked --manifest-path draft/build/library/Cargo.toml --test graph -- callback
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- typed_foreign_tail unified_callback_export unified_shared_provider_is_bound unified_foreign_declaration unified_native:: unified_build_receipt_records unified_archive_staging unified_transitive_foreign linux_shared_imports abi_evidence_is_canonical a_foreign_declaration_migrates dependency_upgrade::tests checked_callback native_static_mcp callback_matrix::matrix_bool
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- callback_matrix::matrix_i callback_matrix::matrix_u --test-threads=3
```

### Integrated results

All 85 focused tests passed. The four commands above passed 26, 3, 48 and 8 tests respectively. Their filtered counts were 355, 34, 662 and 702. There were zero failures and zero ignored tests.

| Selected C provider | Local targets | Imported targets |
| --- | ---: | ---: |
| Static archive | 81/81 | 81/81 |
| Shared library | 81/81 | 81/81 |

All nine input rows passed for every result type on both axes. The 324 combinations produced 648 provider-side callback invocations across the two input values, plus 72 C client invocations of the returned Bool pointers. No matrix cells failed or were excluded. These counts cover execution of the host ABI paths and sampled values, without claiming exhaustive input-value proofs.

## Borrowed record reads at the Linux C boundary

This check extends `d278dde21279b66598b7ce44c5b2a13da023bdbf`. ADR-052 permits reads during shared or exclusive loans and copies of explicitly copyable values. The Linux C import profile accepts an exact record by value. An unsafe synchronous caller can therefore use `vendor::adapt(*arg, n)` where `arg` is a borrowed record and the first foreign parameter is its exact value type. Each source parameter still occurs once. The [typed body](../src/library/canonical_ast/foreign_tail.rs) distinguishes a read from ordinary parameter forwarding. The [lowering](../src/server/foreign_tail.rs) requires identical caller and provider layouts throughout the record, copy permission, host byte order and no resource or cleanup responsibility.

The exported [C adapter](../src/server/c_abi.rs) accepts a const record pointer for shared access and a mutable record pointer for exclusive access. The caller must supply live initialized objects with the declared permissions and prevent conflicting concurrent access. The generated code checks size and alignment against the selected layout, aborts on null, misalignment, address overflow or any overlapping record ranges involving exclusive access, then snapshots each record. Only the local snapshots are borrowed by LLMLang. The foreign call receives copies. It gets no loan address through these operands. There is no writeback. The checks cannot establish arbitrary pointer provenance or validate the behavior of external code.

The native resolution includes ordered `record_reads` by caller implementation hash. Each entry binds the parameter position, mode, declaration and layout pins, extent, alignment, alias rule and copy timing. Verification and commit reselect the provider. Native lowering derives the plan again from the bound edge, and the export checks the plan against its own typed body before generating the adapter. A supplied expected resolution must match the complete rebuilt receipt. The plan is absent for existing by-value calls.

The [published MCP cases](../src/server/foreign_tail_tests.rs) use both archive and shared C providers, a reopened file store, generated headers and compiled C clients. One case passes two shared reads of the same object and an adjacent exclusive input, invokes an imported scalar callback and returns a record. Five invalid calls per linkage check process abort. The second case forwards an independent nullable data pointer and returns it or null according to the copied record. Controls reject unconverted loans, duplicate reads, nested or raw dereferences, incompatible layouts and copy policies, and stale mode, layout, lifetime or alias receipts. The original receipt is replayed after the failures.

This profile excludes returned or retained loans, raw pointer access in LLMLang, callback capture, mutation through borrowed foreign storage, ownership transfer and implicit cleanup. The current rule-free foreign contract gives no proof for these operations. A raw pointer value can be forwarded independently under the existing unsafe boundary. Checked callbacks remain unary scalar functions. Darwin native execution and the combined cold matrix remain deferred.

The four commands under “Reproduction on the integrated source” passed 26, 3, 50 and 8 tests respectively on this checkpoint, with 355, 34, 662 and 704 filtered out. All 87 focused tests passed with zero failures or ignored tests. This includes the prior 85 tests and all 324 scalar callback combinations. The two additional cases exercised the borrowed record paths under each linkage. To isolate those two cases, run `cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- typed_foreign_tail_borrowed`.

## Closed data-pointer callbacks

Starting at `9631383b50bb462f1e8f30e9d9ab39ba6a2e04b9`, this profile admits explicit unary pointer identity callbacks. ADR-052 and ADR-064 distinguish forwarding a raw pointer value from accessing its pointee. The existing C registry admits nullable data pointers as both callback operands and results. The body proof is structural. A leaf must return its sole parameter unchanged. Its implementation, the application, the forwarding consumer and the nested requirement must carry the exact empty function contract. All three functions are portable and synchronous. For example, the consumer's authored shape is

```text
unsafe (x: CConstPtr<U8>, cb: Callable<unsafe (p: CConstPtr<U8>) -> CConstPtr<U8>, "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509">) -> CConstPtr<U8>
{ unsafe { cb(x) } }
```

The [graph](../src/library/checked_callback.rs) requires the exact nested signature, including pointer mutability, and the canonical consumer. An application binds a single exact local target or a retained package requirement. The [dependency gate](../src/server/dependency_upgrade/callbacks.rs) checks leaf conformance and the unchanged forwarding expression. An imported target must match the retained version, interface, signature and empty contract at the selected binding. The ordinary publication traversal retains the consumer, target and indirect-call feature. The scalar proof backend and solver-based refinement path remain in use for the existing scalar profile.

The [native emitter](../src/server/native/checked_callback.rs) passes the selected implementation to the consumer as a typed unsafe Rust function pointer with the checked error channel. Only the explicit noncapturing adapter uses C convention. It aborts on a checked error. The selected C provider sees a nullable raw data pointer in each direction. The adapter returns the same value and performs no dereference, pointer arithmetic, access through aliases or storage of the argument. C callers remain responsible for external code and object lifetimes. The returned function pointer is callable while its defining library remains loaded.

The [native receipt](../src/server/unified_native.rs) includes `pointer_callbacks` only for these new sites. Each caller and ABI slot binds the exact application and required contract. The application identity already binds the consumer and local or imported reference. The existing native selection and callback ABI checks cover the artifact, convention, type spelling and slot. Replay rejects a changed spelling or missing pointer callback map. The [MCP controls](../src/server/callback_matrix_tests.rs) use file-backed publication, a reopened server and a C client linked against the emitted shared library. Both the archive and shared C providers invoke both checked targets with null and non-null inputs. The archive returns the local adapter and the shared provider returns the imported adapter. The C client calls both after provider return. The two identity implementations are behaviorally equivalent, so graph and receipt assertions check their distinct pins.

### Profile limits

The [registered CFunction grammar](../src/library/c_abi.rs) admits scalar and raw data-pointer arguments, plus Unit as a possible result. It carries no nested record declaration or layout pin. The [function-pointer ABI computation](../src/library/abi_contract.rs) consequently has no selected layout set for a record inside a callback. The tests explicitly reject record parameters and results in that position. The existing exact-layout aggregate profile remains available on the surrounding call, including borrowed record copies. No implicit pointer-to-record conversion, mixed pointer/result conversion, ownership transfer, retained or returned loan, cleanup operation, capture or untrusted C pointer invocation from LLMLang is admitted here. The empty contract establishes no permission to access memory, transfer ownership or retain storage. Feature reporting is limited to the existing closure computation. Darwin execution and the combined cold matrix remain deferred.

### Linux execution roster

Each of `CConstPtr<T>` and `CMutPtr<T>` passed for Bool, I8, I16, I32, I64, U8, U16, U32, U64, F32, F64 and Void. The registered nested `CMutPtr<CMutPtr<Void>>` form also passed. All 25 types used identical input and result spellings.

| Selected C provider | Local pointer identity | Imported pointer identity |
| --- | ---: | ---: |
| Static archive | 25/25 | 25/25 |
| Shared library | 25/25 | 25/25 |

Run `cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- checked_callback_pointer` to isolate the three native groups. The graph test `checked_callback_pointer_identity_is_closed_and_preserves_mutability` constructs newly hashed mismatched applications and checks that their targets are refused.

The four commands under “Reproduction on the integrated source” passed 26, 4, 53 and 8 tests respectively, with 355, 34, 662 and 707 filtered out. The first server command also used `--test-threads=4`. All 91 focused tests passed with zero failures and zero ignored, including the prior 87, both borrowed-record paths and the 324 scalar combinations. The 100 pointer combinations above are additional.

## By-value record callbacks on Linux x86-64

Base `c52d433d84e6ca7fd13228aea4637d1c0eec9344`. This extends the
[unified callback implementation](../src/library/c_abi.rs) for the
callable-effects edition. The scalar and pointer spellings, historical
rows, and Linux SysV formula 1 remain unchanged.

An aggregate slot in a C function pointer is written
`Structure<D:L>` where D is the 64 lowercase hexadecimal digits of the
structure declaration hash and L the corresponding layout hash. Both
are mandatory. For example, `CFunction<Structure<D:L>,I32,Structure<D:L>>`
takes a record and a signed integer and returns a record by value.
The colon separates two existing identities. This spelling is scoped to
the callback operand. An enclosing record or package name cannot supply
a missing pin.

[Graph admission](../src/library/graph.rs) resolves both edges, requires
a concrete synchronous unsafe signature, and checks L against the exact
selected declaration on Linux. [ABI classification](../src/library/abi_contract.rs)
walks inline members using their enclosing pins, checks copy permission
and native byte order, and starts the nested frame with fresh register
pools. Layouts with resource or cleanup obligations, unclassified members,
ambiguous selections and unpinned types fail closed. [Native resolution](../src/server/unified_native.rs)
retains the exact callback slot and spelling, calling convention, nested
argument and result placements, layout closure and selected artifact.
The header defines the record tags at file scope before the function
pointer prototype. The emitter lowers each operand using its record type.

There are two different evidence boundaries.

* An external C caller may supply a nullable native function pointer.
  The unsafe LLMLang tail permutes caller operands into the selected
  provider's exact prototype. The C provider invokes the callback.
  Neither its implementation nor the supplied code address is verified.
* The checked local fragment forwards an owned POD unchanged through
  a closed unary application. The consumer uses
  `Callable<unsafe (value: Record_D) -> Record_D, "H">`, where D is the
  declaration hash and H the exact rule-free function contract. The
  [structural check](../src/library/checked_callback.rs) requires the
  identity leaf, one consumer invocation, a direct target and unchanged
  input and result type. The named body, AST, requirement, application,
  provider declaration and target layout are checked at their respective
  boundaries. Distinct record node kinds prevent a pointer identity
  proof from authorizing a record body. The application is bound by
  caller and callback position in `record_callbacks`. No record padding
  bytes are observable through the structural proof.

The selected native implementation remains an external premise. Neither
path admits a retained loan, callback capture, ownership transfer or
foreign cleanup authority. No arbitrary C pointer is invoked directly
by checked LLMLang. Imported checked record targets, behavioral contracts
on record callbacks, cross-target aggregate support and native Darwin
execution remain outside this fragment. This check does not establish
compiler correctness or whole-profile readiness.

### Caller observations and refusal controls

The [foreign-tail fixture](../src/server/foreign_tail_tests.rs) uses
ordinary in-process MCP handlers with a private file store. It applies,
verifies and commits vendor and client workspaces, reopens the store,
then builds with the expected native resolutions. A separately compiled
C client includes the generated header. Both the LLMLang artifact and
client use the unoptimized and optimized settings. The C provider is a
fixed PIC object selected from an archive or shared library.

| Callback operand | SysV callback locations | Raw nullable callback | Local identity callback |
| --- | --- | --- | --- |
| Pair of I32 fields | rdi to rax | (17,30) → (6,58) | (17,30) → (6,58) and (4,7) → (-7,22) |
| Frame containing Pair and two I64 fields | stack to indirect result through rdi | (17,30) → (208,161) | (17,30) → (208,161) and (4,7) → (195,125) |

These are observations of the **outer** Pair result. The provider
and raw callback independently permute and combine fields. The raw
callback has an additional I32 in rsi, counts invocations and has a
null control that returns the original input without calling through
the pointer. On the checked route the provider transforms the input
before invoking the identity and reads the returned fields. Frame
is absent from the outer Pair input and result, so its layout must
be discovered through the callback.

Controls change layout, arity, ownership, effect, contract, capture,
selected artifact availability after verification, callback spelling,
result placement, artifact and assumed-contract identities and the
checked application receipt. The ABI unit controls also exercise
an F64 member, a mismatched pin with equal geometry, omitted layout
evidence and a different target. An externally supplied function
pointer must in fact implement the declared prototype, accept valid
field values and return a valid value. Selecting artifact bytes
and checking an exported symbol cannot prove these premises.

### Focused reproduction

Implementation through `5021219f3b91635141d7a2d0b44fa0267f454f05`.
The only source edit after compiling the server clarified that identity
is proved for valid field values. The run used Linux x86-64, rustc
1.85.1 and GCC 14.2.0. To reproduce, use the four commands under
“Reproduction on the integrated source” with `CARGO_PROFILE_TEST_DEBUG=0`
and `--offline` on a populated cache. Add `aggregate_callback checked_forward`
to the library unit filters and use `--test-threads=4` for both server
runs. To isolate the four new native tests, use

```sh
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- aggregate_callback
```

The four groups passed 29, 4, 57 and 8 tests respectively. Filtered
counts were 368, 34, 677 and 726. All 98 focused tests passed with
zero ignored, including the previous 324 scalar and 100 pointer
combinations. The four new native tests cover 16 combinations of
callback source, record shape, linkage and optimization.

## Imported behavioral record callbacks on Linux x86-64

This extension starts at `0898de4fc097cff6a397572fdc2e06d1a5eea998`.
It keeps the preceding ABI and exact layout syntax. The new form is
a unary noncapturing callback with a concrete retained interface in
an exact native-package import. The provider has a public contract and
a portable unsafe implementation with that same contract. The importing
consumer may require a different public contract. The provider body
can reconstruct its result by copying fields of its owned argument
in declaration order. Each source field must have the destination's
exact type. Inline records can be copied as complete fields.

For an exact record D and required contract H, the retained consumer
and a possible target body have the following shapes. Replace the
placeholders with their full digests.

```text
unsafe (x: Record_D, cb: Callable<unsafe (value: Record_D) -> Record_D, "H">) -> Record_D
{ unsafe { cb(x) } }

{ return Record_D { x: value.y, y: value.x }; }
```

The [constructor projection](../src/library/checked_record_transform.rs)
checks the source against the canonical expression, binds input zero
and records all ordered projections in body identity. The graph checks
completeness, field typing and the exact nested signature. The
application calls the selected interface through `|v| vendor::compute(v)`.
A retained callback contract applies at this invocation. The application
and consumer keep their rule-free outer contracts. The C-facing wrapper
has no postcondition derived from the foreign implementation.

### Proof obligations

The [field model](../src/server/dependency_upgrade/callbacks/records.rs)
expands every path of a host-order, copyable POD into a signed I32 or I64
integer with the corresponding mathematical bounds. Predicates are single
typed comparisons between field paths or a path and an in-range decimal
integer. Requires clauses may use `value` paths. Ensures clauses can also
refer to `result`. The verifier generates all symbols from field indices.
Authored text never supplies a solver expression.

* Ordinary record-result jobs in the Z3 state solver check body
  conformance and the identical provider public commitment. Substituting
  the reconstructed result into the postconditions must satisfy them for
  every input meeting the provider preconditions. The job includes the
  full input and output roles, exact declaration and implementation,
  contract and query. Rejection gives the actual input and result fields.
* At binding, Boogie checks the invocation premise for **every** valid
  field tuple. The C declaration cannot justify a narrower input domain.
  It proves that required premises imply provider premises and that the
  provider postconditions imply the required ones under those premises.
  Input and result are independently quantified for this implication.
  A separate query establishes conformance for the selected projections.
  The dependency report retains both query hashes with the exact
  selection. Publication checks the provider and caller layout closures,
  version and interface. Native emission checks the binding catalog,
  selected function and linked rows.
* A source can only reconstruct a record, with no nested calls, stores,
  arithmetic, retained references, captures, cleanup or error outcomes.
  The unchanged nested fields in the Frame example are explicit
  postconditions. The foreign tail records the source mode, alias policy,
  layout, extent, alignment and lifetime of each borrowed read. Copying
  occurs before the foreign call. The callback receives only owned values.

### Scope and remaining premises

[ADR-077](../adr/077-checked-callback-contract-syntax.md) requires call
premises independently of provider compatibility. In this profile an
input bound such as `value.x >= 0` cannot be assumed at a foreign
invocation. A checked enclosing adapter or an admitted foreign input
contract would be required. Attached state invariants and transitions
remain refused. [ADR-054](../adr/054-structure-operations-and-object-behavior.md)
requires construction and exposure proofs including each nested
occurrence. Its closed private observer model supplies no general
external-input invariant. The existing native declaration loader
rejects state-bearing records. This implementation proves field
preservation for plain values only. It neither authorizes capture,
loan retention, transfer or arbitrary state effects nor grants any
new C implementation premise. An external provider's actual prototype,
validity of memory, invocation choices, return behavior and the compiler
transition remain assumptions. Darwin, general structure composition
and scalar dependency lifecycle changes are outside this check.

### Focused controls

The [ordinary handler tests](../src/server/foreign_tail_tests.rs)
publish the vendor, import its exact version, retain a public behavioral
requirement with its own digest, verify and publish the client, and
reopen the file store before building. They check that both provider
record-result jobs are verified, that the public and retained contract
digests differ, and that the implementation and refinement evidence are
present on the selected dependency. These are in-process MCP calls.
Reopening the store drops the live server. The persistent proof caches
are left intact.

The provider swaps Pair.x and Pair.y. For Frame it preserves both
components of the embedded Pair and swaps the two I64 fields. The
retained requirement includes the exact output field equations and a
lower bound equal to the signed I32 minimum on the incoming x field.
This is a whole-domain bound. The test for an actual restriction uses
a nonnegative input requirement and must fail. The C fixture transforms
inputs before invocation and combines the resulting fields afterward.

| Imported callback | C client input (17, 30) | C client input (4, 7) |
| --- | --- | --- |
| Pair by value | (41, 23) | (18, -3) |
| Frame by value | (108, 261) | (95, 225) |
| Pair copied from shared or exclusive input | (41, 23) | (18, -3) |

The negative cases distinguish four obligations.

1. A provider returning the original x in the first position violates
   `result.x == value.y`. The record-result counterexample has unequal
   values for these fields. Commit fails and leaves no active vendor.
2. Requiring `value.x >= 0` on the provider excludes negative values
   accepted by the retained requirement.
3. Removing the second projection from the public guarantee leaves
   `result.y` unconstrained despite the correct body. For example, input
   (1, 2) and hypothetical result (2, 0) satisfy the weakened guarantee
   and contradict the retained one.
4. A client requiring `value.y >= 0` lacks that bound at invocation,
   even when the selected provider has no preconditions.

Cases 2 through 4 fail at the application edit and preserve the active
vendor version. Other controls cover a captured operand, missing unsafe
scope, inconsistent prototype, changed provider selection before commit
and stale build receipts. Borrowed inputs retain the original C client's
fields. The borrowed tests check the selected read mode and alias policy,
reject a forged retention lifetime, and require abort for null and
misaligned addresses. Neither test asserts validity for arbitrary
foreign addresses.

Use the four focused reproduction commands in the preceding section.
To isolate the new cases, run

```sh
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- typed_foreign_tail_imported --test-threads=4
```

At implementation `ebf59ac7703bce4d284e865bcde5369c0eeec5b1` the
four groups passed 29, 4, 61 and 8 tests with 368, 34, 677 and 730
filtered out. All 102 passed with zero ignored. The two server runs
overlapped and reported 498.76 and 326.43 seconds respectively.
Repeated builds with altered expected receipts also replay the binding
proofs, so these times include many negative checks. The previous 324
scalar, 100 pointer and 16 aggregate combinations passed. Four imported
forms times two linkages times two optimization settings add 16 native
combinations.
