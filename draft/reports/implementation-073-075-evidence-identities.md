# Unified evidence identity on publication and reopen

U030 and U031 checkpoint from `80a6bf66001c2387ad58c5562862cedde4cbe7cf`.
The [profile](../adr/implementation-073-075-unified-profile.md) defines the
closed table set. The [migration inventory, section 3.6](../adr/implementation-073-075-migration-inventory.md)
records the server's verification identity domains.

## Admission boundary

A writer can re-encode an edited attempt with a valid frame digest and
table index. Neither the selected VersionHash nor a matching run key and
run_id column establishes that the key still identifies those inputs.
The [server](../src/server/verification_runs.rs) now checks the following
before a unified publication enters staging, when reading a package and
when opening durable snapshots, workspaces or a pending successor.

* Recompute the v1 obligation digest over the logical row excluding its own
  obligation_hash. Both the column and the map key must match.
* Resolve every run to a local obligation. Recompute the v2 run ID from
  that obligation ID, status, toolchain digest and checked_at, then check
  both the column and map key. Certificate bytes remain outside this ID.

This checks the recorded identity. It cannot establish the truth of the
status or freshness of a verification context. Imports remain unchecked.
Generic SPG vectors with opaque run IDs, historical decoding, proof receipts,
feature indexes and VersionHash keep their existing rules.

An independent read of the 24 tracked `draft/packages/**/manifest.pb`
directories at the base found only edition `2.5.8.1.1`. Counting physical
rows per directory, including repeated profiles, all 1,270 obligations
(470 body, 457 call, 343 refinement) and 2,968 runs matched. The check
decoded the two length-delimited string records from each LZ4 frame and
hashed compact sorted JSON with the recorded domain and inputs. The runs
included 375 UNKNOWN results. No publication was regenerated or retired.

## Family coverage

| Unified family | Check exercised |
| --- | --- |
| Package manifest and versions | Unknown fields, truncation, split profile and edition, relabeling both to 2.5.9.1.1 with unchanged signatures, substituted version identity |
| Imports, interfaces, function signatures and bindings | All five import kinds in library tests, canonical wire records, exact provider recovery and missing selected binding |
| Contracts and contract rules | Unknown fields and missing referenced contracts with valid empty table and index |
| Obligations and runs | Unknown fields, missing obligation, valid SPG encoding with stale server identities |
| Structure bindings, structures, layouts and types | Complete-table SPG round trip and deterministic dumps |
| Exports, constants and static variables | Typed export rejection, constant edition check, static round trip and version vectors |
| Semantic roots | Entry and membership links in the selected manifest of the restored direct and imported caller |

The [HTTP MCP replay](../build/server/tests/unified_recovery_e2e.py) extends
the [earlier 19 controls](implementation-073-075-unified-recovery.md)
with four manifest changes, nine unknown-field records and three tables
emptied together with their indexes. Each File and SQLite run refused 35 imports and three
stale build requests, preserved durable state on rejection, restored all
rows from Git and reproduced the publication bytes after restart and
reimport. The Linux executable exited with code 3 without output.

The [transaction test](../src/server/transaction_tests.rs) varies the
context hash, status, toolchain digest and timestamp individually. It
uses SPG save to regenerate physical hashes and indexes, then checks MCP
import, the publication writer and restart separately on each store.

## Reproduction

All 12 unified profile, six persistence and 12 server tests below passed.
Run from the repository root with Rust 1.85.1 and the verification tools installed.

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --test unified_profile -- complete_unified_package_round_trips unified_interface_save unified_dumps_are unified_static_variable unified_version_identity unified_verification_history unified_import_pin_matrix unified_version_hash_vectors exact_rows_survive all_five_import unified_packages_refuse
cargo test --locked --manifest-path draft/build/library/Cargo.toml --test persistence -- exports_use preserves_legacy verification_certificates constants_round_trip_and all_tables_round_trip rejects_invalid_versions
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- transaction_tests:: verification_runs::
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
python3 -B draft/build/server/tests/unified_recovery_e2e.py draft/build/server/target/debug/llmlang-server
```

The remaining gap is an independent positive exact-layout edition MCP
replay with populated structure and export tables and per-family corruptions,
plus equivalent nonempty static and constant controls in both stores.
The cross-edition negative only tests relabeling. This run does not
exhaust historical codecs, alternate semantic roots or foreign providers.
