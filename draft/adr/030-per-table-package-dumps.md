# ADR-030 — Per-table package dumps and optional JSON text dumps

- **Status** — Accepted
- **Accepted** — 2026-11-26
- **Date** — 2026-11-26
- **Amended** — 2026-12-14 (supported profile combinations and fixed-width index design)
- **Scope** — Physical layout of the table-based repository dump profile and options of the persistence library
- **Related decisions** — [ADR-024](024-package-directory-and-protobuf-dumps.md) · [ADR-027](027-scalar-spg-relational-projection.md) · [ADR-028](028-structure-relational-projection.md) · [ADR-029](029-caller-scoped-verification-obligations.md)

This decision distinguishes the implemented repository codecs from the `index-v1` design for a future profile. The v15 examples describe the baseline before the exact-layout changes in [ADR-068](068-network-byte-order-in-structure-layouts.md).

## Context

ADR-024 defines indexed, independently compressed Protobuf records and leaves their partitioning across files open. The table-based profile needs a deterministic mapping from tables to files. Tests also need a readable representation of the Protobuf messages produced by save and decoded by load so they can compare the two paths.

## Decision

1. **Use one dump and one index per table in each package.** Each table declared by the selected dump profile has its own table-specific data file and separate index file, including an empty pair for a table with no rows. Each data file contains only that table's framed Protobuf records. The profile defines stable file names and record order. Record framing and independent compression follow ADR-024.
2. **Store the exact LLMLang language version in a separate package manifest file.** The package has one manifest with a required `language_version` field. The loader reads it before loading table records and selects the supported language semantics for that version. Reject a missing, invalid, or unsupported version. Table indexes use the package-wide version from the manifest. The physical index and Protobuf encoding remain governed by the repository profile.
3. **Index records by Content Hash and byte offset.** Each entry maps the record's Content Hash to its zero-based byte offset from the beginning of that table's data file. The offset points to the start of the record frame. The table file is determined by the index's companion file, and the compressed length is read from the frame header. A validated cache can be checked by hash before opening the data file. On a cache miss, validate the offset and frame bounds, decode the record, and verify its Content Hash. A frame scan must reproduce the index from the verified records and the profile selected from the package manifest.
4. **Expose an opt-in JSON text dump on both save and load.** Both operations accept a Boolean option, `write_text_dump`, defaulting to `false`. When enabled on save, emit an additional JSON file per table from the same Protobuf messages used to write the binary dump. When enabled on load, emit the corresponding files from the successfully decoded and validated Protobuf messages. Preserve table record order. Use the Protobuf JSON mapping (ProtoJSON) for historical records. For unified records, expose the decoded `canonicalBody` and `selectedManifest` as logical values. Use a separate output destination on load so that a text export never edits the input package. With the option disabled, neither operation emits JSON. JSON text dumps are auxiliary outputs and do not affect canonical package bytes, indexes, semantic hashes, or binary loading.

In repository profile v15, `FunctionRecord.canonical_body` is a Protobuf `string` containing the source block. Its ProtoJSON representation is a JSON string. Structured scalar workspace bodies stay outside the package format.

The diagram shows the binary save and load paths and the optional outputs. The manifest supplies the language version, and each index entry points to one frame in its companion file.

```mermaid
flowchart LR
    M["Table Protobuf messages"] --> D["Table dump"]
    M --> I["Table index with hash-to-offset entries"]
    P["Package manifest with language version"] --> L
    D --> L["Validated binary load"]
    I --> L
    M -. "Save flag enabled" .-> J["Optional JSON view"]
    L -. "Load flag enabled" .-> J
```

Repository profile `llmlang.spg.tables.v15` stores each textual SHA-256
digest as exactly 64 lowercase hexadecimal digits. This encoding applies to
manifest digests, package snapshot IDs, table hash columns and their
references, and index keys. Prefixes are invalid. Each binary frame stores its
Content Hash as 32 raw bytes. ProtoJSON preserves the text stored in Protobuf
string fields. A migration that changes logical rows regenerates the affected record hashes
and indexes.

## Implemented table profiles

Require exactly one package manifest before opening tables. The file
`manifest.pb` selects the unified Protobuf reader. Historical packages use
`manifest.json`, where `profile` selects one of the following three codecs.
Both readers check the edition and language component registry digest.

