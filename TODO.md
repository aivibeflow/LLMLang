# TODO — stage C04 (plan-classes.md) known limitations and deferred work

Stage C04 implements receiver operations and bound methods
(plan-classes.md C04, ADR-054's static operation slice) on top of C01
(identities), C02 (MCP authoring), and C03 (records, ownership, layout).
Stages C05+ must address the items below; none of them is silently missing
from the implemented surface.

## Delivered in C04

- Operation resolution (`draft/src/server/operations.rs`): `value.operation`
  resolves through `<package>.<local-structure-name>.<operation>` in the
  owning package's selected operation catalog (the caller's resolved
  interface bindings carry it through the dependency closure). The selected
  provider must name its first parameter `self`, declare the exact receiver
  revision, and take shared/exclusive/owning mode. Stale receiver revisions
  (provider re-bound after a rebind) and ambiguous operation paths (another
  structure sharing the local name) are diagnostics.
- Dot calls lower to the same typed call as the qualified form
  (`records::lower_operations` rewrites the body before the whitelist and
  emitter see it), so both forms carry the same resolved `ImplHash`,
  required contract, and obligation rows. The receiver evaluates exactly
  once, before the arguments in order.
- Explicit bound method values: `pair.operation` produces the exact
  operation plus a captured receiver. Shared captures stay callable and
  leave the receiver readable, exclusive captures freeze the receiver for
  the bound value's scope, owning captures move the receiver and are
  consumed by their call. A bound value cannot move away from its binding,
  and a temporary receiver's capture is rejected (the borrow would escape).
  The lowering emits an ordinary local closure that forwards the operation's
  remaining parameters.
- Rejects: incompatible borrow modes on receivers (shared place under an
  exclusive receiver, borrowed place under an owning receiver, immutable
  local under an exclusive receiver), member-path owning receivers of
  non-copyable records (untracked partial move), stale receiver revisions,
  ambiguous operations, and escaping bound receiver borrows.
- Constructors are ordinary factories without a receiver; the qualified
  call form covers them, and the dot form rejects them ("first parameter
  must be named self").
- A borrowed whole place passes through a borrow parameter under its plain
  spelling (`f(p)` for `p: &probe.Pair`), which is the supply the dot form
  uses for its receivers and the shape the qualified form needs.
- Interface namespaces admit the operation convention: `probe.Pair.sum`
  publishes from package `probe` (`native_catalog` accepts namespaces under
  the package prefix).
- Acceptance cases as Rust unit tests (`records.rs`) and the
  `check_structure_operations` blocks in `mcp_e2e.py` (dot/qualified
  obligation equality, authoring negatives, stale-receiver rebind flow) and
  `native_build_e2e.py` (committed, built, executed packages: form
  equality, receiver-once ordering, owning consumption, independent
  receivers, bound values).

## Deferred to later stages (do not implement in C04)

- **C05 — state obligations.** Operation fixtures stay contract-free; a
  mutating operation does not yet derive or discharge state footprints and
  boundary obligations. C05 extends obligation derivation over the same
  resolved calls.
- **C06 — composition and observation checks.** Effect footprints through
  receiver calls, callback exposure, and suspension are C06.
- **C08 — inherited operations.** There is no lookup through parent
  operations; an inherited name resolves only through explicit parent
  projections once C08 lands them.
- **C09/C10 — protocols and dynamic dispatch.** Bound methods here are
  exact-resolved static calls with captured receivers, not dynamic
  dispatch; protocol slots and handles are later stages.
- **Intentionally shared mutable backing state.** Not expressible under the
  published rules: record fields are by-value, borrow descriptors are
  transient parameter modes, and ADR-054's interior-mutability abstractions
  are undeclared in this edition. Minimal conflicting program: two
  receivers of RT-05's shared-cell shape
  (`Shared { cell: &Cell }` as a stored field) are rejected because a
  borrow descriptor is not a field type and no abstraction authorizes
  writes through a shared receiver. Two receivers sharing state requires
  an explicit interior-mutability design decision.
- **Borrow scoping.** Unchanged from C03: borrows are direct call
  arguments; an exclusive pass-through argument is not frozen against a
  second pass-through in the same call (`f(p, p)` passes authoring and is
  rejected by the Rust compiler at build, fail-closed).
- **Bound-value lifetime precision.** A capture freezes its receiver until
  the bound value's scope ends (matching a live closure), not until its
  last use; NLL-style precision stays with the threads-plan ownership work.
- **Never-returning operations in dot form.** `terminates` tracks direct
  and qualified calls with `Never` results; a dot-form call with a `Never`
  operation does not end the path (use the qualified spelling or
  `loop {}`).

## Known limitations within C01–C04

- **Authored catalog names resolve against the batch's selected version at
  creation time** (C03 limitation, unchanged). A rebind therefore
  invalidates name-spelled record literals at the next validation: the
  stale-receiver fixture (`mcp_e2e.py`) authors its scenario in a package
  whose bodies carry no record literals, and stages a new provider only
  after the selection batch.
- **`self` receivers rename in the emitted translation unit.** A source
  parameter named `self` and its body references emit under the
  compiler-reserved `llmlang_` prefix; source locals and parameters are
  rejected under that prefix, so the rename cannot collide.
- **Scalar-signature functions cannot mention records** (C03 limitation,
  unchanged); every operation takes the native source path, whose
  behavioral obligations stay unproved (contract-free) until C05.
- **Same-batch consume-then-assemble** (C03 limitation, unchanged).
- **Layout staging happens at build time** (C03 limitation, unchanged).
- **Cross-package literal construction** (C03 limitation, unchanged);
  cross-package dot calls work through the pinned dependency's operation
  catalog.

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
  solver or layout steps; both reproduce on the C03 base revision for the
  solver case.
