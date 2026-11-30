# TODO — stage C03 (plan-classes.md) known limitations and deferred work

Stage C03 implements record construction, field access, the minimal
ownership core, and target layout (plan-classes.md C03) on top of C01
(identities) and C02 (MCP authoring). Stages C04+ must address the items
below; none of them is silently missing from the implemented surface.

## Delivered in C03

- Record source surface in the native source dialect
  (`draft/src/server/records.rs`, `draft/src/server/native.rs`): record
  literals with declaration-order validation, checked field projections,
  member writes, deferred (`let mut pair: trace.Pair;`) initialization, owned
  and borrowed record values, and the authored signature forms `name`, `&name`,
  `&mut name` canonicalized to the exact-reference and borrow descriptors.
- The authoring-time ownership checker (`records::check_functions`): affine
  moves (use after move rejected), shared and exclusive borrows as direct
  call arguments (no escaping forms), per-member initialization tracking
  (uninitialized reads and partial exposures rejected), Copy derivation from
  components and `copy_policy`, branch and loop state joins, and closure
  capture rejection.
- Package-restricted fields (`field_access: owner`): construction from
  fields and every projection are checked against the declaring package,
  across project, dependency (pinned snapshot), exact-call, and
  imported-dump paths; exact hash pins grant no additional access.
- Target layout (`draft/src/library/layout.rs`): the C-compatible derivation
  for the pinned Linux x86-64 profile (internal and trailing padding,
  `packed`, explicit `alignment`), staged at build time as
  `structure_layouts` rows, verified against staged rows on import
  (`records::check_layouts`), asserted statically in the emitted translation
  unit, and compared against an independently compiled gcc fixture
  (`native_build_e2e.py`).
- Native lowering emits `#[repr(C)]` struct definitions with derived
  `Clone, Copy` only for copyable revisions, and `build_package` reports the
  layout descriptors of its defined structures.
- Acceptance cases as Rust unit tests (`records.rs`, `layout.rs`) and as the
  `check_structure_records` blocks in `mcp_e2e.py` (authoring negatives,
  cross-package visibility) and `native_build_e2e.py` (committed, built, and
  executed packages; C fixture comparison with gcc).

## Deferred to later stages (do not implement in C03)

- **C05 — state obligations.** C03 exposes only fully initialized values;
  the obligations from C05 (invariants at construction, transitions at the
  declared boundaries) are not derived or discharged. Record fixtures are
  contract-free (as the plan permits); a record function whose provided
  contract carries rules is unsupported and blocks publication, which keeps
  the fail-closed rule intact until C05 derives the real footprints.
- **C04 — receivers and bound methods.** `value.operation(...)` spellings,
  receiver modes on calls, and operation catalogs do not exist; a method
  call on a record is rejected loudly. Explicit operations remain ordinary
  functions with owned or borrowed parameters.
- **C06 — composition and observation checks.** Write footprints, affected
  paths, and callback/suspension exposure are C06. The checker tracks
  initialization and moves per path but derives no effect footprints.
- **C08 — parent projections.** Parents initialize first (the type row
  order) and copy prohibitions propagate from parents, but inherited-name
  resolution, qualified parent paths, and inheritance diagnostics are C08.
- **Borrow scoping.** Borrows exist only as direct call arguments (temporary,
  non-escaping). Let-bound borrows (`let r = &p;`), reborrow chains, nested
  borrows of borrowed places, and borrow lifetimes beyond one statement are
  outside this slice; NLL-style lifetime inference is T02 threads-plan work.
- **Sum types and composites of records.** Record values do not enter
  `Option`, `Result`, tuples, arrays, slices, or generic collections in this
  slice; such uses are rejected with diagnostics. Partial moves out of a
  record member are rejected as well; consume the whole record instead.
- **Match on records.** `match` keeps its existing fragment behavior for
  scalars, but a record-typed scrutinee is rejected; C04+ stages decide the
  record-aware form.
- **Field kinds outside the C-layout and lowering slices.** `F80` fields and
  the SIMD vector kinds are rejected in `c`-representation layout derivation
  and in the emitted struct definitions (the `Vector` runtime type is not
  included for structure editions). `F32`/`F64`/`F16`/FP8 fields lower and
  lay out, but no C fixture covers them yet.
- **Cross-package literal construction.** Record literals resolve against
  the declaring package's version catalog, so an external package cannot
  construct even an `open` structure by name; it references the revision by
  its exact hash and holds, moves, borrows, and (for open access) projects
  it. A cross-package construction form needs an authoring decision.
- **Observable stdout traces for cleanup.** The Linux x86-64 primitive
  registry (`primitive_contracts.json`) pins the 1.5.7 builtin hashes, so no
  1.5.8 package can yet admit a syscall boundary; the C03 runtime fixtures
  observe effects through exit codes and panic diagnostics (an index marker
  reached in the output proves the sequenced prefix ran). The stdout-traced
  cleanup fixture (init/destroy lines in order) lands with the toolchain
  registry release (C11), using the consuming-operation shape already
  present in `native_build_e2e.py`.
- **Loop-carried borrow analysis.** Loops join the entry and body-exit
  states conservatively; borrow lifetimes inside loops are not tracked
  across iterations.

## Known limitations within C01–C03

- **Authored catalog names resolve against the batch's selected version at
  creation time.** `bind_structure` is a selection operation and applies
  after creations, so a function that spells `trace.Pair` must be authored
  in a batch after the binding exists; exact `{"struct_impl_hash":…}`
  references work in every order. An unresolved dotted name is an error
  (fail-closed) rather than a silently opaque type.
- **Same-batch consume-then-assemble.** Consuming a component on one branch
  and moving it into a literal after the branches is rejected (the join
  treats the move as possible). Author the failure path with an early exit
  (a `return` or a `Never`-typed call) so the branch terminates; the
  checker drops terminated branches from the join.
- **Layout staging happens at build time.** Committed packages carry
  structure rows but not layout rows; the descriptors are staged into the
  build's transient package and reported in the build result. Import-time
  validation re-derives and compares any staged rows (fail-closed on
  disagreement), but an un-built package carries no layout evidence.
- **`structure_layouts` rows for other targets.** Import validation
  re-derives only the pinned `{"arch":"x86_64","os":"linux"}` rows; rows for
  other profiles are preserved and hashed but not re-derived here.
- **`scalar_source` bodies cannot mention records.** A scalar-signature
  function is verified and lowered by the scalar fragment, which rejects the
  record forms; every record function takes the native source path, whose
  behavioral obligations stay unproved (contract-free) until C05.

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
  solver or layout steps; both reproduce on the C02 base revision for the
  solver case.
