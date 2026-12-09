# Port synchronous file I/O to LLMLang

The migration targets the seven public operations and the synchronous Linux x86-64 behavior specified by [ADR-060](draft/adr/060-stdlib-io-sync-files.md). The new implementation uses ordinary LLMLang function bodies and the existing Linux syscall interfaces. Keep published package versions usable during and after the migration.

1. Separate call-site safety from local unsafe operations. Canonically encode a function's call-safety policy in its signature. An audited safe wrapper may use unsafe operations inside a local unsafe block. Validate public binding compatibility and keep the meaning of older signatures and package hashes. Confirm that safe cleanup can call a Linux wrapper locally while an unguarded raw call fails.
2. Represent resource authority in contracts. Issue a fresh affine capability on a trusted successful acquisition. Bind it to the resource identity and descriptor. Transfer it with the owner, lend access for the duration of a borrow, and consume it on the close outcomes defined by the platform. Reading the descriptor number conveys no authority. The compiler must reject manufacture, duplication, and substitution of the live capability through literals, aliases, moves, or foreign boundaries. Check the error path after acquisition, early exits, and implicit cleanup. A bounded first implementation can use a compiler-enforced nominal affine capability with a trusted acquisition boundary. General proofs of ghost capability transitions require a verifier model.
3. Resolve resource structures through exact package and target selections. Support structure references nested in results and borrows, keep exact resolved pins in the admitted build, and check that all operations use the same selected revision. Reuse existing version and target rules for providers. Keep published type and function identities compatible.
4. Identify and supply the common ABI operations needed by the file implementation. Derive pointers and lengths from live slices, construct a NUL-terminated path, and pass correctly laid out writable storage to metadata syscalls. Validate buffer lifetimes and result bounds. Preserve the raw Linux return domain until translation at the public API boundary.
5. Implement Linux regular-file operations as LLMLang package bodies. Implement `open`, `read`, `write`, `seek`, `close`, `read_exact`, and `write_all` with the public result categories and progress semantics. Attach `cleanup` to the owning structure. Explicit close takes the capability before attempting the syscall, reports its result, and leaves cleanup with an empty state. A failed operation after acquisition closes the descriptor before returning.
6. Verify public parity before cutting over. Import and build the package, exercise its ordinary LLMLang callers, and compare the seven operations against the public contract. Cover access and creation modes, nonregular files, partial transfers, interruption, EOF, seek, error normalization, and automatic and explicit close. Test rejection of forged ownership, mutation of protected state, and reuse after move. Keep legacy primitive lowering for historical package versions and ensure the new package closure reaches only the common syscall boundary.

The checked-in [0.9.1 package](draft/packages/stdlib/README.md) contains the
Linux source implementation. The compiler enforces its descriptor capability
when constructing, moving, borrowing, and releasing an owner. The [resource
contract decision](draft/adr/063-structure-cleanup.md) records the first
profile and verification boundary. Version 0.9.1 stores its public enums and
immutable literals through the package constants table. The archived
compatibility representation remains recoverable from Git history. Formal
proof of arbitrary resource transitions and implicit cleanup remains open.

The [single-owner cleanup obligation](draft/build/server/tests/structure_cleanup_target.py)
checks explicit scalar transitions for one abstract owner. Every exit
requires an empty owner. The model permits one release attempt after
successful acquisition and zero after failed acquisition, regardless
of the explicit close result. The verifier rejects retained ownership
on a failed-close return and double release on a successful-close
path. The native scope-exit lowering still needs to establish the
same transitions for a real owner. Syscall effects remain trusted.

## First native cleanup obligation

The first checker should cover one Linux x86-64 descriptor acquired in
its declaring package and one direct error return after successful
acquisition. The initializer is the accepted `resource::acquire` form,
with a fresh named local bound in the `Ok` arm. The failure arm returns
without an owner. The successful arm returns a scalar or owner-free error
value without moving, borrowing, or passing the local. Restrict the first
case to one own descriptor and no other fields or parents with cleanup.
Conditional consumption, nested owners, and unresolved calls remain
outside this case.

