# TODO — plan-classes stage: managed regions and all-or-nothing publication (C07)

This stage implements the C07 slice of plan-classes.md on top of C01–C06:
managed regions with validated admission, a scoped read view, a
non-suspending exclusive candidate update, atomic publication at the honest
`transaction_commit` boundary, and the fail-closed update-protocol rejects.
C08+ must address the items below; none of them is silently missing from
the implemented surface.

## Delivered in this stage

- **The managed-region surface** (`regions.rs`): four reserved source
  primitives of the record fragment — `region_admit`, `region_lock`,
  `region_unlock`, `region_publish` — with documented contracts. A bare
  call of one of these names is always the primitive (the reservation model
  of `call`/`Some`/`Ok`/`Err`), never an interface binding. The lock and
  unlock spell the ONE shared-memory synchronization primitive of the
  slice: a scoped mutex dedicated to managed regions. No general thread or
  atomic primitive exists.
- **Admission validates role mappings** (`regions::admit_region`): a
  managed region is an aggregate revision whose members map a `domain`
  state contract's roles by name, with the member's exact revision equal to
  the role's pinned structure reference. `region_admit` takes ownership of
  the initial values (a plain record literal), validates the mapping, and
  returns the handle; the construction asserts establish the initial domain
  rules over it. A member that carries a role's name under another revision
  is an invalid role mapping; an aggregate that no contract name-covers
  admits nothing (raw access without an admitted contract); two competing
  contracts over one aggregate are rejected; a plain literal of an admitted
  aggregate bypasses nothing — regions admit through `region_admit` only.
- **Scoped read view**: a shared borrow of the handle is the bounded view —
  it observes exactly one published version for its lifetime, because the
  published state is only ever mutated by one atomic publication. The
  verifier binds a domain contract's roles to the same-named member places
  of any admitted instance (`regions` and per-role `member` pins in the
  state program), so two roles of one revision (source and destination
  accounts) resolve to their distinct places — the C05 deferred item
  "witness replay through ambiguous component paths" is closed.
- **`transaction_commit` moved to the actual publication** (`state.py`,
  `state_obligations.rs`): a rule due at this boundary discharges at
  `region_publish` — the commit point asserts the domain's preconditions,
  transition rules (over the stage-to-publish interval: `before` = the
  published entry state, `after` = the staged candidate), and invariants
  over the candidate, then swaps the candidate into the published place in
  one parallel assignment. Invariant-kind rules remain subject to every
  earlier observation (exposure asserts) and the exit still reports them;
  transition-kind rules at this boundary are publication-only — a
  staged-and-failed update completes no publication interval and preserves
  the prior version. A structure-attached rule at this boundary has no
  publication point and is an authoring error; a domain rule requires an
  admitted region mapping (name-cover), and a write into managed state
  outside the update protocol is rejected everywhere it appears.
- **Non-suspending exclusive candidate update** (`state_obligations.rs`
  walker): `region_lock` opens one exclusive scope; the update stages an
  independent candidate with `region_admit` (a copy of admitted stageable
  state — copyable components copy out of the borrowed receiver, C07
  staging), writes only the candidate, takes bounded reads of the published
  version around the publication, and publishes as one version. The scope
  is straight-line (lock, unlock, and staging outside branches; publication
  may happen in a guarded branch), and failure destroys every staged
  candidate with the scope. The verifier semantics tag advanced to
  `llmlang-state-verifier/v3`, so every pre-C07 run is ineligible by
  construction.
- **Irreversible external effects stay after publication**: the state
  fragment admits no foreign or native callee inside a managed update at
  all (the C05 fail-closed rule); a verified effect disjoint from the
  affected state may run around the publication (the ADR frame rule). The
  sequenced effect-after-publication form needs the callable-effect
  mechanism (plan-threads T07) and remains deferred below.
- **The runtime primitive is a declared boundary** (`regions::boundaries`):
  the scoped mutex has no target lowering in this edition (plan-threads
  T05–T06 are unimplemented), so a native build of an update protocol is
  rejected with that boundary named, and every callable that references a
  primitive carries an ASSUMED contract row (`kind: "region_primitive"`,
  outcome/effect documentation, a stable contract identity) in the
  verification report — ADR-040 style. The verification model proves the
  update without the mutex: candidates are private and the publication is
  one assignment.
