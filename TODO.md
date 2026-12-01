# TODO — plan-classes stage: verification runs as the proof cache

This stage (between C05 and C06 in plan-classes.md) implements the
`verification_runs` evidence cache on top of the completed C01–C05 stages:
every discharged verification obligation is recorded as a run row in the
package-local `verification_runs` table, valid positive runs skip the
verifier, and the report marks each piece of evidence as fresh or inherited.
C06+ must address the items below; none of them is silently missing from the
implemented surface.

## Delivered in this stage

- **Run records and the writer** (`draft/src/server/verification_runs.rs`):
  a run row per discharged obligation with `run_id` (content address over
  the obligation hash, status, toolchain digest, clock, and evidence
  reference), `obligation_hash` (graph pin), `status` (positive outcomes
  only), `toolchain_digest`, `evidence_ref`, `checked_at` (the server's
  monotonic run clock — no wall-clock timestamps, so snapshots stay
  deterministic), plus two documented record columns
  (`verification_context_hash`, `implementation_hash`; see
  `draft/build/library/proto/spg.proto`). Recording replaces the previous
  run of the same kind for the same obligation; recording never writes from
  cached report entries, so reuse never rewrites a run.
- **Cache lookup and due sets** (`draft/src/server/verification_runs.rs`,
  `draft/src/server/lib.rs`): a run is an eligible cache entry only when its
  status is positive, its toolchain digest matches the current verifier
  toolchain (probed once per server process via the backend's `toolchain`
  action), and its context hash matches the active obligation. Anything else
  is due and re-runs. Negative outcomes (`REJECTED`, `ERROR`, `UNKNOWN`,
  timeouts, unsupported proofs) are never persisted, so they always re-run.
- **Selective verification**: the state contour is per-callable (cached
  callables lower to their `required_` spec only,
  `scalar_verification/state.py` takes `due_functions`/`due_contracts`) and
  per-contract for compatibility probes; floating jobs are per check; the
  scalar Boogie batch is contour-granular (it skips only when every
  scalar-contour obligation is cached). Scalar-kind rows of state-scope
  callables are discharged by the state contour and gate the state batch,
  not the scalar batch. Report entries carry `"evidence": "fresh"` or
  `"cached:<run_id>"`, so inherited evidence is never presented as freshly
  verified, and a cached entry can never upgrade a fresh failure.
- **Invalidation**: obligation identities re-derive on every ChangeSet and
  `obligations::replace` drops the runs of inactive obligations, so a rule,
  provider, or footprint change invalidates exactly the affected evidence
  and leaves unrelated obligations cached. Compatibility probes are cached
  per contract and pinned to the contract's lexicographically smallest
  active obligation row; a probe run never discharges its anchor obligation.
  The C05 wholesale clear of `verification_runs` in ChangeSet application was
  replaced by this selective retention (the frozen stale-evidence cases hold
  unchanged, because their batches genuinely change every identity).
- **Persistence**: runs are package-local and travel with the package:
  commit folds the verification's runs into the staged snapshot (the
  snapshot identity covers them), a fresh import carries them in the dump,
  and a workspace re-opened from a snapshot recognizes the cache. Working
  copies normalize obligation rows on open (a snapshot may predate the
  scalar evidence rows; import tolerates their absence and nothing else).
- **Scalar evidence obligations**: `body_conformance` and
  `public_refinement` rows now persist per local callable and binding
  (derivation mirrors `verification_report::behavioral_checks` exactly), so
  the scalar contour's evidence is keyed per obligation; `validate_sources`
  compares them exactly like the other kinds.
- Acceptance cases as Rust unit tests (`verification_runs.rs`: run-row
  identity, cache validity rules, per-kind recording, probe anchoring, cache
  entry synthesis) and the `check_verification_runs` block in `mcp_e2e.py`
  (fresh recording with markers, the all-cached repeat verify, commit →
  dump → fresh import → cached verify, footprint invalidation with
  unaffected obligations staying cached, and rejected-then-fixed evidence
  that is never cached).

## Deferred to later stages (do not implement in this stage)

- **C06 — composition and observation checks.** Enclosing obligations over
  component writes, exposure by callback/reference escape/shared
  publication/suspension, and per-observation placement (instead of the
  conservative every-write and every-exit placement) are C06. Minimal
  conflicting program for the conservative placement:
  `{ self.balance = -1; self.balance = 0; }` under an `operation_exit`
  invariant is rejected today; C06's observation analysis admits the
  private transient state.
- **C07 — managed regions and atomic publication.** `transaction_commit`
  rules currently discharge at the operation exit (every earlier
  observation of the affected state); the managed-commit boundary with
  staged candidates and all-or-nothing publication is C07.