The [native selector](draft/src/server/native.rs) currently returns the
implementation used by the emitted Rust `Drop` body. Its reachable-record
and local-cleanup sets identify record types without identifying the
initialized local or the exit that destroys it. The
[verification planner](draft/src/server/lib.rs) receives explicit
call obligations and emits an unsupported `structure_cleanup` row for
this case. An explicit call pin to a destructor would also conflict
with the native check that reserves it for destruction.

The previous MIR probe covers a caller of `stdlib.io.stdin` that
returns after `stdlib.io.seek` fails. The selected public contracts
do not establish that `stdin` returns a live owner or that the
exclusive borrow passed to `seek` preserves it. Keep that caller
unsupported until those exact operations supply the respective facts.
The direct acquisition case uses the existing descriptor boundary to
establish initialization and has no intervening borrow to discharge.

### Compiler and verifier boundary

- In [`native_resource.rs`](draft/src/server/native_resource.rs), extract
  the direct acquisition, its success binding, and the two return sites
  from the parsed body. Require the exact resource record resolved by
  native lowering. Give the sites identities local to the hashed
  implementation. A type appearing in a signature or reachable set
  does not supply this fact.
- In [`native.rs`](draft/src/server/native.rs), reuse `cleanup_provider`
  for selection. Carry the target, caller implementation, record
  implementation, local and exit identities, and the selected disposal
  call. Reuse the [resolved-call representation](draft/src/server/obligations.rs)
  for the acquisition, disposal, and release identities, with their
  selected interface scopes and required contracts. Include the actual
  provided contracts and the approved syscall contract identities.
  Validate the disposal body with `require_consuming_cleanup` and the
  release closure with the existing [resource boundary](draft/src/server/syscall_contracts.rs).
  A name match or the disposal's empty contract alone cannot establish
  that it consumes the field.
- In [`native_record.rs`](draft/src/server/native_record.rs), use that
  same selection for `Drop`. In `native::lower_body`, lower the
  recognized exit by evaluating the owner-free result, moving the local
  into `core::mem::drop`, then returning the result. The move makes the
  compiler-inserted lexical drop inapplicable to that local. Leave the
  ordinary lowering in place when there is no checked exit fact.
- In [`prepare_backend`](draft/src/server/lib.rs), accept a cleanup job
  only with the concrete native target and the matching lowering fact.
  Use the abstract obligation for this edge. Failed acquisition creates
  no live owner and has zero release attempts. Successful acquisition
  creates a live owner, and the drop empties it and attempts release
  once, including when close reports an error. The approved syscall
  contract describes the kernel boundary. The job checks local
  ownership and the attempt count.
- Include the target and the cleanup job in the verification cache
  input alongside the existing dependency and contract identities.
  Keep the current unsupported result if the job is missing, if any
  pin differs, or if the target is unresolved. Keep workspace
  verification unsupported when it has no matching native plan. The
  bounded result applies to the checked exit. Other owners, exits,
  and required proofs retain their own verification results.

### Acceptance checks

| Case | Required result |
| --- | --- |
| Exact acquire and early return | The failure edge has no cleanup. The success edge has one drop using the same disposal and release identities selected by emission. |
| Close reports an error | The owner is empty and the attempt count is one. No second release is emitted. |
| Disposal binding or syscall contract changes | Prior proof evidence is inapplicable. Recheck the exact selection or keep the job unsupported. |
| Return skips the live owner's drop or drops it twice | Reject the checked edge. |
| Owner moves, crosses an exclusive borrow, or has an unresolved provider | Retain the unsupported result. |


### Provider-owned proof fixture

