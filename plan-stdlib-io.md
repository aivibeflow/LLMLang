# Port synchronous file I/O to LLMLang

The original Linux x86-64 port covered seven regular-file operations.
[ADR-060](draft/adr/060-stdlib-io-sync-files.md) also specifies three
standard-stream constructors. The [published version](draft/packages/stdlib/versions.json)
at this review is `stdlib` 0.9.42. Its [backend matrix](draft/packages/stdlib/README.md#available-backends)
lists hosted Linux x86-64 and Apple Silicon macOS. Pin the exact package,
edition, target, dependencies and toolchain for each run. For [supported replay](draft/adr/079-release-only-package-migration.md),
preserve published signatures and hashes. Use current fixtures for
legacy behavior outside release transitions.

## Synchronous migration

IO01–IO06 are the six migration steps. Apply them to the selected edition
and target. The original Linux port has implementation evidence. Rerun
the relevant checks when that selection changes and report unsupported
cases. Linux syscall evidence applies only on that boundary.

### IO01. Call-site safety

Follow [ADR-064](draft/adr/064-callable-safety.md). In the legacy
`2.5.8.1.1` edition, preserve canonical `safe` and `unsafe` signature
prefixes, the inference rules for unqualified signatures and their
original identities. Reimport a legacy wrapper fixture and verify that an
unguarded call requiring `unsafe` still fails.

In an edition adopting contract-based safety, reject both prefixes.
Encode caller obligations as `safety_requires` in the contract. Check
actual arguments against the required premises and reject a provider
that strengthens public requirements. Require a checked adapter or
applicable explicit trust boundary for legacy calls. Inside a wrapper,
justify every low-level operation in its lexical `unsafe` block. Test
that the block alone supplies no proof. An implicit cleanup provider
must establish its own premises given only the exclusive borrow of
the initialized owner. Block publication on an undischarged required
obligation. Keep legacy test evidence separate from adoption.

### IO02. Descriptor authority

**Depends on IO01.** Apply [ADR-063](draft/adr/063-structure-cleanup.md)
and [ADR-065](draft/adr/065-affine-resource-contracts.md). A trusted
successful acquisition issues fresh affine authority tied to that
acquisition and descriptor. Transfer it on move, lend access on borrow
and consume it on either returned Linux close outcome. A numeric copy
has no release authority, including after descriptor reuse. Reject
fabrication, duplication and substitution through literals, aliases,
moves and foreign boundaries. Distinguish the compiler's nominal
descriptor checks from general proofs of resource transitions.

### IO03. Exact binding

Resolve the owner type inside results and borrows through the exact
package and target selection. Keep the resolved pins for acquisition,
use and cleanup together. Reject a mixed revision or target even if
the numeric field layout matches. Preserve earlier type and function
identities in their own profiles.

### IO04. Linux ABI

**Depends on IO01.** Derive pointers and lengths from live slices,
construct a NUL-terminated path and provide correctly laid out writable
storage for metadata. Check lifetimes and result bounds. Preserve the
[raw Linux return domain](draft/adr/059-linux-syscall-result-domains.md)
until translation to portable results. Record the approved native
assumptions for the exact operations used.

### IO05. Operation bodies

**Depends on IO02, IO03 and IO04.** Use ordinary LLMLang bodies for
`open`, `read`, `write`, `seek`, `close`, `read_exact` and `write_all`.
Cover `stdin`, `stdout` and `stderr` in the stream profile. Attach
cleanup to the owning structure. Distinguish the following paths.

| Path | Owner and release behavior on Linux |
| --- | --- |
| Native acquisition fails | Return an error with no owner and zero release attempts. |
| A descriptor is acquired but validation fails before returning the handle | Release the new descriptor once before returning the error. A failed stream constructor releases only its duplicate. |
| A borrowed transfer or seek fails | End the borrow and retain the same live owner. Preserve the specified partial progress. The caller can use the handle again. |
| Explicit consuming close | Empty the owner before the one syscall attempt. Report its result. On success or error, subsequent cleanup skips release. |
| A live owner leaves scope on an exit with guaranteed cleanup | Invoke the selected cleanup once. Moving the owner transfers that obligation. |

### IO06. Public parity

**Depends on IO05.** Import, build and run ordinary callers. Check the
seven file operations and three constructors separately. Cover access,
creation, nonregular files, partial transfers, interruption, EOF, seek,
portable error categories, stream redirection, explicit close and
automatic release. Reject forged owners, protected-field writes and
reuse after move. Check legacy primitive lowering on applicable release inputs or focused fixtures.
Check that the Linux file path uses the common syscall boundary. Use the
separate [Darwin integration checks](draft/build/server/README.md#apple-silicon-file-and-stream-io)
for that backend.

**Required pipe regression.** Redirect descriptor 0 to a pipe containing
two known bytes. Acquire `stdin()` and check that its owned duplicate
is distinct from descriptor 0. A seek from the start to zero must return
`Unsupported`. Read one byte through the same owner and require
`Bytes(1)` with the first byte. Close the owner and leave scope. Observe
one close attempt on the duplicate and read the second byte through
descriptor 0. Repeat on a fresh fixture with implicit cleanup replacing
explicit close. Verify the count by acquisition identity. Record these
as execution checks separately from IO08's proof requirements.

### Historical evidence

[ADR-060](draft/adr/060-stdlib-io-sync-files.md#implementation-and-validation)
records the Linux source port in 0.7.0. In 0.9.1 the Linux implementation
used compiler-enforced descriptor authority for construction, moves,
borrows and release, and stored public enums and immutable literals in
the package constants table. The archived compatibility representation
remains recoverable from Git history.

The [single-owner cleanup obligation](draft/build/server/tests/structure_cleanup_target.py)
checks explicit scalar transitions for one abstract owner. Every exit
requires an empty owner. The model permits one release attempt after
successful acquisition and zero after failed acquisition, regardless
of the explicit close result. The verifier rejects retained ownership
on a failed-close return and double release on a successful-close
path. The scalar model alone does not establish native scope-exit
behavior. The bounded provider checks below add evidence for one
selected path. Syscall effects remain trusted.

## First native cleanup obligation

### IO07. Direct provider cleanup

**Depends on IO02, IO03 and IO04.** Keep the bounded provider
regression separate from the pending public borrower proof in IO08.
The intended scope is one Linux x86-64 descriptor acquired in its
declaring package and an immediate return after successful acquisition,
including a direct error return. The [provider fixture](#provider-owned-proof-fixture)
checks the two typed literal returns in that fixture. Do not extrapolate
to arbitrary error expressions.

The initializer is the accepted `resource::acquire` form,
with a fresh named local bound in the `Ok` arm. The failure arm returns
without an owner. The successful arm returns a scalar or owner-free error
value without moving, borrowing, or passing the local. Restrict the first
case to one own descriptor and no other fields or parents with cleanup.
Conditional consumption, nested owners, and unresolved calls remain
outside this case.

The [native selector](draft/src/server/native.rs) selects the provider
for the emitted Rust `Drop` body. The original reachable-record and
local-cleanup sets identified types without identifying the initialized
local or the exit that destroyed it. The [verification planner](draft/src/server/lib.rs)
reported an unsupported `structure_cleanup` row on that evidence alone.
Preserve this fallback whenever the exact emitted facts are unavailable.
A source call pin to a destructor would conflict with the restriction
that reserves the provider for destruction.

### Compiler and verifier boundary

Use these criteria to check the selected lowering and the limits of
the [provider fixture](#provider-owned-proof-fixture).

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

Apply the following outcomes within IO07 only.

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

## Next cleanup gates

### IO08. Borrowed file cleanup

**Planned. Depends on IO06 and IO07.** The previous MIR probe covers a
caller of `stdlib.io.stdin` that returns after `stdlib.io.seek` fails.
The selected public contracts do not establish that `stdin` returns
a live owner or that the exclusive borrow passed to `seek` preserves it.
Keep that required proof unsupported until those exact operations
supply both facts. IO07 uses direct acquisition without an intervening
borrow. Its private guarantee cannot fill this gap.

Check the successful acquisition, the end of the exclusive loan on
each result branch and the identity of the owner destroyed at each
covered exit. For the pipe error, verify both an immediate return and
a continuation through a read and explicit close. The continuation
also requires the read's loan-preservation evidence. Reject a missing
drop, duplicate attempt, replacement owner or changed provider using
stale evidence. Record the exact native assumptions and the remaining
unsupported exits. General aliasing, nested owners and arbitrary
implicit destruction require separate verification coverage.

### IO09. Coroutine cleanup effects

**Planned.** Start with IO05, [T07b](plan-threads.md#t07b-check-scheduling-effects-at-coroutine-boundaries)
and [T10](plan-threads.md#t10-implement-scopes-waits-and-cancellation).
Native acceptance requires [T12](plan-threads.md#t12-implement-pinned-stackful-fibers)
for stackful exits and [T13:offload](plan-threads.md#t13-add-worker-pools-and-movable-stackless-tasks)
for delegated worker settlement. Other T13 policies can proceed independently.

For an edition adopting [ADR-070](draft/adr/070-scheduling-effect-contracts.md),
check all reachable inline paths for both coroutine kinds. Include
indirect calls, callbacks, native providers and implicit drops on
normal, error and cancellation exits. Reject a possible `thread_block`
or an unknown bound on a required nonblocking path. Synchronous cleanup
provides no implicit offload.

Exercise an explicit transfer to an eligible native owner for a
potentially blocking release. Check submission, waiting and result
handling in the task separately from the worker operation. A cancellation
request cannot end the loan or authorize early release while the
matching invocation is pending. Require exactly one release after use
settles and completion only after required cleanup. Test rejection of
an inline fallback. Compare verification, commit and native build on
the same selection. Invalidate affected evidence on changes to the
consumed effect bound or syscall premises. This gate concerns coroutine
use. The synchronous OS-thread parity check remains IO06.

## Task register

| ID | Status | Depends on | ADRs | Edition / profile | Acceptance | Negative control | Evidence | Remaining |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| IO01 | partial | - | 063, 064, 079 | 2.5.8.1.1 and adopting edition | Preserve legacy signatures and verify caller premises | Reject unjustified raw access | Legacy cleanup fixture | Check safety_requires in adopting edition |
| IO02 | partial | IO01 | 063, 065 | Linux x86-64 | Track authority across moves and loans | Reject reused descriptor authority | Descriptor ownership fixture | Verify branch-dependent authority |
| IO03 | partial | - | 035, 061, 063 | Hosted file bindings | Resolve one owner revision per target | Reject mixed owner pins | stdlib 0.9.42 target bindings | Check mixed revisions across borrows |
| IO04 | partial | IO01 | 059, 060, 064 | Linux x86-64 | Validate slice lifetimes and result bounds | Reject expired buffers | Linux read-prefix proof | Check remaining ABI assumptions |
| IO05 | partial | IO02, IO03, IO04 | 060, 063, 065 | Linux x86-64 | Preserve borrowed owners and consume close once | Reject release after borrowed seek error | stdlib 0.9.42 file and stream bodies | Check all error paths |
| IO06 | partial | IO05 | 060, 063 | Hosted Linux and macOS | Check seven operations and three constructors | Detect duplicate close after pipe seek | Linux port and Darwin integration fixtures | Exercise explicit and implicit pipe cleanup |
| IO07 | partial | IO02, IO03, IO04 | 059, 063, 065, 069 | Linux x86-64 | Match provider exit and release pins | Reject stale release evidence | Provider cleanup and cache regressions | Check direct error returns beyond literals |
| IO08 | planned | IO06, IO07 | 060, 063, 065 | Linux x86-64 | Prove borrow preservation through failed seek | Reject skipped or duplicate release | - | Establish public owner and loan facts |
| IO09 | planned | IO05, T07b, T10, T12, T13:offload | 053, 063, 070 | Adopting coroutine edition | Settle delegated use before release | Reject blocking inline cleanup | - | Verify both coroutine kinds through emission |