- **State functions with an error channel.** A callable whose result is
  `Result<…>` is unsupported (the record fragment has no error lowering
  yet). Minimal conflicting program: `(self: &mut bank.Account, amount:
  I64) -> Result<Unit, TransferError>` under any attached invariant. The
  relevant rule: ADR-054's operation_exit table row ("both success and
  error must expose valid state") requires an outcome model the C05 fragment
  does not carry.
- **Scalar callees from state functions.** A state callable calling a
  scalar (source-dialect) callee is unsupported: the scalar pipeline's
  two-outcome model has no counterpart in the record fragment. Minimal
  conflicting program: a mutator body containing
  `call("<scalar-impl>", "<contract>", x)`. The relevant rule: the call
  pin's contract obligations require the callee's verified procedure.
- **Loops, matches, closures, bound values, and `%` arithmetic** in state
  callables are unsupported (fail-closed with a report reason); C06/C08
  refine the modeled fragment as the ownership surface grows.
- **Writes through shared borrows or owned record parameters** are
  unsupported (an exclusive receiver or a local is required); the
  verifier reports the callable instead of guessing alias intent.
- **Structure-typed (nested) shape fields** in predicates or tracked
  writes are unsupported; composition footprints are C06.

## Known limitations within this stage

- **Scalar and floating granularity is contour-level.** The scalar Boogie
  batch verifies a whole proof scope, so any due scalar obligation re-runs
  the entire batch (and re-records its obligations as fresh). Per-check
  selective scalar emission would require restructuring the scalar
  verifier's procedure builder; the cache still skips the whole contour
  when every scalar obligation is cached. Floating jobs are already per
  check.
- **Assumption-based proofs are not cached.** Implementations whose checks
  resolve through primitive boundary models (`primitive_boundaries`
  dependencies) never receive run rows: their assumption basis is not part
  of the obligation context yet. Caching them requires pinning the
  boundary identities in the verification context hash. Same for floating
  checks that report `primitive_assumptions`.
- **Tool versions live in the run's `toolchain_digest`, not in the
  obligation `verification_context_hash`.** Obligation identities are
  derived at ChangeSet time from package content only, so a dump's
  obligation identities cannot depend on the verifying machine's tools; the
  run-level digest gives the same invalidation guarantee (a toolchain
  upgrade makes every cached run ineligible) without probing solver
  binaries during derivation.
- **Unknown and timed-out outcomes are never cached by construction** (only
  positive statuses are recorded), and the compatibility probe of a
  contract without obligation rows — no callable writes its revision —
  always re-runs. Neither case is reproduced in a test: the unknown-probe
  path is covered structurally by the positive-only recording rule and the
  C05 `ustatic` fixture remains too slow to duplicate.
- **State-scope callers' call-compatibility rows are never cached.** A
  state callable's edges have no scalar body disposition and the state
  verifier rejects such calls as unsupported today, so their evidence has
  no positive contour; the rows stay due (fail-closed) and publication is
  blocked by the unsupported proof regardless.
- **Evidence rows in legacy snapshots.** A dump written before this stage
  lacks `body_conformance` and `public_refinement` obligation rows; import
  tolerates exactly that absence (stored rows must never disagree with the
  derivation), and `open_workspace` re-derives them for the working copy.
  A workspace verified before opening such a snapshot re-runs the scalar
  contour once (its evidence rows carry no runs yet), then caches.

## Known limitations carried from C01–C05

- **Overflow is a proof failure, matching the runtime.** The record
  fragment compiles with `-C overflow-checks=yes`, so the verifier asserts
  the bounds at every `+`, `-`, `*`, and `/`. A mutator whose addition can
  overflow the invariant's range fails verification; passing mutators
  either guard their writes with a branch or operate under two-sided
  invariants (see the `bank.Vault` and `timer.Timer` fixtures). Requires
  rules cannot reference receiver fields, so an unguarded unconditional
  addition under a one-sided invariant is unprovable in this slice.
- **Refinement for re-bound providers.** A provider whose provided
  contract differs from the bound interface's public contract stays
  unsupported (the state verifier proves conformance, not refinement);
  equal public/provided pairs verify. The stale-evidence fixture re-binds
  under a new interface name instead.
- **Authored catalog names resolve against the batch's selected version at
  creation time** (C03 limitation, unchanged); declaration batches are
  separate from writer batches throughout the fixtures.
- **`self` receivers rename in the emitted translation unit** (C03/C04
  limitation, unchanged).
- **Borrow scoping** (C03 limitation, unchanged): borrows remain direct
  call arguments.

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
