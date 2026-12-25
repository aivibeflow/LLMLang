# Unified production admission preflight for PR 1069

This focused check starts at `1fdbc71695337bcfcc88e3dc8a83d7c7aaf6ef52`.
Keep U147 **NOT VERIFIED**. The default daemon requires AG-3 for the
unified edition. The conformance feature and unit-test configuration
cannot authorize production adoption. The
[preflight](../../tools/check_unified_acceptance.py) reads the
[plan](../../plan-adr.md) and [adoption criteria](../adr/implementation-073-075-unified-profile.md)
from the specified commit and emits JSON. It performs no builds,
network operations, approvals, final audit or PR mutations.

## Two admission findings

The default server could verify a restored conformance draft. Verification
records history and reports. It could also finish installing a switched
unified publication from a durable journal. In
[the server](../src/server/lib.rs), `verify_revision` now checks the
profile before verification or proof reuse. In `recover`, the matching
live directory and pending program must also pass the same profile check
before catalog activation. Keep all stored-object and retained-function
checks when integrating. The pre-switch rollback path is unchanged.

[The HTTP control](../build/server/tests/unified_adoption_e2e.py) uses
two daemon builds and both File and SQLite. It checks a VERIFIED caller
and its provider. After restart, default inspection works while create,
open, apply, verify, commit, import and build refuse at AG-3 without
changing stored state. The conformance daemon can verify again. The
existing transaction test process exits at the real publication switch.
Default startup then refuses, preserving the journal and catalog payloads.
Eligible recovery restores the exact version and imports and retires the
journal. This requires an eligible daemon to finish a switched transaction
before the default daemon can resume serving that store.

## What the evidence covers

| Gate | Evidence and remaining requirement |
| --- | --- |
| AG-1, AG-8 | Keep the static-variable formula experimental pending written approval. Resolve each O-boundary or record explicit owner acceptance. The [Linux comparison](implementation-073-075-linux-catalog-candidate.json) has admission false, 358 rules and 359 edges. Nine ordinary comparisons and 349 refusals grant no additional hardware authority. |
| AG-2, AG-3 | The pinned historical inventory contains 676 equivalent classifications, eight framing gaps and ten declarations. The 20 checked-in directories have 19 V15 manifests and one V17. Recompute supported body equivalence and complete the edition matrix before enabling. |
| AG-4 | [Publication](../src/server/publication.rs) reconstructs selection, checks stamped projection, VersionHash and closure, then computes target members for linking. Require exact provider imports, active bindings and lifecycle proofs. The HTTP control rejects a missing provider, checks selected record edges and executes the exact cold replay with exit 3. |
| AG-5 | V15–17, profile discrimination and byte-preserving historical saves have focused controls. No pair of explicitly released endpoints was established here. Apply [ADR-079](../adr/079-release-only-package-migration.md) before claiming migration, reverification and rollback. |
| AG-6 | [Live publication](../src/server/live_publication.rs) compares the predecessor and invalidates caches. The crash and concurrency controls complement strict graph and identity checks. Complete the full package, clean Git, named-text and multi-target replay separately. |
| AG-7 | The Python reference and Rust record, wire, capture and stamped version tests agree with the fixed vectors. Review all U017 prerequisites before adoption. |
| AG-9 | Check the RFC, schema, ADR index, glossary and MCP documentation against the actual enabling change. A changed filename alone proves no adoption. |

[Build inputs](../src/server/publication_storage.rs) include the exact
root, imports, transitive provider selections, bindings, native resolution,
target, registry, edition, compiler, generated source digest and build
policies. A catalog name identifies a slot. Replay reconstructs the
selection from active objects and compares the complete receipt. The
control alters six fields separately and omits each field in turn,
including explicit null policies. Each request fails with MissingDependency.
Import and native build report **unchecked**, including after workspace
verification. Execution and a matching receipt cannot upgrade this status.

[Local proof receipts](../src/server/proof_receipts.rs) bind the canonical
query and fingerprint to an integrity-checked result. Corruption is a
cache miss. Reuse still requires the applicable verification context,
[platform facts](../src/server/proof_platform.rs) and retained
[caller premises](../src/server/dependency_upgrade.rs). A compatible
provider change can preserve a modular caller proof while requiring
fresh binding and provider checks. Incompatible requirements, absent
target bindings or stale selections must refuse or trigger rechecking.
The local digest alone cannot authenticate an untrusted proof producer.

## Candidate evidence still required

