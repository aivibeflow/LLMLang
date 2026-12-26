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

## Mixed callback slots across cold imports (U057, U133)

The [mixed callback witness](../build/server/tests/unified_native_callback_slots.py)
publishes three bindings through HTTP MCP. Linux x86-64 selects two
versioned providers for the same library and symbol, one static-only and
one shared-only. The Apple arm64 binding selects a separate shared-only
declaration in the publication metadata. Its absent provider is outside
the Linux build. The C caller supplies a known doubling function.

Lowering keeps each reachable unified declaration's exact import policy
independent of its resolution. Receipt generation and staging require the
same implementation keys and check the policy, linkage, provenance,
symbol, target and C contract. This prevents a missing unified archive
receipt from reaching the historical archive lookup. Legacy C imports
keep their existing behavior. Staging rechecks state-directory metadata,
including an observed absence. A newly appearing file or substitution of
a symlink cannot satisfy that observation. The checks add no wire fields.

The [staging test](../src/server/native_dependency_tests.rs) removes each
resolution with both artifacts still installed and changes the policy,
target, enclosing convention and nested callback convention independently.
The HTTP test checks missing providers and version reports, stale and
partial receipts, changed metadata bytes and optimization mismatch.
Rejected builds preserve the prior output. Updating the shared provider
under the same version assertion changes its artifact identity and keeps
the static receipt. The Linux witness observes 23 and 27 before replacement,
then 23 and 31 at O0 and O3. File and SQLite each restore the package in
a fresh state directory, refuse a build without providers, then replay
both optimization levels with the exact provider files and assertions.
The package VersionHash is
`782f63f9e3b747c4d853c4fd49f7204936db7f594785261f036c945d4c9019f4`.
Foreign behavior remains assumed. Apple coverage is metadata only.

```sh
python3 -B draft/build/server/tests/unified_native_callback_slots.py draft/build/server/target/debug/llmlang-server
```

## Matching merged aggregate callback receipts (U052, U133)

A selected declaration can serve several callers. Checking each proof
against a projection of the merged receipt detects missing and changed
entries, but filtering by the expected caller can hide an additional
caller. The selected build now also checks every record copy, record
callback and pointer callback plan against the set of replayed
(declaration implementation, caller implementation) pairs. A plan without
a matching proof fails with `MissingDependency`. The existing per-edge
comparison still requires all slots, layouts, owners and contract fields
of that projection to match.

The [HTTP test](../build/server/tests/unified_aggregate_receipt.py)
uses the existing `vendor.compute` guarantee `result.x == value.y`.
Three Linux exports call the same foreign `adapt` declaration with one
known record callback. The by-value caller has no read plan. The shared
and exclusive callers copy before the native call and preserve the input
record. The shared read permits other shared reads. The exclusive read
requires disjoint storage. Only the three callers, application and typed
consumer are selected from the client. A private signature carrier is
checked in the workspace and excluded from the build.

The test checks the retained function signature and public requirement,
the registry and selected capability digest, and the callback's exact
structure and layout spelling. This two-I32 record occupies eight bytes
with alignment four and field offsets zero and four. The System V callback
uses RDI and RAX. A compatible callback replacement keeps the caller and
implication proof and changes the implementation proof and provider pin.
The test also changes the native artifact separately. Missing receipts,
wrong caller keys, a changed convention, offsets or parameter placement,
a stale graph or refinement context and the missing selected artifact
must leave the last successful output intact.

Both static-only and shared-only runs install a competing provider.
For input (17, 30) all three calls return (30, 17), then (30, 30) after
repinning, then (30, 34) with the replacement native artifact. Fresh
File and SQLite imports replay the repinned O0 and replacement O3 inputs
for each policy. This is a conditional Linux witness. Foreign code
remains assumed. The existing Linux-only authoring gate rejects this
foreign tail at other target scopes. No native Darwin behavior, reference
retention or ownership transfer is established.

```sh
python3 -B draft/build/server/tests/unified_aggregate_receipt.py draft/build/server/target/debug/llmlang-server
```

## Retaining a native selection across a rejected commit (U090, U133, U134)

A workspace verification can select foreign implementations during
dependency admission even when the client omits `native_candidate`.
Previously a failed commit could replace that revision's successful report
with a rejection. A retry after restart then had no earlier artifact
identity to compare against. The [recording step](../src/server/lib.rs)
now applies the same preservation check to verification and commit before
writing either verification history or workspace state. The failed result
is returned with its diagnostics. A successful explicit verification can
still replace the selection.

The [transaction test](../build/server/tests/unified_native_transaction.py)
publishes a three-caller aggregate callback and reopens the client. It
runs File with a static-only archive and SQLite with a shared-only object.
Both environments include the competing linkage form. The test removes
the selected provider before commit and restarts with a different valid
provider. Both commits fail. The successful recheck keeps the public
callback requirement, implication and implementation proof identities.
Foreign edge obligation hashes stay fixed while their concrete query
hashes change. This comparison concerns proof identity and makes no claim
about solver cache hits.

