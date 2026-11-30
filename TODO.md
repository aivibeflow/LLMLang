# TODO — stage C01 (plan-classes.md) known limitations and deferred work

Stage C01 implements versioned structure records, canonical structure
references, and identities (plan-classes.md C01). Stages C02+ must address the
items below; none of them is silently missing from the implemented surface.

## Deferred to later stages (do not implement in C01)

- **C02 — MCP authoring operations.** `put_state_contract`, `put_structure`,
  `bind_structure`, and `unbind_structure` ChangeSet operations with local
  typed IDs and expected-binding checks. The library-level staging and
  validation APIs they need exist (`Package::stage_structure`,
  `Package::stage_structure_binding`, `Package::stage_structure_layout`,
  `StructureCatalog`); the server currently only delegates
  `binding_identity` to `Package::version_selection_digest`.
- **C02/C05 — state contract authoring.** C01 validates a structure contract
  attachment (kind, sole `self` role, named-field view matching the declared
  fields, compatibility mode) but does not author `CONTRACTS`/`CONTRACT_RULES`
  payloads, rule kinds (`invariant`, `transition`), or their predicates.
  Domain contracts are not validated in C01.
- **C03 — record construction, field access, ownership, and physical layout
  derivation.** The layout identity accepts a caller-supplied resolved
  descriptor; deriving offsets/size/alignment from a target ABI profile is
  C03 work with the C ABI plan fixtures. Package-restricted field access
  (`field_access: owner`) enforcement across packages is C03; C01 stores and
  validates the policy but does not police projections (none exist yet).
- **C03/C04 — body-source canonicalization.** Authored structure names in
  `canonical_body` source are canonicalized when the typed lowering lands;
  C01 canonicalizes declaration payloads and signature type descriptors.
- **C04 — method implementation pins.** Operation catalogs do not exist yet.
  A canonical declaration cannot express method pins by construction (the
  payload rejects unknown keys), and the declaration identity covers its
  pins, so hash-consistent pin cycles cannot be constructed; the defensive
  cycle scan in `validate_graph` also guards future descriptor forms.
- **C08 — inherited-name resolution and parent projections** on top of the
  C01 parent pins.

## Known limitations within C01

- **SIMD/float editions and structures are single-valued.** A package
  manifest names one edition; `1.5.8.0.0` carries the accumulated scalar,
  float, unsigned, and SIMD features, so structure fields can use them, but a
  package cannot combine an older edition with structure rows. A future
  combined-edition policy is a language-versioning decision, not a C01 gap.
- **Structure bindings select local declarations only.**
  `stage_structure_binding` requires the declaration to be staged in the same
  package; re-exporting an imported structure under a local name is not
  supported yet (candidate C02 concern).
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

- `tests::native_build_resolves_the_same_caller_for_each_platform` in the
  server crate requires the `z3-solver` Python package; it failed on the base
  revision too until `pip3 install --user --break-system-packages z3-solver`
  was run (installed z3-solver 5.4.1.0 for python3.12).