- **Update-protocol rejects, fail-closed**: transactions never overlap (a
  second lock) or nest (a call from an open scope to a transaction opener,
  derived by token scan); neither view escapes its callback (the candidate
  and the locked handle cannot be returned or handed out — an exclusive
  hand-off of the locked region and any candidate exposure are rejected, a
  tentative candidate is consumed by the publication and destroyed with the
  scope); suspension with a tentative reference stays rejected at authoring
  as outside the fragment (the C06 stance — no lock or tentative managed
  reference crosses suspension); raw or native access without an admitted
  contract is rejected at `region_admit`/`region_lock` and at every write
  outside the protocol.
- **Witness replay over the publication model**: a `transaction_commit`
  counterexample resolves `before` through the region's member symbols and
  `after`/invariant reads through the staged candidate's symbols
  (`_resolve_publication_term`), and the publication asserts capture their
  state on an assume before the assert, so the replay reads the staged
  state. Failure resolution names the region aggregate for a domain
  contract (`region_contracts` in the state report; `state_structure`
  falls back to it).
- **Call-site temporaries**: the state lowering now indexes call
  temporaries per call site, so one callable may call the same reader
  twice (the barrier reads do), and a backend batch with no scalar
  functions but a due state program verifies through the state program
  alone.
- Acceptance cases as e2e tests (`check_managed_regions` in `mcp_e2e.py`):
  the 9/4 → 6/7 transfer with one matching journal entry, verified with
  both barrier reads (the mid-update read observes the old version by
  frame; the post-publication read observes the new one), admission and the
  scoped reader, the ASSUMED primitive rows, and the domain obligation
  rows for the update and the admission; the insufficient-funds and
  credit-overflow rejects at the publication boundary with confirmed
  witnesses; the injected journal failure rejected as one version with the
  old journal in the counterexample; the invalid role mapping, the
  unadmitted lookalike, the plain literal of an admitted aggregate, the
  nested and overlapping transactions, the candidate/handle escapes, the
  suspension with a tentative reference, and the raw writes inside and
  outside a scope; Rust unit tests for the admission mapping, the
  primitive token scan, and the ASSUMED boundary rows.

## Deferred to later stages (do not implement in this stage)

- **The scoped mutex as a runtime.** The synchronization semantics of
  plan-threads T05–T06 (and the scheduler of T07–T08) would give
  `region_lock`/`region_unlock` a target lowering and the read view a
  real snapshot primitive. Until then the primitive is a documented
  ASSUMED boundary and its native build is rejected; the verification
  model needs no mutex, because candidates are private and publication is
  one assignment.
- **Suspension exposure as a mechanism** (unchanged from C06): tracking a
  suspension that exposes staged state requires the shared callable-effect
  surface of plan-threads T07. The conservative rejection of suspension
  forms is the implemented slice; the minimal conflicting program is
  `{ region_lock(self); let mut candidate = region_admit(..); ..
  candidate.await; .. }` under any admitted region.
- **Irreversible external effects sequenced after publication.** The ADR's
  staged-effect protocol (prepare, verify, publish, then release staged
  effects) needs an outcome model the record fragment does not carry
  (error channels, plan-threads effects). The slice enforces the rule
  conservatively: no foreign effect inside a managed update; a verified
  disjoint effect may run around the publication.
- **Regions across callables and multiple regions per callable.** The
  scope discipline is per callable: one open transaction at a time,
  sequential scopes allowed, publication of the open scope only. A region
  handed through several callables (an update protocol split over helper
  callables) is not modeled; the state functions reject such callees
  fail-closed today (native/builtin callees are already outside the
  profile).
- **Stageable state beyond copyable components.** The first slice stages
  only values whose state can be copied without duplicating resource
  ownership or causing effects (ADR-054). Resources that cannot be safely
  staged require an admitted update strategy (a later design).
- **Loops, matches, closures, bound values, and `%` arithmetic** in state
  callables remain unsupported (fail-closed with a report reason), as do
  writes through shared borrows or owned record parameters and state
  functions with an error channel; C08+ refines the modeled fragment as
  the ownership surface grows.

## Known limitations within this stage

- **`transaction_commit` invariants are also exit postconditions.** The
  published state satisfies them at every observation, so the procedure
  spec reports them at the observable return (the exposure rule). The
  transition rules are publication-only; their interval is per publication,
  not the whole callable.
- **The domain role mapping is one level deep.** Roles map to direct
  members of the region aggregate. A region of regions (nested aggregates
  mapping one contract) would need composed member paths; the admission
  mapping and the verifier bind top-level members only.
