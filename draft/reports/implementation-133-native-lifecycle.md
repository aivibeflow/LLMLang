# Replaying native dependency proofs

U133 remains partial. This extends the [native candidate checks](implementation-073-075-native-dependency-receipts.md)
and [callback replacement checks](implementation-080-callback-replacement.md)
from `0215054e4afb6daa6bf31a5cb460f9cf46647409`.

## Selection and proof boundaries

A typed package call to a foreign declaration can have identical empty
contracts on both sides. The [selected build](../src/server/dependency_upgrade/selected.rs)
now replays the [foreign proof](../src/server/foreign_tail.rs) in the
original owner tables before combining packages. It follows by-value relays,
checks each obligation and binding, and resolves the leaf's own library slot,
target ABI, layouts, symbol, callback application and record copies.
Each selected call contributes a digest to `refinement_contexts` binding
the target, graph, importing package and version, caller body, reference,
implementation and proof. This covers candidate checks and ordinary builds.
Full receipts for these calls from before this change require regeneration.
There is no change to the stored package identity or contract-only query.

Lowering can combine several owners and callers of one declaration. Each
proof must match its owner and caller projection of the lowered receipt.
The candidate or compiler then stages those bytes and checks the machine
and symbol. A failed verification retry after a successful native dependency
check returns `VerificationFailed` with the failed verification attached.
The last successful selection survives even without an explicit candidate.
A changed selection requires successful re-verification before commit.

Use `native_candidate` to check a specific C build before publication.
After reopening, supply its complete `build_inputs` as `expected_build_inputs`.
A fresh build without expected inputs may resolve newly installed providers.
The narrower `expected_native_resolutions` checks only the native selections.
The C implementation remains an assumption. The server does not infer
effects, pointer validity, ownership, lifetime or safety from the witnesses.

## Focused Linux reproduction

Run from `draft/build/server` with the conformance tools and Linux C toolchain.

```sh
cargo build --locked --features unified-conformance --bin llmlang-server
python3 -B tests/unified_native_lifecycle_e2e.py target/debug/llmlang-server
python3 -B tests/unified_callback_repin_e2e.py target/debug/llmlang-server
cargo test --locked --features unified-conformance --lib -- \
  native_dependency:: unified_native::tests:: typed_foreign_tail_closed_ \
  typed_foreign_tail_aggregates typed_foreign_tail_borrowed_ \
  typed_foreign_tail_imported_nested_callback unified_build_receipt_records_the_resolved_native_artifact_reproducibly \
  unified_archive_changes_after_resolution_are_terminal unified_callback_export
cargo test --locked --manifest-path ../library/Cargo.toml --lib -- native_candidates:: abi_contract::
```

The [HTTP fixture](../build/server/tests/unified_native_lifecycle_e2e.py)
uses separate File and SQLite stores for each of `static_library_only` and
`shared_library_only`. Both forms export the same symbols. The unused form
adds 90. A C consumer calls the scalar export with 7 and the record export
with (17, 30). The [record replacement](../build/server/tests/unified_record_callback_repin_e2e.py)
first rejects an invalid field guarantee, then replaces the original
binding while retaining the implication proof and caller identity.
The second coordinate changes from 17 to 30. After restart a changed
artifact gives 22 instead of 21 and 31 instead of 30 on a fresh build.
Stale receipts fail before publication. Removing the selected form,
changing its machine or losing the symbol cannot select the other form.
Rejected requests leave the previous headers, binaries and shared companions
unchanged. Restoring the bytes permits complete replay. All four runs retain
importer `e55cc079cf0e8512e837b72c3ff9e1dfd34a8c059d9b51c430dd3f565793bbf3`.

The [modular callback regression](../build/server/tests/unified_callback_repin_e2e.py)
checks the actual reused procedure on File and SQLite. Both retain query
`8ad32cf92d604185d0dcc479f5899e00f3af989c8d39f7f63b7583baecd6817a`.
The transitive case rejects a stale commit after a leaf change.

The [relay test](../src/server/native_dependency_tests.rs) checks two direct
and two transitive contexts. Replacing only the shared object changes its
two contexts and retains the archive's two. Portable metadata tests exercise
target-specific argument and return classification and layout mismatch.
No native Darwin execution, arbitrary callback shapes, external library
version discovery or complete transitive dynamic loader inventory is covered.