- U139 and U140 need the exact full CI run, current executions, cross-target
  coverage, formal checks and applicable release results. The earlier
  [ledger](implementation-073-075-readiness.md#combined-linux-file-providers-and-consumers)
  records nine publications and 91 named rows in a focused Linux File/O0
  recovery. Its hash does not bind this candidate. Interface matches,
  archive classifications and experimental slices cannot close the
  remaining packages, examples, stores or optimization levels.
- U141 through U143 require new independent semantic and integrity reviews
  after integration, followed by correction, retesting and an updated
  requirement-to-result trace. The earlier 295-statement mapping and
  focused follow-ups are reference inputs only.
- U144 requires inspecting missing wiring, bypasses and incomplete paths
  beyond the marker scan. The recorded graph leaves the release tasks
  U107, U109, U110, U112–114, U118 and U121 and active spelling U149
  outside the U147 dependency chain. Check their applicability explicitly.
- U145 needs fresh main and PR pins. Observed main
  `dee9cf9e6024dabe69e74587fa616e13ca99aa63` was outside the starting
  candidate's ancestry. Recheck after integrating main without rewriting
  history. U146 requires the final evidence report, plan and PR description.
  Leave U147 open for the prescribed review process.

## Reproduction

Use a clean checkout, Python with PyYAML and the repository MCP test
dependencies. Supply independently resolved full commit IDs. For a local
draft inventory the head and candidate are the same. For CI check out
the exact tested merge with parents main and PR head in that order.
Refresh both remote pins before using any result.

```sh
python3 -B tools/test_check_unified_acceptance.py
python3 -B tools/check_unified_acceptance.py --candidate "$candidate" \
  --pr-head "$head" --main "$main" > "$run/preflight.json"
```

Exit 1 with JSON means review remains required. Exit 2 rejects bad inputs
or failed structural checks. Each criterion carries the pinned wording,
review inputs, dependencies and outstanding checks. SHA-256 values cover
the Git blobs read. Source checks locate guards and status literals.
The separate HTTP test checks behavior. Optional inputs require independent
raw-file digests.

- `--roster FILE --roster-sha256 HEX` takes the maintained
  [Linux v1 roster](../build/server/tests/current_linux_publication_roster.py).
  It checks historical rows and correspondence, target and provider pins,
  reports named and selected rows separately and exposes missing packages.
  Version 1 lacks a candidate pin. Require separate provenance, archived
  named source, exact build receipts and execution results.
- `--ci FILE --ci-sha256 HEX` takes a normalized JSON capture with exactly
  `repository` equal to `aivibeflow/LLMLang`, numeric `pr` 1069, `event`
  pull_request, `workflow` .github/workflows/ci-required.yml, `mode` full,
  `conclusion` success, positive integer `run_id` and `run_attempt`,
  `candidate`, `main`, `pr_head` and a `needs` map from scope and every
  registered suite to success. Confirm raw GitHub run provenance and
  actual checkout independently. A self-consistent capture cannot grant
  readiness.

Focused Linux checks passed on the isolated change. The server had
23 focused library tests and two public readiness runs. Both stores
passed the HTTP admission and transitive replay controls. The library
had 18 codec, graph, vector and historical controls. To reproduce the
cross-build test, set `run` to a fresh absolute temporary directory.

```sh
cd draft/build/server
cargo build --locked --features unified-conformance --bin llmlang-server
cp target/debug/llmlang-server "$run/conformance"
cargo test --locked --features unified-conformance --test unified_readiness
cargo build --locked --bin llmlang-server
cp target/debug/llmlang-server "$run/default"
cargo test --locked --test unified_readiness
cargo test --locked --lib -- transaction_tests:: unified_exchange_recovery \
  unified_replacement_invalidates concurrent_unified_publications \
  reopens_only_matching_unified_catalogs imported_unified_selection
unit=$(cargo test --locked --lib --no-run --message-format=json | python3 -c '
import json,sys
path, = [m["executable"] for m in map(json.loads,sys.stdin) if m.get("executable")]
print(path)')
python3 -B tests/unified_adoption_e2e.py "$run/default" "$run/conformance" "$unit"
python3 -B tests/verification_reuse_target.py "$run/default"
for store in file sqlite
do
  python3 -B tests/unified_transitive_e2e.py "$run/conformance" --state-store "$store"
done
"$unit" local_receipts_use unified_import_rejects_implicit unified_build_replays_only \
  unified_build_receipt_records retired_provider_reports unified_verify_detects_added_removed \
  unified_changed_pin_resolves compatible_body_replacement_reuses_only scalar_caller_proves_only \
  compatible_upgrade_preserves both_apis_reject_stronger unavailable_caller_precondition_proof \
  missing_non_host_binding proof_platform::tests checked_callback_package_repin
cd ../library
cargo test --locked --test unified_profile --test persistence --test graph --test utf8_constants \
  -- vector unknown_profile legacy v15 v16 v17 unsupported_profile
cargo test --locked --test unified_profile -- historical_ manifests_reject_members \
  manifest_members_identify cache_hit_path_validates
```