| Repository profile | Eligible language edition | Table layout |
| --- | --- | --- |
| `llmlang.spg.tables.v15` | Supported editions except `2.5.9.1.1` | 15 baseline tables. Source bodies use a Protobuf string. A legacy C import uses `c_import`. |
| `llmlang.spg.tables.v16` | `2.5.9.1.1` | 15 tables with exact structure, layout, type and binding encodings. |
| `llmlang.spg.tables.v17` | `2.5.8.1.1` | Adds `imports` to the baseline. Function bodies select `source` or `foreign`. |

In `2.5.8.1.1` the historical writer selects v17 when the `imports`
table is present, including an empty table, and v15 otherwise. In v17 an import
has a required `import_hash` string primary key and a required
`provider` object with `abi`, `linkage` and `library` strings. A
`foreign` body references that key and names a `symbol`. Package pins
remain in manifest `dependencies`.

The unified package manifest carries only the edition and registry digest.
Reject the superseded three-field encoding as unsupported, even if its
`profile` repeated the edition. Reject unknown fields and any `dependencies`
member, including an empty one. Never infer the codec from table contents
or retry a failed decode with another reader.

`SelectedManifest.profile` equals the package’s `language_version`.
It remains field 1 of `SelectedManifestRecord` in the `VERSIONS` table.
Omitting the redundant field from `UnifiedPackageManifest` changes the
package manifest bytes and preserves `VersionHash` for the same selection.

Unified packages use `(library, type, version)` imports, canonical LLMLang
function text and the `static_variables` table. Check the edition and
component registry before admitting the package.

The unified repository stores structured objects as Protobuf, including
nested operands, declarations and version selections. It never wraps a
serialized JSON object in a string or bytes field. Keep the canonical
preimage rules for each hash. Reconstruct those bytes from validated
logical values. JSON for MCP, optional readable table views and diagnostic
reports remains independent of storage.

| Unified file or field | Protobuf message and constraints |
| --- | --- |
| `manifest.pb` | `UnifiedPackageManifest` with required strings `language_version` (2) and `language_component_registry_digest` (3). Reserve field number 1 and the name `profile`. |
| `<table>.dump` | Independently framed and compressed Protobuf records in primary-key order, including an empty dump with its header for an empty table. Limit each complete raw record to 1 MiB in this implementation. |
| `<table>.index.pb` | `UnifiedTableIndex.entries` (1), repeated `UnifiedIndexEntry` with strictly increasing 32-byte `content_hash` (1) and the matching frame's unsigned 64-bit byte `offset` (2). An empty table has a zero-byte index. |
| `SemanticFunctionRecord.canonical_text` (8) | Require the existing versioned canonical LLMLang text under [ADR-074](074-bodyhash-and-duplicate-discovery.md). Reconstruct and validate the typed AST, check canonical reprinting and derive BodyHash from the semantic projection. Include the exact versioned text in ImplHash. The separate `canonical_body` field (3) belongs to the experimental draft. |
| `SelectedVersionRecord.selected_manifest` (2) | Required `SelectedManifestRecord` with `profile` (1), implementation and interface hashes (2–3), function and structure bindings (4–5), unversioned import keys (6), exports (7), constant and structure hashes (8–9), reserved tag 10, contract requests (11), explicit roots (12) and selected static pairs (13). Validate canonical ordering and reconstruct VersionHash (1) and the stamped rows. |
| `package.pb` | Server descriptor with the owning `name` and `selection`, including optional label metadata and entry point. Validate against the admitted tables. |

The [record schema](../build/library/proto/spg.proto) and
[storage schema](../build/library/proto/storage.proto) specify the field
types and numbers. `StoredValue` uses a typed scalar or a container with
ordered children. Only object children carry keys. Require unique keys
in ascending UTF-8 order, exact signed or unsigned integers, finite
binary64 real values and a canonical round trip. Limit `StoredValue` to
96 child edges from its root at depth zero. Apply the stricter semantic
limits separately. Use Protobuf for durable unified state, journals,
mappings and stored receipts. Reject mixed manifests, incompatible
encodings and unknown fields. Historical packages retain their original
manifest, index and record codecs.

