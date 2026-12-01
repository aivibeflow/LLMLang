# TODO — plan-classes stage: ordered parent subobjects (C08)

This stage implements the C08 slice of plan-classes.md on top of C01–C07:
inheritance composed from ordered parent subobjects with exact pins,
recursive member paths with unambiguous inherited-name resolution, parent
contracts preserved under their complete paths, declaration-ordered
parent initialization with reverse-order teardown, and the negative
surface (ambiguous names, implicit conversions, inherited method
selection, redefinitions, cycles, incompatible inherited rules, restricted
projections). C09+ must address the items below; none of them is silently
missing from the implemented surface.

## Delivered in this stage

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

## Deferred to later stages (do not implement in this stage)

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

## Known limitations within this stage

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

## Known limitations carried from C01–C07

Unchanged: overflow is a proof failure matching the runtime; scalar and
floating cache granularity is contour-level; assumption-based proofs are
not cached; tool versions live in the run's `toolchain_digest`; unknown
and timed-out outcomes are never cached; state-scope callers'
call-compatibility rows stay due; authored catalog names resolve against
the batch's selected version at creation time; `self` receivers rename in
the emitted translation unit; borrows remain direct call arguments;
refinement for re-bound providers stays unsupported. See the C07 stage
notes for the full list.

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
