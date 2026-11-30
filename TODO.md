# TODO — stage C05 (plan-classes.md) known limitations and deferred work

Stage C05 implements state-contract obligation derivation and verifier
integration (plan-classes.md C05, ADR-054's invariant boundaries and
ADR-026's compatibility policy) on top of C01 (identities), C02 (MCP
authoring), C03 (records, ownership, layout), and C04 (receiver
operations). Stages C06+ must address the items below; none of them is
silently missing from the implemented surface.

## Delivered in C05

- **Footprints and obligations** (`draft/src/server/state_obligations.rs`):
  typed access and write footprints derive from each callable's source —
  direct writes to tracked state places, record-literal constructions,
  whole-record copies, and mutations through calls (exact pins, qualified
  operations, dot calls). One `state_contract` obligation row derives per
  (callable, affected revision, contract, rule); the row reuses the SPG
  obligation columns (`public_contract_hash` carries the state contract,
  `struct_impl_hash` the affected revision) and a verification context hash
  over the language edition, the exact access/write footprints, the
  contract's declared boundaries, and the verifier semantics tag
  (`llmlang-state-verifier/v1`). Any rule, provider, or footprint change
  yields new obligation identities and contexts, so prior evidence is
  ineligible; the ChangeSet flow re-derives rows and drops runs for
  inactive obligations. Domain contracts whose rules span view-shaped
  roles (no exact structure reference) are rejected as underivable.
- **Verifier integration** (`draft/build/server/scalar_verification/state.py`,
  wired through `scalar.py`): each state-scope callable lowers to Boogie —
  parameters of contracted revisions carry per-field symbols (exclusive
  receivers add current-state out symbols), the entry assumes the invariant
  of published parameters (construction establishes the invariant without
  assuming it at entry), arithmetic keeps the fragment's overflow-abort
  discipline (bounds and divisor asserted at each operation), and the exit
  ensures the invariant plus the operation-interval transitions for every
  observable instance. Write-boundary rules assert after each write over
  that write's interval, with per-write snapshots of the transition reads.
  Callees verify as modular `required_` spec procedures; a caller's proof
  observes the callee's ensured post-state. Counterexamples replay against
  the Contract IR with the entry premises and report confirmed
  before/after states.
- **Compatibility modes** (ADR-026 with the fail-closed static default): a
  per-contract probe havocs the role state and checks the invariant
  conjunction for satisfiability (`assume conj; assert false;`). A probe
  that verifies is a proven contradiction and rejects in every mode. An
  unknown or timed-out probe blocks under `static` and is tolerated only
  when the contract explicitly requested `runtime` (individual rules
  remain due in every mode). `disabled` skips the probe entirely.
- **Publication gate**: the C02 interim blanket gate is gone; a missing,
  unknown, unsupported, or failed required state proof blocks commit.
  Unsupported required proofs (bodies outside the modeled fragment) are
  reported per callable with the reason and block publication.
- **Failure resolution** (`draft/src/server/verification_report.rs`): a
  state failure names the exact function, structure revision, violated
  contract and rule, boundary, and the affected role/field paths, with the
  counterexample's before/after states; contradictions name the contract
  and its mode; unknown static compatibility is a failure, not a silent
  success.
- Acceptance cases as Rust unit tests (`state_obligations.rs`: predicate
  lowering and type checking, exact-footprint context hashing, revision
  and domain role binding, provided-rule operands) and the
  `check_state_verification` blocks in `mcp_e2e.py` (valid account,
  negative constructor and mutator, passing and failing transitions with
  before/after counterexamples, contradiction, unknown static
  compatibility, the runtime and disabled alternatives, stale evidence on
  rule/provider/footprint changes).

## Deferred to later stages (do not implement in C05)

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
  error must expose valid state") requires an outcome model the C05
  fragment does not carry.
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

## Known limitations within C01–C05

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
