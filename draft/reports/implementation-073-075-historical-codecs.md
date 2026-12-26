# Historical and unified record compatibility

Focused U030, U031 and U136 checks from
`37838c74f8d2004c895dcce927663b7eafc98260`.
[ADR-079](../adr/079-release-only-package-migration.md) has no released
language transition to apply here. These are development fixtures.

## Decoder selection and evidence

The [profile rules](../adr/implementation-073-075-unified-profile.md)
select the decoder before any table inspection. Historical packages use
JSON manifests and indexes. Unified packages use Protobuf for both.
All carry framed Protobuf records. The [record tests](../src/library/record.rs)
pin source, foreign, interface, version, import, static and constant bytes.

| Profile | Existing registration and families | Tracked inputs at the base |
| --- | --- | --- |
| V15 | Nine supported editions through 2.5.8.1.1 without the imports table. Fifteen tables with string source bodies, legacy C declarations and the original structure family. | 28 directories in 2.5.8.1.1 including six package roots, ten examples, five server fixtures and seven bootstrap controls |
| V16 | 2.5.9.1.1 without imports. Fifteen tables, shared historical source encoding and exact declarations, layouts, types and ABI bindings. | No tracked package directory. The exact record vectors and MCP-authored exact_wire supply positive controls. |
| V17 | 2.5.8.1.1 with imports, even when empty. Sixteen tables. Source and foreign bodies use message envelopes. ImportRecord carries a provider and import hash. Other families reuse V15. | One darwin_io package with ten declarations and one System provider, metadata only |
| Unified | Seventeen tables. Dedicated function, interface, version, flat import and static records. The four structure tables reuse the V16 family. Public conformance MCP admission remains 2.5.8.1.1. | 33 Protobuf manifests in 2.5.8.1.1 across 24 package directories, five examples and four server fixtures |

The inventory counts directories rather than unique identities. It also
found the intentional unsupported JSON profile in tools/bootstrap/invalid-profile.
The library recognizes unified manifest instances for supported editions
independently of MCP admission. Existing constant rules restrict named
constants to SIMD and callable-effects editions.

## Full read consistency

Before this change a V15 manifest with an extra imports dump loaded and
silently lost the table. [Full package and graph reads](../src/library/spg.rs)
now reject a registered binary table outside the selected historical
profile and a unified index beside a historical table. Unrelated files
and optional text dumps remain ignorable. Single-record and index operations
still check only the requested table. No encoder, manifest identity or
edition mapping changed.

[Library tests](../build/library/tests/unified_profile.rs) round-tripped
all 29 historical inputs and compared binary dumps, companion indexes
and manifest bytes. The registration checks cover all ten supported
editions with and without historical imports, including invalid writes
that leave no destination. Mixed reads leave no text output. Existing
V16 tests still exercise rejection of stale signature references and
forged geometry on load. Historical save alone is not a graph proof.

The [MCP test](../build/server/tests/unified_layout_storage_e2e.py) fixes
SHA-256 vectors over sorted filenames, a zero separator and each file's
binary digest. The vectors cover 31 V15 linux_net files and 33 V17
darwin_io files, including retained run history. Freshly authored vectors
cover 29 V16 exact_wire files and 33 each for unified linux_net and statics.
Those vectors exclude timed verification run files. Recovery separately
compares every logical row including runs. The [layout report](implementation-073-075-layout-storage.md)
describes the exact export, binding, static contract and named constant.

File and SQLite each restored both retained snapshots from clean Git,
rejected three mixed-profile imports and preserved durable state on failure.
The authoring replay passed in both directions across stores, with 39
malformed imports and one stale replacement refused per direction.
The two Linux C witnesses passed at O0 and O3 in both directions.
No Darwin execution or catalog edits were involved.

## Remaining edition decision

Unified 2.5.9.1.1 stays refused at MCP. Before any future acceptance,

1. Record an explicit adoption decision for the edition and the supported
   structure, ABI, export, static and constant combinations.
2. Specify which existing construction proofs and target constraints apply.
   Keep unsupported initializer calls, mutable observation, ownership and
   foreign effects refused unless separately adopted.
3. Require positive public authoring, verification, commit and clean
   cross-store replay of each approved combination. Retain old byte vectors,
   cross-edition refusals and rollback controls.

## Reproduction

The four focused library invocations passed 11 record, 12 profile,
four persistence and five graph tests with Rust 1.85.1.

```sh
lib=draft/build/library/Cargo.toml
cargo test --locked --manifest-path "$lib" --lib -- historical_function_records_keep unified_interface_commits canonical_static_variable_records static_variable_wire_rejects legacy_constant_wire utf8_literal_wire exact_record_rows unified_import_wire_tests unified_version_wire_tests
cargo test --locked --manifest-path "$lib" --test unified_profile -- historical_manifest historical_packages_resave retained_examples manifest_members_identify complete_unified_package_round_trips unified_dumps_are exact_rows_survive unified_version_hash_vectors unified_import_pin_matrix historical_editions
cargo test --locked --manifest-path "$lib" --test persistence -- preserves_legacy_imports exports_use_typed_declarations constants_round_trip_and_require rejects_invalid_versions
cargo test --locked --manifest-path "$lib" --test graph -- exact_layout_archive v16_signatures graph_resolves_exact_constant selected_member_edges
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
PYTHONPATH=draft/build/server python3 -B draft/build/server/tests/unified_layout_storage_e2e.py draft/build/server/target/debug/llmlang-server
```