The three historical profiles store one `<table>.dump` and one `<table>.index.json`
per table. The index is a compact JSON object mapping 64-digit lowercase
hexadecimal Content Hash keys in ascending order to unsigned decimal
frame offsets, with a final LF. The implementation currently limits each
metadata file to 16 MiB. This temporary resource limit imposes no
architectural ceiling on an index or table.

## Fixed-width binary table index (`index-v1`)

A future repository profile must explicitly select `index-v1` before
using it. Preserve one `<table>.dump` and one `<table>.index.bin` per
table. Use the manifest profile to choose the codec. Never reinterpret
an existing profile, infer a codec from available files, or fall back to
an alternate index after a validation failure. The persistent structure
uses the following required fields, with no padding or trailer. Integers
are unsigned little-endian. Byte positions are zero-based. The 16-byte
header is followed by exactly `count` 40-byte entries.

| Byte position | Field | Type | Constraint |
| --- | --- | --- | --- |
| 0 | `magic` | 4 bytes | ASCII `LLIX` (hex `4c 4c 49 58`). |
| 4 | `version` | u32 | Exactly 1. |
| 8 | `count` | u64 | Number of frames in this table's dump. Zero for an empty table. |
| `16 + 40 × i` | `content_hash` | 32 bytes | Raw SHA-256 Content Hash of the referenced frame's logical record. Unique key within this table. |
| `48 + 40 × i` | `frame_offset` | u64 | Unique start of the corresponding frame header, measured from the beginning of the companion dump. |

For `0 ≤ i < count`, entries are strictly increasing by unsigned
lexicographic order of the raw hash bytes. Dump frames remain in row
key order, so offsets need not increase in index order. Check that the
file has exactly `16 + 40 × count` bytes using checked arithmetic before
allocation or seek. An empty index contains the 16-byte header alone.
Reject unknown magic or version, arithmetic overflow, truncation,
trailing data, duplicate hashes or offsets, and out-of-order hashes.

The companion dump begins with the eight bytes `4c 4c 53 50 47 0b 0d 0a`.
A frame contains the compressed and uncompressed lengths (two u32
little-endian fields), the raw 32-byte Content Hash, then the independent
LZ4 block. Full validation scans the dump, verifies record boundaries,
lengths, decoding and recomputed hashes, and requires exact equality
with the canonical index regenerated from all frames. Reject missing
or extra entries, offsets other than exact frame starts, out-of-bounds
ranges and mismatched hashes. Explicit recovery can rebuild the index
from a verified dump. Never replace a valid generation with a partial one.

For a validated immutable generation, support binary search by hash
and parallel reads of disjoint entry ranges without materializing the
entire index. A validated cache hit skips the frame read and decode.
On a miss, validate the selected frame bounds and compare the indexed,
stored and recomputed hashes. An isolated lookup does not establish
full dump integrity. An implementation unable to address a valid file
must report a resource limit explicitly and leave the package intact.

Migration validates the source using its own profile, emits the selected
destination encoding in a new generation and checks it before publication.
Re-encoding only an index preserves logical records and semantic hashes.
Retain existing snapshots for replay. A million entries require
40,000,016 bytes, including the header. This is a size calculation.
Processing time, peak memory and Git delta costs require measurement.

## Typed table records

The baseline profile `llmlang.spg.tables.v15` contains all 15 tables,
including empty `exports` and `constants` tables.
Every table record uses explicit Protobuf fields. Structured columns use
named messages and closed `oneof` variants. Unknown logical fields and
noncanonical Protobuf records are rejected.

