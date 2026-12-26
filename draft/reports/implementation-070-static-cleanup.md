# ADR-070 static record cleanup

The [stackful tail checkpoint](implementation-070-stackful-tail.md) found
a hard-coded empty function contract in the record plan. ADR-063 already
selects the declaring package's associated operation through the ordinary
version and target binding. That selected interface supplies the implicit
requirement. No new annotation or destructor selector is necessary.

## Verification boundary

* For a static non-resource owner on Linux x86-64, resolve the exact
  associated interface, synchronous exclusive receiver, implementation
  and required and provided function contracts. The bounded route admits
  only a single scheduling rule on each contract. An ordinary or safety
  precondition is inadmissible. Existing empty-contract plans retain their
  old representation and cannot supply a scheduling exclusion.
* Check the selected typed body and its state invariants independently.
  The effect check accepts closed snapshots, writes, moves, scalar exits
  and checked concrete initialization. An unrecognized helper fails even
  on an otherwise pure path. The implementation's mask must fit its
  public mask. Each actual drop consumes the public mask.
* Preserve the selected plan through a borrow and a successful transfer.
  A failing owner return destroys the owner. A partial constructor
  destroys only completed subobjects in reverse initialization order,
  preserving normal destruction within each. The native audit checks
  initializer calls, selected record drops, target layouts and the closed
  runtime on both the isolated subject and final compilation unit.
* The existing feature receipt uses checker label
  `adr-070/static-record-cleanup/v1` and binds the publication, exact
  contracts, selected implementations, ordered plans, emitted calls,
  compiler, target profile and source digest. Bounded state contexts
  retain the selected releases and exit even on paths without a drop.
  Neither receipt replaces state proofs.

## Focused replay

Run from `draft/build/server` on Linux x86-64.

```sh
cargo build --offline --locked --features unified-conformance --bin llmlang-server
cargo test --offline --locked --features unified-conformance --lib -- record_mutation::evidence:: verification_runs::tests:: native::scheduling:: native::exact_layout_tests::cleanup_exit:: --include-ignored
for suite in unified_cleanup_effects_e2e unified_invocation_effects_e2e unified_affine_paths unified_parent_cleanup
do
    python3 -B "tests/$suite.py" target/debug/llmlang-server || exit 1
done
```

The bounded fixture uses four release implementations with zero private
masks and public permission for kernel entry. The observer and direct
transfer have zero masks. File and SQLite author through MCP, verify,
commit, import a clean Git checkout, restart and build at O0 and O3.
The fixture checks 37 mutation results and four state checks on the
fallible constructor. A separate instrumented replay of the generated
Rust records the actual release order and old and new field values.

| Exit | Observed release order |
| --- | --- |
| Fully constructed owner, including early return and owner error | Whole, Branch, Part, Last |
| Error after initializing both components | Last, Branch, Part |
| Borrow or transfer before the destination drops | None |

Controls cover an empty release premise, a blocking public permission
despite a pure body, an implementation wider than the public mask, a
too-strict error exit, wrong receiver, invalid invariant, stale binding
and context, unclassified arithmetic, explicit drop, cancellation helper
and unknown operation. Native observations are **UNCHECKED**.

T07b remains partial. This projection is synchronous. There is no admitted
record capture across a suspension point, so it cannot establish
cancellation cleanup for a coroutine. External resource providers, opaque
or foreign cleanup, mixed unclassified artifacts, generic initializers
and dynamic callbacks remain gated. Hosted assumptions remain **ASSUMED**.

Both stores returned 16 identical feature contexts for the bounded package
at VersionHash `994e02868f2a842992f6d226fabd3082b13777609a6290c0b2dfb5fa9e3e6bda`.
The existing unbounded affine fixture replayed at
`4d1f7c372d36b7cf74573dd1e9081395d4f16da81ddca30f89f385a30c3f08e6`.
The arithmetic helper refusal was also run independently through both
stores and is included in the bounded suite.