- **One domain contract per region.** Two contracts mapping the same
  aggregate by role name are a competing-admission error. A region needing
  two domains needs the composed-contract design of a later stage.
- **`region_publish` requires tracked fields.** The publication swaps the
  tracked surface of the aggregate; a region revision with an empty
  tracked surface (no contracted members) is rejected at the lowering.
- **The update protocol rejects exclusive receivers' outer mutation.** An
  exclusive receiver of a region revision cannot be mutated by any called
  operation during the update (the exposure discipline); readers share the
  region read-only. A mutation helper would need the protocol split over
  callables (deferred above).

## Known limitations carried from C01–C06

- **Overflow is a proof failure, matching the runtime.** The record
  fragment compiles with `-C overflow-checks=yes`, so the verifier asserts
  the bounds at every `+`, `-`, `*`, and `/`. Managed updates guard their
  writes (the acceptance fixtures bound the amount and the journal count);
  the sum check uses arithmetic that cannot overflow its verification
  representation (balances capped at 1e9, sums at 2e9).
- **Scalar and floating granularity is contour-level** (unchanged): any
  due scalar obligation re-runs the whole scalar batch; the cache skips
  the contour when every scalar obligation is cached.
- **Assumption-based proofs are not cached** (unchanged): implementations
  whose checks resolve through primitive boundary models — now including
  the region primitives — never receive run rows; their assumption basis
  is not part of the obligation context yet.
- **Tool versions live in the run's `toolchain_digest`, not in the
  obligation `verification_context_hash`** (unchanged).
- **Unknown and timed-out outcomes are never cached by construction**
  (unchanged), and a contract probe without obligation rows always re-runs.
- **State-scope callers' call-compatibility rows are never cached**
  (unchanged): the rows stay due (fail-closed) and publication is blocked
  by the unsupported proof regardless.
- **Authored catalog names resolve against the batch's selected version at
  creation time** (C03 limitation, unchanged); declaration batches are
  separate from writer batches throughout the fixtures.
- **`self` receivers rename in the emitted translation unit** (C03/C04
  limitation, unchanged). **Borrow scoping** (C03): borrows remain direct
  call arguments.
- **Refinement for re-bound providers**: a provider whose provided contract
  differs from the bound interface's public contract stays unsupported
  (the state verifier proves conformance, not refinement).

## Server daemon mode

- The MCP supervisor and `upgrade_server` do not manage socket daemons:
  they launch and supervise stdio children only. Upgrading a daemon is a
  manual stop-and-restart on the same state directory.
- The socket transport runs one thread per connection with all state access
  serialized behind a single global mutex. This preserves the single-server
  semantics but caps throughput: a long verification request delays every
  other session, and connection threads add no parallelism beyond I/O.
- Daemon diagnostics append to `<socket-path>.log` without rotation or size
  limiting; long-running daemons need external log management.
- The `--daemon` detach re-executes the server binary and waits for socket
  readiness by probing connections. It does not support systemd socket
  activation (listener fd passing), and the detached child stays in the
  caller's session rather than a new login session.
- Unix socket paths are bounded by `sockaddr_un` (`sun_path`, about 108
  bytes); longer `--socket` paths fail at bind time.
- Socket access control is file permissions (`0600`) only: any process of
  the same OS user may open a session, and sessions carry no per-connection
  authorization beyond that user's authority.

## Environment notes

- The server verifier needs `z3-solver` (`pip3 install --user
  --break-system-packages z3-solver`), Boogie 3.5.8 (dotnet tool at
  `~/.dotnet/tools/boogie`), and the environment variables
  `DOTNET_ROOT=~/.dotnet` plus `~/.dotnet/tools` on `PATH` when running the
  Python e2e suites, and `~/.cargo/bin` on `PATH` so the native build uses
  rustc 1.95 (the system rustc 1.75 rejects `core::mem::offset_of!`, which
  the record layout assertions emit). Without them the suites fail at
  solver or layout steps; both reproduce on the C04 base revision for the
  solver case.
- The state verifier shares the scalar route's 30-second Boogie deadline.
  A genuinely undecidable compatibility probe (the `ustatic` fixture uses
  Fermat n=3 over unconstrained integers, which z3 4.8.12 cannot settle
  within the deadline) blocks publication as UNKNOWN; the explicitly
  requested `runtime` alternative tolerates the same outcome.