Adding a version report after candidate verification changes the selected
inputs even when artifact bytes are unchanged. Commit refuses until the
metadata is reverified. An unsupported Apple target request cannot clear
the earlier selection. The test compares the raw draft and publication
tables, including obligations, across failed retries and restarts.

After re-verification the Linux O0 witness executes all three exports.
An edited candidate can change the VersionHash before publication. Its
feature index is derived from the edited graph. The stored index is checked
against the active publication, which is still authenticated independently
along with every selected provider. Corrupting the live base index blocks
verification. Restoring it allows the edited candidate to be checked.

Removing the shared-reference C export invalidates the old workspace
revision. The O3 selection drops precisely that caller's copy and callback
plans. Replaying either obsolete plan fails. The O3 consumer executes the
remaining by-value and exclusive-copy exports and checks that the original
record stays unchanged. These controls retain the existing conditional
foreign assumptions and do not execute Darwin code.

```sh
python3 -B draft/build/server/tests/unified_native_transaction.py draft/build/server/target/debug/llmlang-server
```

## Independent workspaces and switched publications (U031, U090)

A commit can exit after switching the package directory and before
saving the winning workspace into the catalog. In that interval the
predecessor and journal both carry reports for the committing revision.
Recovery used to check the journal's status and proof-run references
without comparing its native candidate against that earlier verification.
A changed artifact identity could therefore survive journal replay.
[Recovery](../src/server/live_publication.rs) and commit now share
the [same selection comparison](../src/server/lib.rs) for a previously
verified revision. It checks native candidate inputs, foreign resolutions
and selected package providers. Recovery compares the durable observations
from the transaction. Subsequent builds still discover and check their own
provider environment.

The [process-exit regression](../src/server/native_dependency_tests.rs)
interrupts a commit after the directory switch with a second verified
workspace open. On each store it independently changes the candidate
artifact digest, the foreign proof's resolution and the selected provider
map. Recovery must refuse each changed journal and retain the predecessor.
The original journal recovers, closes the competing workspace to commit,
and supplies the exact inputs for an ordinary build.

The [MCP interleaving](../build/server/tests/unified_native_workspaces.py)
opens two workspaces on one publication. The writer removes the C export
taking a shared reference. The other workspace retains the original
selection. Both verify before the provider artifact and metadata change.
Neither can commit against those stale inputs. The test compares the live
tables, obligations, package files and uncommitted workspace before and
after the refusals. After re-verification the writer publishes a two-caller
selection. The other workspace remains superseded across restart and
after a fresh workspace restores the original export and VersionHash.

The Linux archive case starts on File and imports into SQLite. The shared
case starts on SQLite and imports into File. The O0 consumer observes
(30, 17) and the O3 consumer observes (30, 21) after replacement. Both
use the original copy and callback plans and preserve the input. The
test compares every package file digest across the clean import, including
the feature index, then replays the selected build inputs. This exercises
interleaved workspaces under the existing single-writer rules. No native
Apple execution or new foreign assumptions are involved.

```sh
python3 -B draft/build/server/tests/unified_native_workspaces.py draft/build/server/target/debug/llmlang-server
```

## Preference policies and discovery failures (U133)

On `e17fe973eabb4f0c0ae835b42e82eadbe1450c65`, an ordinary build
of a consumer pinned to the routes provider succeeded with a fallback
archive when the preferred shared library path was a symlink loop.
Discovery silently discarded failed file lookups and reads.

[Discovery](../src/server/unified_native.rs) now distinguishes a missing
directory entry from a present provider that cannot be inspected. For
either first policy, discovery errors in either admitted form fail the
build. An only policy still ignores inaccessible files of the excluded
form. Readable files continue through the existing identity checks.
Missing files still permit fallback under the linkage matrix. Valid
symlinks retain the selected file's digest and the original location's
metadata checks.

The [ordinary build regression](../build/server/tests/unified_native_preference_e2e.py)
publishes the versioned routes package with both preference orders and
a consumer requiring one Linux binding. It builds and executes a C
consumer, restarts the server, and replays the complete inputs. Removing
the preferred file changes the observed result from 21 to 30. A loop,
dangling link or directory in its place blocks both a fresh build and
replay of the fallback receipt, preserving the published outputs. A
working link to the saved bytes allows exact replay. The test covers
both orders on File and SQLite, with no change to foreign assumptions
or claim of Darwin execution.

Run from `draft/build/server` after the conformance build above.

```sh
python3 -B tests/unified_native_preference_e2e.py target/debug/llmlang-server
```
