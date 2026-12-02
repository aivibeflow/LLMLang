# TODO — plan-classes program complete (C01–C11)

The plan-classes program is complete through C11: C08 (ordered parent
subobjects), C09 (protocols), C10 (dynamic dispatch), and the C11 release
stage (production examples, ABI checks, CI, and release evidence). The
stage notes below are kept in full; every deferred item they list is
either addressed by C11 (see the next section) or carried as an explicit
limitation of the implemented surface.

## Stage C11 — production examples, ABI checks, CI, and release evidence

Delivered in this stage:

- **The ported [0010-balance-transfer]
  (draft/examples/0010-balance-transfer/README.md)**: the task reimplemented
  on the structure edition (`1.5.8.0.0`, SPG v11) with real
  `balance_transfer.Account` values under a verified state contract,
  explicit-receiver operations, and a verified publishing mutator. The
  user-visible behavior of the task (every scenario, byte-exact output, and
  exit status) is preserved and replayed by the process cases and the native
  gate. The package name must be an identifier for the
  associated-operation convention, so the directory
  (`0010-balance-transfer`) and the package name (`balance_transfer`)
  differ intentionally.
- **The structure-edition builtin subset
  ([builtin-classes](draft/packages/builtin-classes/README.md))**:
  `builtin` version `0.4.0` at edition `1.5.8.0.0` carrying the fourteen
  source primitive wrappers structure programs need; dependencies must
  share the consumer's edition, so structure executables pin this package
  while scalar executables keep `builtin` 0.3.0. The registry
  (`primitive_contracts.json`) carries the wrappers' entries under the
  edition-scoped identities with the same reviewable assumptions.
- **Release evidence** (`draft/docs/plan-classes-release-evidence.md` and
  the `check_release_evidence` block of the MCP gate): the full pipeline
  over a consolidated package (structures, explicit receivers, observed
  invariant boundaries, ordered parent subobjects, conforming dynamic
  calls), the three demonstrations (verified passing structure contract;
  rejected violation with resolved state evidence at the observation
  boundary; unsupported required proof blocking commit), fresh versus
  cached proof coverage across the scalar, state, and floating contours
  with per-provider dispatch evidence, forged-reference import rejections,
  package-contents-intact builds, and reachability that omits unreachable
  providers.
- **The structure ABI story** (`check_c_abi_client` in the native gate): a
  C-layout package built through the server and consumed by an
  independently compiled gcc client that re-derives the layout from its own
  struct definitions; byte-level interchange remains a documented gap (no
  raw-byte view of records on the structure edition).