The private regression in [native cleanup tests](draft/src/server/native/cleanup_exit.rs)
lowers the authored provider binding as a Linux x86-64 library root before
publication. The verifier matches the emitted acquisition, drop dispatch,
and release pins, checks one release attempt on success and none on failed
acquisition, and checks both typed literal returns against the provider's
actual result guarantee. Refinement is restricted to its plain public
function contract. A changed release pin or a return outside the guarantee
refuses the proof. The caller's resolved edge still carries the plain
public contract, which permits a negative result and cannot establish the
private guarantee.

Shared workspace verification checks this bounded provider under its
existing Linux binding before commit. It discharges exactly the matching
cleanup, body conformance, and public refinement obligations after checking
the emitted facts. The existing body and refinement history rows bind the
provider proof digest in their context. All remaining obligations still
go through the ordinary verifier. A local call can require refinement at
its own edge, even when the provider's standalone refinement has been
checked. Such a call remains unsupported until independently discharged.

A private provider rule adds a body proof and a refinement obligation at
each call to that provider, even though the caller's required contract is
still plain. Import reports unchecked. A Linux-pinned caller with one bare qualified
call and a plain contract can use an imported provider's matching plain
public guarantee. The verifier regenerates the exact provider snapshot's
scoped plan, rechecks the provider's own cleanup and result obligations, and
discharges only that caller edge's refinement. The caller report carries
the public contract and proof digest. It exposes no private return facts.
A caller requiring a stronger guarantee remains unsupported. A portable
caller cannot use this Linux-only route, even when the provider passed
independent verification.

    cargo test --manifest-path draft/build/server/Cargo.toml --lib native::exact_layout_tests::cleanup_exit::own_linux_cleanup_provider_checks_both_returns_before_publication -- --exact
    cargo test --manifest-path draft/build/server/Cargo.toml --lib native::exact_layout_tests::cleanup_exit::own_cleanup_provider_commits_and_imported_caller_still_uses_public_contract -- --ignored --exact


### Repeated imported-provider verification

Every successful plain Linux caller attempt checks the exact public edge
and its empty required rule set once. It validates the provider snapshot,
regenerates its scoped plan, and runs the remaining provider checks. The
first attempt also lowers the selected library root and checks both
release arms. The plain caller has no behavioral assertion, so this
path generates no separate caller solver theorem.

The existing timing journal now isolates the public domain, provider
validation, scoped planning, library lowering, release arms, and remaining
checks. The imported caller regression verifies twice and commits in the
same server instance. Set the journal path before running it.

    journal=$(mktemp)
    LLMLANG_TIMING_JOURNAL="$journal" cargo test --manifest-path draft/build/server/Cargo.toml --lib native::exact_layout_tests::cleanup_exit::own_cleanup_provider_commits_and_imported_caller_still_uses_public_contract -- --ignored --exact

For an exact imported provider, the server can reuse the result of native
emission and both typed cleanup arms within the same process. Before
consulting the bounded cache, it validates the provider again, rebuilds
its scoped plan, and freshly resolves the cleanup facts. The key binds the
provider snapshot, transitive dependency snapshots and registry, selected
Linux implementation and public contract, owner and acquisition/disposal/
release premises, and verifier implementation. It stores only successful
native proofs. Caller edge checks and remaining provider obligations still
run on a hit. Published or imported verification rows supply no cache
entry.

Use `imported cleanup native proof cache hit` to distinguish a warm hit
from library lowering and release-arm work in the timing journal. The
regression repeats verify and commit for each of two otherwise equivalent
provider publications with different versions. Each first attempt must
lower and check both arms, and repeated attempts should retain the same
proof digest without those stages. The regression also retains the
unchecked broken-provider refusal.

The verify and commit `cache_stats` responses include optional
`native_cleanup_proofs.hits` and `native_cleanup_proofs.misses` when an
eligible imported provider actually reaches the process-local lookup.
The group is absent on unrelated calls. The existing generation totals
still count the underlying cache lookup. Solver verdict, package history,
and certificate counters retain their existing meanings.
