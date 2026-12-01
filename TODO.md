# TODO — plan-classes stage: composition and observation checks (C06)

This stage implements the C06 slice of plan-classes.md on top of C01–C05 and
the verification-run cache: affected paths for embedded values, enclosing
obligations, exposure tracking at observation boundaries, and one
affected-state analysis for field access, borrows, and method calls. C07+
must address the items below; none of them is silently missing from the
implemented surface.

## Delivered in this stage

- **Nested state paths and composition shapes.** Shape fields and rule
  predicates accept dotted canonical paths (`inner.lower`) — ADR-054's
  "named-field view with canonical field paths". The attachment check
  (library `validate_structure_contract`) accepts a shape whose paths cover
  the declaration's scalar leaves exactly, resolved through embedded values;
  obligation derivation re-checks each attached shape against its revision
  and rejects mismatched kinds (authoring error, fail-closed). This closes
  the C05 deferred item "structure-typed (nested) shape fields".
- **Affected paths for embedded values** (`state_obligations.rs`): writes,
  reads, borrows, projections (`let inner = p.inner;`), component
  constructions, and dot calls reach through member chains. Each write
  carries the revision owning the written leaf plus the `enclosing` chain;
  `write_contract_pairs` derives the (revision, contract) duties for the
  leaf owner and every enclosing revision, and obligation rows follow those
  pairs — a direct component field write through the owner derives and
  discharges both the component's and the enclosing contract's rules.
- **Enclosing obligations** verified end to end: a mutator whose nested
  write breaks the enclosing rule (`self.inner.lower <= self.cap`) is
  rejected at its declared boundary with a confirmed witness; the guarded
  variant verifies; the nested write also discharges the component's own
  invariant over the flattened component symbols.
- **Exposure tracking at observation boundaries** (`state.py`): every call
  that hands instance state to a callee — shared/exclusive/owning borrow
  arguments, owned value arguments, and dot-call receivers (the same borrow
  form) — asserts the invariant rules whose affected paths the callee's
  exact footprint can observe, tagged `state exposure:` with the observation
  boundary. This is also what makes the modular scheme sound: the callee's
  body assumes entry invariants over its parameters, and the caller-side
  exposure assert establishes them before the call. A proven disjoint
  footprint (no read or write of an affected path, whole-instance writes
  counted as observing everything) runs without the assert — an unrelated
  effect may execute during private staging. Discarded call statements are
  kept in the body IR so their exposures and write-backs lower.
- **Placement at write / operation exit / earlier observation**: write rules
  snapshot and assert over the whole owner chain of the write; exit rules
  hold at every observable return for exclusive receivers, the record
  result, and their component views; observation rules hold at exposures.
  Construction asserts the component invariants of freshly built aggregates.
  This also admits the private transient state the C05 conservative
  placement rejected: `{ self.balance = -1; self.balance = 0; }` under an
  `operation_exit` invariant now verifies — the exit state is valid and no
  observation crosses the transient interval (a call exposing the receiver
  in between would force the invariant at the observation).
- **Verification contexts** carry the nested footprints and the enclosing
  chains, and the verifier semantics tag advanced to
  `llmlang-state-verifier/v2`, so every pre-C06 run is ineligible by
  construction. Nested-footprint invalidation is exercised end to end (a
  provider whose writes reach an extra tracked path re-verifies fresh while
  unrelated providers stay cached).
- **Conservative suspension stance** (documented, not a mechanism): this
  edition has no suspension mechanism (plan-threads T07 is unimplemented),
  so bodies containing `await`/`async` forms are rejected at authoring as
  outside the source fragment; the test documents the minimal conflicting
  program and the ADR-054 rule ("no lock or tentative managed reference
  crosses suspension") the checker would need the effect mechanism for.
- Acceptance cases as e2e tests (`check_composition` in `mcp_e2e.py`):
  callback observation orders over bounds `[*, *] -> [cap, cap]` (the
  lower-first write is rejected through the invalid observed midpoint even
  though the return state is valid; the upper-first order verifies), proven
  disjoint staging versus an affected-path observer, the enclosing direct
  component write, nested footprints with cached/fresh evidence, the
  nested reference escape, and the conservative suspension rejections; Rust
  unit tests for dotted predicate paths, the tracked composition surface,
  and the enclosing write-contract pairs.

## Deferred to later stages (do not implement in this stage)

- **C07 — managed regions and atomic publication.** `transaction_commit`
  rules currently discharge at the operation exit (every earlier
  observation of the affected state); the managed-commit boundary with
  staged candidates and all-or-nothing publication is C07.
- **Suspension exposure as a mechanism.** Tracking suspension exposures
  (an alias accessible from another task across a suspension point)
  requires the shared callable-effect surface of plan-threads T07 and the
  scheduler of T05–T08. The conservative rejection of suspension forms
  (above) is the implemented slice; the minimal conflicting program is
  `{ self.balance = next; next.await; next }` under any attached invariant.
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
  callables are unsupported (fail-closed with a report reason); C08
  refines the modeled fragment as the ownership surface grows.
- **Writes through shared borrows or owned record parameters** are
  unsupported (an exclusive receiver or a local is required); the
  verifier reports the callable instead of guessing alias intent.
- **Witness replay through ambiguous component paths.** When several
  embedded values of one revision live inside a single owner instance, the
  counterexample replay binds the role to the first matching component
  chain (`_role_bindings`), mirroring the one-instance-per-revision model
  of the C05 verifier. Multi-instance domains with per-instance exposure
  attribution await the domain admission work (ADR-054, C07).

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
