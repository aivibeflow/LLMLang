# Sixth-stage runtime checks

These checks exercise commit `27a672fcd3f83af0c16b3f3341b1b8f026c7308b` on Linux x86-64. The [run ledger](sixth-stage-runtime.json) identifies the binary, input scripts and local results. Local JSON digests identify individual runs with temporary paths and timing data. They are not portable expected values. The scripts contain the assertions for reproduction.

## Scope and reproduction

Use Rust 1.85.1, Python 3.12.14, Z3 4.13.3, Boogie and a C compiler. Set BOOGIE and Z3 to their executable paths. From the repository root build the conformance server with the locked dependencies.

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo build --offline --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
```

Run each listed driver from `draft/build/server/tests` with Python `-B` and the absolute binary path as the first argument. For drivers marked limited to O0, copy the file to a temporary directory, replace each `for level in [0, 3]:` with `for level in [0]:` and put the original tests directory on PYTHONPATH. Keep all assertions. Where a receipt digest appears, supply `--evidence` with a fresh JSON path. Two independent drivers ran at a time with a 150 second limit per driver.

## Observations

Nine drivers passed on the original stage. The size roster driver failed at the ABI source digest assertion before any migration. The native callback merge extended parsing of CFunction record operands. None of the 34 JSON files in the pinned Darwin package used that spelling. The C target mapping and System import decision were unchanged. Following the existing migration test's source witness, `ad08c0641cc609bea6989b9ab34e192bb62c5e47` refreshed the classifier digest and enclosing fixture digest. The same binary and unchanged size driver then matched ten declarations on File and SQLite, including stale evidence refusals. This exercised migration only. No Darwin binary ran.

- Native candidate checks passed across File and SQLite restarts. A changed launcher blocked commit. Restoring it permitted commit and the exact cold build. A changed compiler version blocked later replay without replacing the artifact. Candidate inputs were checked, foreign assumptions remained assumed and native builds remained unchecked.
- O0 record checks covered changed provider behavior under a stable caller, generic moves and nested partial failure. The nested driver checked both ordinary results and instrumented cleanup order.
- Lifecycle checks covered transitive repinning, stale and missing inputs, selected static initialization, cleanup selection and cold proof context reconstruction. The ledger records selected context digests from the receipts. These observations grant no approval for a static declaration formula or syscall assumptions.
- The computation drivers checked conditional joins, moved handles, cold recovery and signature refusals. They establish no general future or template support.
- The framing driver checked the original authoring refusals and executed cold O0 transform and builder witnesses. The active builder uses a different digest implementation and BodyHash. Five historical gaps remain open.

The full acceptance matrix, whole-package roster, general optimization comparison and hosted checks were outside this block. No readiness verdict or backend correspondence follows.

## Imported aggregate regression

The default library test binary passed `mixed_native_receipts`, `native_candidate_filters_unreachable_policy`, `typed_foreign_tail_nested_aggregate_callback` and `typed_foreign_tail_imported_record_refusals`. On the original stage both `typed_foreign_tail_imported_record_callback` and `typed_foreign_tail_imported_nested_callback` failed at the cold build in `foreign_tail_tests.rs:685`. The server returned `ValidationFailed` with “explicit callable safety is outside the scalar fragment”. Reproduce with the following focused filters.

```sh
CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline --locked --manifest-path draft/build/server/Cargo.toml --lib -- \
  mixed_native_receipts native_candidate_filters_unreachable_policy typed_foreign_tail_nested_aggregate_callback \
  typed_foreign_tail_imported_record_callback typed_foreign_tail_imported_nested_callback typed_foreign_tail_imported_record_refusals
```

Publication already uses the field model for checked imported record transformations. The build replay attempted scalar refinement when the provider offered a changed public contract. The correction requires the precise package call in the checked application and the record operand. It revalidates the layout closure, contract implication and implementation, then binds both proof receipts and the selected pin to the target and capability graph. Other requirements retain the scalar path.

**Focused repair result.** With the selected callback correction, the two failing tests and the imported record refusal test all passed (3 passed, 756 filtered out, 161.79 seconds). The positive tests exercise their own static-first and shared-first policies and O0/O3 witnesses with stale resolution controls. Only those three library tests ran again after the Rust edit. The MCP ledger describes the original stage and the separate U149 recheck. A conformance build and integration checks on the final source remain for the shared writer.
