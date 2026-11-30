# TODO — stage C02 (plan-classes.md) known limitations and deferred work

Stage C02 implements MCP structure and state-contract authoring
(plan-classes.md C02) on top of the C01 library staging (versioned structure
records, canonical structure references, and identities). Stages C03+ must
address the items below; none of them is silently missing from the implemented
surface.

## Delivered in C02

- `put_state_contract`, `put_structure`, `bind_structure`, and
  `unbind_structure` ChangeSet operations with typed local IDs, exact
  reference validation, server-computed identities, and the required nullable
  expected binding (`draft/src/server/changes.rs`).
- State-contract authoring validation (kinds, roles, shapes, compatibility
  modes, `invariant`/`transition` rules, declared boundaries, predicate
  role/field membership) in `draft/src/server/state_contracts.rs`.
- Revision-scoped structure selections in `Selection`, rebuilt
  `structure_bindings` rows, and the v4 selection digest in
  `write_selection`; `check_identities` covers the state-contract/rule hash
  domains and the structure selection.
- Binding-name agreement for structure selections at graph load
  (`validate_graph` in `draft/src/library/structure.rs`).
- Positive, negative, and unbind acceptance cases as Rust unit tests and as
  the `check_structure_authoring` MCP e2e block, including commit, fresh
  import, and exact selection/identity comparison.

## Deferred to later stages (do not implement in C02)

- **C05 — state obligations and their discharge.** C02 authors state
  contracts and validates their payloads structurally; it derives no
  obligations and proves no predicates. Consequently the earlier blanket
  "state contract verification is unavailable" gate in the server verify path
  was removed: with no runtime instances and no callable that can access
  structure state, no required state proof can be due in this slice, and the
  acceptance case requires commit and fresh import to succeed. C05 must
  derive state obligations at the ADR boundaries and block publication when a
  required proof is missing, fails, or is unsupported.
- **C05 — full predicate checking.** C02 validates role-qualified accesses
  (invariants read one state, transitions read `before`/`after`, roles and
  fields must exist in the declared shapes). Unqualified identifiers inside
  predicates, purity, and contradictions are C05 verifier work.
- **C05 — role shapes referencing exact structure revisions.** Their
  reference spelling is validated at authoring; the referenced revision's
  fields are resolved only at attachment (structure contracts, C01 rules) and
  at obligation derivation (domain roles).
- **C03 — record construction, field access, ownership, and physical layout
  derivation.** Runtime instances do not exist in C02; the acceptance fixture
  intentionally creates none (no factory/reader yet). The layout identity
  accepts a caller-supplied resolved descriptor; deriving offsets, size, and
  alignment from a target ABI profile is C03 work with the C ABI plan
  fixtures. Package-restricted field access (`field_access: owner`)
  enforcement across packages is C03; C01 stores and validates the policy but
  does not police projections (none exist yet).
- **C03/C04 — body-source canonicalization.** Authored structure names in
  `canonical_body` source are canonicalized when the typed lowering lands;
  C01+C02 canonicalize declaration payloads, state signatures, and signature
  type descriptors.
- **C04 — method implementation pins and operation catalogs.** Operation
  catalogs do not exist yet. A canonical declaration cannot express method
  pins by construction (the payload rejects unknown keys), and the declaration
  identity covers its pins, so hash-consistent pin cycles cannot be
  constructed; the defensive cycle scan in `validate_graph` also guards
  future descriptor forms.
- **C08 — inherited-name resolution and parent projections** on top of the
  C01 parent pins.
- **Cross-package structure references.** `put_structure` resolves parent
  pins and nested field references against structures staged in the local
  package (plus the batch). Referencing a dependency-declared revision fails
  closed at staging ("does not resolve in the authoring closure") because the
  ChangeSet apply path does not build a resolver over dependency packages
  yet; the import/validation path does (the combined graph). Re-exporting an
  imported declaration under a local name is likewise unsupported (structure
  bindings still select local declarations only).
- **Structure removal.** `remove_object` rejects `structures` loudly;
  revision removal with retained-reference reporting is not specified for
  this slice (declarations stay addressable by exact identity).

## Known limitations within C01+C02

- **SIMD/float editions and structures are single-valued.** A package
  manifest names one edition; `1.5.8.0.0` carries the accumulated scalar,
  float, unsigned, and SIMD features, so structure fields can use them, but a
  package cannot combine an older edition with structure rows. A future
  combined-edition policy is a language-versioning decision, not a stage gap.
- **State contract identities use the golden `sha256:` spelling.** They are
  referenced by canonical structure payloads, so they carry the structure
  hash-reference spelling; function contract identities keep their published
  bare-hex convention. The two identity domains are separate
  (`llmlang-server-state-contract-v1`, `llmlang-server-state-rule-v1`).
- **Authored structure names resolve against the batch's selected version.**
  `set_version` operations are applied before creations, so a batch that
  changes the version and authors declarations in the same batch resolves
  catalog names against the new selection. Catalog names cannot be used
  before a version is selected; exact references and local IDs work in every
  order.
- **A structure contract with an empty rule set is accepted.** Rules are
  optional at authoring; C05 derives obligations from rules and structure
  usage.
- **Composite field descriptors (arrays, options) are rejected loudly.** Only
  registered scalar kinds and exact structure references are accepted; the
  descriptor grammar grows with the type-system stages.
- **`structure_reference_hash` accepts only the golden spelling.** Bare 64-hex
  strings without the `sha256:` prefix are rejected in structure payloads and
  references (existing scalar identities elsewhere keep their conventions).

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
  Python e2e suites. Without them the floating-point verification checks
  report solver `ERROR` statuses and `mcp_e2e.py` fails at
  `check_primitive_boundaries`; this reproduces on the C01 base revision too.
- `tests::native_build_resolves_the_same_caller_for_each_platform` in the
  server crate requires the `z3-solver` Python package; it failed on the base
  revision too until `pip3 install --user --break-system-packages z3-solver`
  was run (installed z3-solver 5.4.1.0 for python3.12).