- **CI** (`llmlang-structure-classes.yml`): all six gates (library and
  server test suites, server build, and the three end-to-end suites
  including the daemon) on the pinned configuration; the scalar workflow
  shares the verifier pins. The pins moved with this stage: Boogie 3.5.8
  (3.5.5 rejects the ported package's U64 input-domain probe) and the
  Z3 4.8.12 CLI from Ubuntu (`z3-solver` 5.4.1.0 for the floating prover);
  newer Z3 CLIs return spurious write-boundary transition models under
  Boogie 3.5.8.
- **Minimal toolchain fixes this stage required**:
  the state walker now maps the canonical lowercase Rust integer literal
  suffixes (`state_obligations.rs`; the canonical body spelling emits
  `u64`-suffixed literals the walker previously rejected), and the import
  recomputes protocol and protocol-implementation identities
  (`import_rejects_a_forged_protocol_identity`), closing the forged
  protocol reference path required by the acceptance cases.

### Known limitations carried out of the program

- **No optimized package builds.** `build_package` takes only a snapshot
  and a target; a debug/release knob is toolchain work outside the plan.
- **No byte-level C interchange.** The C client covers layout and values;
  memory interchange needs the ADR-054 opaque-handle adapter design.
- **The managed all-or-nothing variant of 0010** stays demonstrated by the
  C07 managed fixture: the task's full unsigned 64-bit range is beyond the
  managed slice's bounded verification arithmetic.
- **The proof cache is toolchain-bound.** A committed package's cached runs
  are eligible only under the digest of the importing toolchain (paths and
  versions), so cross-environment imports re-verify fresh; the data travels
  with the package either way.
- **Dispatch callers and providers never cache their state bodies** (C10
  note, still true): always due by design.


## Stage C08 — ordered parent subobjects (inheritance)

This stage implements the C08 slice of plan-classes.md on top of C01–C07:
inheritance composed from ordered parent subobjects with exact pins,
recursive member paths with unambiguous inherited-name resolution, parent
contracts preserved under their complete paths, declaration-ordered
parent initialization with reverse-order teardown, and the negative
surface (ambiguous names, implicit conversions, inherited method
selection, redefinitions, cycles, incompatible inherited rules, restricted
projections). C09+ must address the items below; none of them is silently
missing from the implemented surface.

### Delivered in this stage

- **Recursive member paths** (`records.rs`): every authored member path
  expands to its complete direct-member path before any check. Each step
  names a direct member of the current revision or a member of the parent
  tree; a unique match splices its complete path (parent aliases spelled
  throughout), several matches are the ambiguity diagnostic, and no match
  names the revision that lacks the member. The expansion is the single
  resolution point for the authoring checker (initialization, visibility,
  moves), the lowering (dot-call receivers and field paths are rewritten to
  the complete spelling, including temporary projections), and the state
  walker (place targets, update-protocol chains, borrow places).
- **The inherited surface** (`library/structure.rs`): the staging resolver
  composes each revision's recursive member surface from its direct member
  names and parent pins. Staging rejects an own field or parent alias that
  redefines any inherited member name, so the unqualified surface stays
  unambiguous by construction; the graph load validates the same rule for
  imported rows. Composition fields of a parent contribute their name but
  not their members — a nested value's fields stay behind their component
  path.
- **Parent subobjects and their contracts under complete paths**: a child's
  attached contract names every contracted subobject's leaves under the
  parent's complete path next to its own leaves; the shape cover matches
  the tracked surface exactly (own leaves plus contracted-subtree leaves,
  `contracted` keyed per declaration). A write to one inherited path
  charges the leaf owner's contract and every enclosing revision's
  contract, and an explicit parent borrow binds the enclosing contracts of
  the owner chain whose affected paths lie under the exposed subpath at
  the observation (state.py exposure asserts walk the owner chain).
- **Verifier composition fixes for chains of depth two and more**
  (`state.py`): `views_of` composes component entries with the slot's own
  path, `walk_place` matches one member per level against the current
  revision's own component entries, `construct_values` maps depth-one
  component entries only (deeper chains are reached through the embedded
  value's own surface), and the `scope_pairs` revision fallback binds only
  around a root view — a component view binds its own subtree's contracts,
  so enclosing obligations never assert over the result sink symbols. The
  verifier semantics tag advanced to `llmlang-state-verifier/v4`; every
  pre-C08 run is ineligible by construction (the run cache keys by the
  context hash, so no schema changed).
- **Initialization and teardown order**: record literals and deferred
  initialization initialize parents explicitly in declaration order, then
  own fields; the executable fixtures observe teardown in the reverse
  order (own fields first, then the parents, each subobject's parts
  recursively) and construction failing partway through the parent
  initializers.
- **No implicit mechanisms**: no implicit upcast (exact revision matching
  for values and borrows), no inherited method selection (a parent
  operation is called on a checked parent projection), no virtual base, no
  C++ class ABI. Staging still rejects by-value cycles, including parent
  edges, and the graph scan guards the same rule.
- Acceptance cases as tests: the two-parent diamond with duplicate names
  (`check_inheritance` in `mcp_e2e.py`) — qualified access to the distinct
  base slots, the unique inherited name unqualified, the ambiguous forms
  rejected, base-path mutation proving both the base and the child
  invariants with the obligation rows pairing writer and contracts, the
  incompatible inherited rule rejected with a confirmed counterexample and
  commit blocked, the restricted projection along an inherited path
  fail-closed, and the executable fixtures (`check_inherited_records` in
  `native_build_e2e.py`) — construction, teardown order, failure partway,
  and the diamond's C layout against an independently compiled fixture;
  Rust unit tests for the resolution surface, ambiguity, visibility along
  inherited paths, literal order, conversions and method selection,
  staging collisions, the diamond layout, the parent tracked surface, and
  the enclosing write pairs (`records.rs`, `state_obligations.rs`, and the
  new `draft/build/library/tests/inheritance.rs`).

### Deferred to later stages (do not implement in this stage)

- **Cross-package parent pins at staging.** A parent pin into another
  package's restricted revision is rejected at staging because the staged
  resolver only covers local rows plus staged dependencies of the same
  package; the fail-closed reject is the implemented slice. Importing a
  dump whose declarations pin parent revisions of dependency packages
  resolves through the graph, and a same-state two-package authoring flow
  with foreign parent pins needs the dependency-closure staging surface of
  a later stage.
- **Untracked inherited leaves in contracts.** A child contract's shape
  covers its own leaves and every contracted subobject's leaves; the plain
  fields of an uncontracted parent stay outside the tracked surface, so a
  rule over them cannot be modeled (the shape rejects the path at
  staging). Attaching contracts to every subobject a rule must read is the
  current discipline.
- **Local aliases for inherited fields** (RT-12 open question), custom
  teardown hooks per subobject, and C-layout guarantees beyond the pinned
  x86-64 profile remain the declared boundaries of ADR-054/RT-12.
- **Everything deferred by C01–C07** (unchanged): suspension exposure as a
  mechanism, the scoped mutex as a runtime, loops/matches/closures in
  state callables, and the other items listed in the earlier stage notes.

### Known limitations within this stage

- **One layout descriptor per type identity and target profile** (C01
  rule, now observable): two same-shape declarations under the `c`
  representation share their type identity, so their layout descriptors
  must agree — the executable fixtures give same-shape bases distinct
  shapes. Name-keyed layout separation would need a decision change in
  ADR-021/ADR-054 and is not made here.
- **Unqualified inherited names in `call(...)`-heavy fragments resolve at
  the same single point as every other path**; a name that resolves
  through the parent tree always spells parent aliases in the emitted
  Rust, the state IR, and the verification paths, so no surface carries a
  shorthand.
- **The compatibility probe is per contract** (C05, unchanged): a
  contradiction between a child rule and a parent rule over one inherited
  slot is caught when proving a writer or factory over the instance, not
  by a cross-contract static probe at authoring time.

### Known limitations carried from C01–C07

Unchanged: overflow is a proof failure matching the runtime; scalar and
floating cache granularity is contour-level; assumption-based proofs are
not cached; tool versions live in the run's `toolchain_digest`; unknown
and timed-out outcomes are never cached; state-scope callers'
call-compatibility rows stay due; authored catalog names resolve against
the batch's selected version at creation time; `self` receivers rename in
the emitted translation unit; borrows remain direct call arguments;
refinement for re-bound providers stays unsupported. See the C07 stage
notes for the full list.


## Stage C09 — protocols and exact implementations

This stage implements the C09 slice of plan-classes.md on top of C01–C07:
versioned protocol records, exact explicitly selected protocol
implementations, the restricted `Self` receiver placeholder, callable
compatibility, and the conformance checks that gate publication. C08
(inheritance) lands in the same combined stage; C10 (dynamic handles and
dispatch) must address the items below — none of them is silently missing
from the implemented surface.

### Delivered in this stage

- **The protocol tables** (ADR-054 *SPG and authoring*): `protocols` (PK
  `protocol_hash`; `name`, ordered `slots` of
  `{name, function_signature_hash, public_contract_hash}`) and
  `protocol_implementations` (PK `protocol_impl_hash`; `protocol_hash`,
  `struct_impl_hash`, `providers` of `{slot, impl_hash}` stored in protocol
  slot order). Wire records in `spg.proto`, record and graph mappings,
  typed primary keys, save/load index and dump validation, and ProtoJSON
  dumps all follow the structures pattern of C01.
- **Repository profile v11** (`llmlang.spg.tables.v11`): the current table
  set adds the two protocol tables. The supported reader still loads
  `llmlang.spg.tables.v10`, whose packages keep their exact identities and
  deterministic dumps; a reader that only knows the earlier profile reports
  its format boundary (`unsupported repository profile`) for the current
  manifest instead of silently ignoring the protocol tables. Server state
  layout checks accept both sets, and a package committed without protocol
  content keeps the earlier profile on disk (unaffected earlier package
  editions stay byte-identical).
- **Protocol authoring** (`put_protocol`): the server decodes each slot's
  canonical signature text against the restricted `Self` rules, stages it
  in `function_signatures`, requires locally staged function-kind slot
  contracts, and computes the protocol identity over the canonical name,
  the ordered slot pins, and the language definition under
  `llmlang-spg-protocol/v1`. Slot names are unique; the slots list is
  never empty.
- **The restricted `Self` receiver placeholder** (`decode_slot_signature`):
  `Self` may appear only as the first parameter, and that parameter must be
  named `self`, with mode `shared`, `exclusive`, or `owning` spelled
  canonically as `{"self": mode}`. Every other position uses concrete
  types (registered scalar kinds, exact structure references, shared or
  exclusive borrow descriptors of exact references, or arrays of those).
  Generic slot signatures and any other `Self` placement are authoring
  errors (`unsupported-self-placement` reject).
- **Implementation authoring** (`put_protocol_implementation`): the server
  orders the provider map by the protocol's slot order, rejects incomplete
  or unknown provider maps (`missing-slot`, `out-of-order`), requires the
  protocol, the receiver revision, and every provider to be staged locally,
  and computes the implementation identity over protocol, receiver
  revision, and provider list under
  `llmlang-spg-protocol-implementation/v1`. Restaging identical content is
  idempotent; protocol revisions are immutable (removal is rejected like
  structure removal).
- **Callable compatibility and platform independence**: the provider
  signature must equal the slot signature with the implementation's
  receiver revision substituted for `Self` (`substitute_self`), so a wrong
  receiver — another revision or another receiver mode — never conforms
  (`wrong-receiver` reject), and a platform-scoped function cannot provide
  a slot directly (`platform-scoped-provider` reject; a portable provider
  calls platform code through the ordinary target-selected bindings).
  Both checks run at authoring and again at graph load, so imported dumps
  reject nonconforming or forged protocol references (identity
  recomputation covers both rows).
- **Exact explicitly selected conformance**: the
  `protocol_implementations` row is the only conformance evidence. Nothing
  resolves an implementation by method shape, name, or link order; the
  graph carries no implicit type-to-protocol edge.
- **Conformance verification** (`draft/src/server/protocols.rs`): each
  slot provider owes one `public_refinement` obligation per (provider,
  slot public contract), derived with the bindings loop of
  `obligations::evidence_rows` and checked by
  `verification_report::behavioral_checks`. The proof runs through the
  floating route over the scalar projection of the provider signature: a
  stronger public precondition (`provider-precondition`) or weaker public
  guarantee (`provider-guarantee`) is rejected and blocks publication. The
  receiver and record arguments drop out of the job signature, and a rule
  naming them reports unsupported — fail-closed, matching the ADR rule
  that a public slot contract cannot name implementation-specific fields.
  A provider whose provided contract equals the slot contract is
  discharged by its own body conformance.
- **Known receiver revision for verification**: the provider verifies with
  the concrete receiver revision (its signature names it after the
  substitution check), so applicable receiver state obligations derive and
  discharge through the C05/C06 machinery unchanged; the state verifier
  semantics tag stays `llmlang-state-verifier/v4` and the scalar run cache
  keeps its published context shapes, so no cached evidence is invalidated
  by this stage. The refinement obligation set is keyed by the provider
  identity: a new provider changes the implementation hash and the
  matching evidence (`new-provider` acceptance).
- Acceptance cases as tests: library (`draft/build/library/tests/protocols.rs`)
  — deterministic round-trip with full typed dependency edges and fresh
  graph import, independent rejects (duplicate/missing slots, unresolved
  provider, wrong receiver, platform-scoped provider, unsupported `Self`
  placement), new-provider identity change, forged and tampered protocol
  references, the profile boundary discipline, and the canonical `Self`
  spelling; server (`changes.rs` unit tests) — authoring identities,
  idempotence, negative batches leaving the revision intact, and the
  immutability guard; end to end (`check_protocol_conformance` in
  `mcp_e2e.py`) — author, verify (refinement plus receiver state
  obligations), commit, fresh import with byte-identical rows, the six
  authoring rejects on the imported snapshot, the new-provider evidence
  change, the stronger-precondition and weaker-guarantee verification
  rejections, and a provider that breaks the receiver invariant rejected
  with a confirmed `state-invariant` witness.

### Deferred to later stages (do not implement in this stage)

- **Dynamic handles, dispatch, and reachability (C10).** Delivered by the
  C10 stage below: handle construction from an exact admitted
  implementation, slot lowering to exact code and instance, per-value
  provider selection, candidate call obligations per reachable exact
  provider, and reachable metadata retention in artifacts. The remaining
  sub-item below stays deferred.
- **Refinement obligations scoped to the protocol implementation
  identity.** Addressed for dispatch in C10: each candidate call
  obligation is scoped by its own protocol implementation identity, so a
  rebind invalidates exactly that provider's evidence; the refinement duty
  itself stays keyed (provider, slot public contract), which the C10 cache
  route serves per provider. Further scoping of the refinement duty per
  dispatch context has no observable effect while the duty is functional
  (the proof does not depend on the caller), so no additional scoping was
  added.
- **Joint multi-operation protocol state promises.** A protocol that needs
  a joint state promise over several slots requires an explicit admitted
  state contract in a separate design (ADR-054); this slice covers
  separately specified slots only.
- **Refinement rules over record arguments.** The refinement profile
  proves scalar projections; slot contracts with rules naming record
  arguments or the receiver report unsupported. Generalizing the
  refinement proof over structured state rides on the state verifier's
  contract handling (C10+).
- **Protocol slot contracts with receiver effects.** The ADR allows a
  public slot contract to name allowed receiver effects; spelling effect
  clauses in slot contracts needs the callable-effect surface of
  plan-threads T07.

### Known limitations within this stage

- **Refinement rules stay single-predicate.** The floating contour's
  predicate grammar has no conjunction operator, so the fixtures spell
  conjunctions as separate rules. Contracts shared between the scalar/state
  routes and the refinement route must observe both grammars.
- **Slot results must be scalar for refinement.** A provider whose result
  is a record has no supported refinement profile; the duty is reported
  unsupported and blocks publication (fail-closed) until the structured
  refinement design lands.
- **The version switch must precede the writers that use authored names.**
  Authoring catalog names resolve against the batch's selected version at
  creation time (C03 limitation, unchanged); the e2e replacement publishes
  under a new version in its own batch.
- **Old-reader emulation is constant-level.** The boundary test asserts the
  profile discipline (`profile_tables` and the manifest's profile string);
  actually running an older reader binary is a release-evidence task
  (C11), like the other cross-version checks.

### Known limitations carried from C01–C07

- **Overflow is a proof failure, matching the runtime.** The record
  fragment compiles with `-C overflow-checks=yes`, so protocol providers
  guard their writes exactly like the earlier fixtures (bounded invariants
  and bounded amount rules).
- **Scalar and floating granularity is contour-level** (unchanged): any
  due scalar obligation re-runs the whole scalar batch; the cache skips
  the contour when every scalar obligation is cached.
- **Assumption-based proofs are not cached** (unchanged): implementations
  whose checks resolve through primitive boundary models never receive run
  rows.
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
  (the state verifier proves conformance, not refinement). C09 adds the
  scalar-projection refinement route for protocol providers only; the
  interface-binding path keeps its behavior.

## Stage C10 — dynamic handles and dispatch

This stage implements the C10 slice of plan-classes.md on top of C01–C09:
dynamic handles built from exact admitted implementations and matching
receivers, slot lowering to exact code and instance through the target's
native representation, consuming slots, candidate call obligations per
reachable exact provider, reachable metadata retention in artifacts, and
the fail-closed C-boundary stance. C11 must address the items below; none
of them is silently missing from the implemented surface.

### Delivered in this stage

- **Handle construction** (`draft/src/server/dispatch.rs`, `records.rs`):
  the reserved form `protocol_handle("sha256:<protocol_impl_hash>",
  receiver)` resolves the exact admitted implementation from the staged
  rows and rejects a receiver whose revision differs from the
  implementation's declaration. The view follows the receiver spelling —
  owning (plain over an owned place), shared (`&`), exclusive (`&mut`; a
  plain spelling over an exclusive-borrow receiver passes the exclusivity
  through, the C04 convention) — and the receiver freezes for the handle's
  scope under the ordinary ownership rules: no move or mutation behind a
  shared handle, no use behind an exclusive or owning handle. Handles are
  body-local tracked bindings: no handle-typed signature slot exists in
  the grammar, `boundary_rejects` keeps the invariant explicit on every
  authored signature slot, and the separately checked opaque ABI adapter
  remains a later-slice surface (fail-closed by construction).
- **Slot lowering** (`operations.rs`, `native.rs`): `h.slot(args…)` lowers
  to a reserved `dispatch(provider, contract, receiver, args…)` pin that
  resolves to the exact slot provider; the emitter emits a direct call to
  the provider with the receiver spelled per the slot mode (shared
  borrows, exclusive reborrows, consuming moves). Selection is per handle;
  no slot table, function pointer, or vtable exists in source or in the
  emitted form. An owning slot consumes the owning handle: later uses are
  use-after-move rejects. Emitted owned record parameters bind as mutable
  locals so an owning handle's exclusive-slot reborrow compiles while
  source-level writes stay checker-gated.
- **Candidate call obligations** (`obligations.rs`, `lib.rs`,
  `dispatch.rs`): every dynamic call site derives one existing
  call-compatibility obligation per reachable exact provider — every
  implementation staged in the closure over the same protocol and receiver
  revision — with the protocol, slot, implementation identity, and
  required contract in the verification context. The scoping identity is
  the candidate's own, so a rebind invalidates exactly the new provider's
  keys; untouched providers keep their cached refinement runs (the verify
  branch serves cached provider refinements without a solver round trip).
  The dispatch columns ride `verification_obligations` as optional
  profile-stable columns (proto fields 10–12), so dispatch-free rows keep
  their published shape byte-for-byte and old dumps stay readable.
- **Dispatch proof in the state contour** (`state_obligations.rs`,
  `state.py`): the dispatch lowers to the selected provider's modular call
  with the slot public contract's requires clause attached; the verifier
  asserts it at the dispatch site with the actual argument values, and the
  provider's provided precondition follows by the C09 refinement. Dispatch
  callers and slot providers join the proof scope and are always due:
  cached runs never stand in for a dispatch-site or provider-body proof.
  Owned record parameters carry writable out symbols (a C10 owning handle
  mutates the receiver the caller owned), and a call in return position
  passes the whole call expression to the emitter (a pre-existing
  `state.py` defect the fixtures exposed). The verifier semantics tag
  advanced to `llmlang-state-verifier/v5`; every pre-C10 run is
  ineligible by construction.
- **Reachability and artifact retention** (`native.rs`, `lib.rs`): the
  build carries the dispatch calls of the emitted bodies and the reachable
  protocol implementations; an implementation no handle selects is absent
  from the metadata and from the artifact binary (checked by the e2e via
  the build result and the executable's symbol table). No native address
  or offset enters any identity, obligation, or evidence material.
- Acceptance cases as tests: library (`draft/build/library/tests/dispatch_row.rs`)
  — the dispatch-scoped obligation row decodes and keeps the published
  shape; server unit tests (`dispatch.rs`, `records.rs`, `obligations.rs`)
  — the resolution surface, the view gate matrix, receiver-revision
  mismatch, per-impl candidate scoping, the context separation of
  candidate obligations, and the unchanged plain-edge row shape; end to
  end (`check_dynamic_dispatch` in `mcp_e2e.py`) — two providers through
  one call-site shape with per-instance state and alternate selection, the
  six authoring rejects (exclusive through shared, consuming through
  shared/exclusive, reuse after consumption, receiver mismatch, unknown
  slot, second exclusive handle while one is live), independent receivers
  and explicitly shared referenced state, candidate obligations scoped per
  provider, fresh evidence on rebind with untouched providers cached, the
  import round-trip of the rebound implementation, the artifact retaining
  the handled implementations and omitting the unhandled and rebound-away
  ones, and the executable observing the distinct provider behaviors;
  executable fixtures (`check_dynamic_handles` in `native_build_e2e.py`) —
  the same runtime matrix through the built artifact with marker-guarded
  observations.

### Deferred to later stages (do not implement in this stage)

- **Opaque ABI adapter.** The exported C ABI view of a dynamic receiver
  (ADR-054: "a separately checked adapter and opaque handle") is a C11
  surface; this slice closes the boundary fail-closed (no handle form in a
  signature slot, and `boundary_rejects` on every authored signature).
- **Handles as values.** A handle cannot cross a binding or a callable
  boundary; persistent handles, handle-valued storage, and handle
  parameters need the runtime snapshot and ABI designs ADR-054 defers.
- **Conservative value-flow reachability.** The candidate set is every
  implementation over the same protocol and receiver revision staged in
  the closure, which is conservative over "which implementation backs a
  handle" but does not track value flow through calls; a per-call-site
  flow analysis would narrow the obligation set at the cost of
  invalidation coupling.
- **Everything deferred by C01–C09** (unchanged): the opaque ABI adapter,
  joint multi-operation protocol state promises, refinement rules over
  record arguments, slot contracts with receiver effects, and the earlier
  stage notes' lists.

### Known limitations within this stage

- **Dispatch callers and providers never cache their state bodies.** The
  dispatch-site precondition asserts and provider bodies are proved on
  every verify (always due), matching the fail-closed rule that cached
  runs never stand in for these proofs; a package with many providers
  re-runs their state procedures each verify.
- **One dispatch obligation per caller edge, not per call site.** Two
  dispatch sites in one body with the same (caller, slot, candidate) edges
  share one obligation set; the proof is per edge, which the modular call
  model already covers.
- **The consumer profile of `state.py` blocks in return position were
  pre-existing.** A tail `return f(x)` in a state-scope body never
  verified before this stage (the emitter received the callee hash instead
  of the call expression); the fix rides the v5 semantics bump.
- **No within-handle state copying for copyable receivers.** An owning
  handle over a copyable receiver owns its copy; the state model mutates
  the caller's symbols, which is observable only through the handle itself
  (the receiver is exclusively frozen while the handle is live), so the
  model and the runtime agree for every expressible program.

## Server daemon mode

Unchanged from C07: the supervisor manages stdio children only; socket
daemons are manual stop-and-restart; one thread per connection behind a
single global mutex; diagnostics append without rotation; `--daemon`
re-executes and probes for socket readiness; unix socket paths are bounded
by `sun_path`; access control is file permissions only.

## Environment notes

Unchanged from C07: the server verifier needs `z3-solver`, Boogie 3.5.8
(`DOTNET_ROOT` plus `~/.dotnet/tools` on `PATH`), and `~/.cargo/bin` on
`PATH` for the native build (rustc 1.95; the system rustc 1.75 rejects
`core::mem::offset_of!`). The state verifier shares the scalar route's
30-second Boogie deadline.

One frozen end-to-end block depends on a solver verdict, not only on the
toolchain being present: the `check_unknown_compatibility` block in
`mcp_e2e.py` builds its probe over the Fermat n=3 conjunction
(`a*a*a + b*b*b == c*c*c` with `a`, `b`, `c` positive) and asserts
`probe["status"] == "unknown"` in the static mode plus a green commit in
the runtime mode. Z3 4.8.12 cannot decide that conjunction, so the probe
answers unknown; a future Z3 that proves the conjunction unsatisfiable
would flip the probe to `contradiction` and fail both assertions. The
block is frozen, so this is recorded as a known mine: revisit it when the
CI pins a new Z3 (the acceptance intent — an unknown static probe is
never a silent success and is tolerated only under the explicit runtime
alternative — could then be carried by a conjunction the new solver still
cannot decide).