| Table | Structured columns in v15 |
| --- | --- |
| `exports` | Required `declaration: CExportDeclaration`. |
| `functions` | Optional `c_import: CImportDeclaration`, present for a C import in place of `canonical_body`. |
| `contracts` | Optional `state_signature: StateSignature` and ordered `review_records: repeated ContractReview`. A state role shape selects a view or an exact structure implementation. |
| `contract_rules` | Optional `predicate: RulePredicate`. Its `oneof` selects a Boolean, expression, state predicate, process case, or conversion check. A state predicate selects a Boolean, signed integer, field observation, negation, or binary expression. |
| `structures` | Required `canonical_declaration: StructureDeclaration`, with named fields, parents, copy policy, and optional contract, cleanup, resource, and variants. |
| `structure_types` | Ordered `ordered_member_types: repeated MemberType`. A member type selects a scalar, structure implementation hash, type hash, constant hash, or ordered variant payload. |
| `structure_layouts` | Required `target_abi_profile: TargetAbiProfile` and `layout_descriptor: LayoutDescriptor`, with byte offsets, sizes, alignment, padding, and stride. |
| `constants` | Required `canonical_declaration: ConstantDeclaration` with a literal or enumeration arm. |

`ExportRecord` has the composite primary key `(version_hash, interface_hash)`.
Its required fields are `1 version_hash: string`, `2 interface_hash: string`,
and `3 declaration: CExportDeclaration`. The hashes reference `VERSIONS` and
`INTERFACES`. The declaration has required `1 abi: string` and
`2 symbol: string`, with optional `3 signature: CSignatureDeclaration`.
`CImportDeclaration` has required `1 abi: string`, `2 symbol: string`,
`3 linkage: string`, and `6 library: string`. Field 4 is reserved.
Optional fields are `5 signature: CSignatureDeclaration` and `7 effect: string`.
The library is a base name selected for the declared ABI and linkage. In
either declaration, the signature contains ordered `1 parameters: repeated CParameterSlot` and required
`2 result: CTypeAliasSlot`. Both slot types contain optional `1 type: string` for the C type alias.
`CParameterSlot` also contains optional `2 name: string`. The alias overrides
the default C type. An explicit parameter name must be a valid C identifier,
and the effective names must be unique. The C header uses the explicit name
or generates `arg_N` from its zero-based position.

The [current schema](../build/library/proto/spg.proto) defines all field numbers and message types.
Reject unsupported profile and edition combinations before reading
any tables. Historical text dumps use ProtoJSON. For unified bodies and version selections,
the text export and MCP inspector expose the decoded logical values.

## Alternatives and consequences

A shared dump can reduce file count, at the cost of tracking the table or record kind for each lookup. Per-table files allow independent reads and index rebuilds and increase the number of files in a package. An always-on JSON export would make every save and load perform additional serialization and I/O. The flag lets tests and debugging tools request the readable output explicitly.

Fixed-width entries remove hex and decimal parsing and permit direct byte
addressing. They do not prevent an insertion near the start of the dump
from changing many frame offsets. Keep the one-index design and measure
the consequences on representative Git histories before considering
additional partitioning. [RT-27 storage requirements](../../research/toolchain-and-collaboration/RT-27/RT-27-SPG-REPOSITORY-STORAGE-FORMAT-REQUIREMENTS.md)

## Validation before claiming support

- Round-trip a package with several tables, including an empty table. Verify that each index resolves only records in its companion file and that rebuilding it yields the same entries.
- Reject a missing manifest or an invalid or unsupported manifest language version. Reject offsets outside the file, malformed frames, and record hash mismatches.
- Check both flag settings on save and load. Confirm that the flag is off by default, that enabled exports represent the same messages in the same order, and that enabling JSON leaves the manifest, binary dump, and index bytes identical.
- Round-trip the two-field unified manifest. Reject field 1 even when its value matches the edition. Check that the selected manifest retains its edition and that an unchanged selection reproduces the same VersionHash.
- Exercise the supported v15, v16 and v17 combinations and reject unsupported pairs in full-package load, graph load, indexed lookup and rebuild. Verify the v15 writer rejects unknown fields in structured columns. Keep existing JSON indexes byte-identical.
- For `index-v1` compare two independent encoders on zero, one and a million entries. Check the empty index bytes `4c 4c 49 58 01 00 00 00 00 00 00 00 00 00 00 00`, reversed input order, nonmonotone offsets and a frame beyond 4 GiB. Exercise each malformed case above, including a count that would overflow the file-size computation.
- Verify cache hits perform no frame I/O. Compare sequential and parallel lookup results. Measure cold and warm lookup, rebuild time, peak memory and Git pack deltas for insertions and deletions under fixed workloads. Verify migration from each supported source and restoration without a cache.
