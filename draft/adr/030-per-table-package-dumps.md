# ADR-030 — Per-table package dumps and optional JSON text dumps

- **Status** — Accepted
- **Accepted** — 2026-11-26
- **Date** — 2026-11-26
- **Scope** — Physical layout of the table-based repository dump profile and options of the persistence library
- **Related decisions** — [ADR-024](024-package-directory-and-protobuf-dumps.md) · [ADR-027](027-scalar-spg-relational-projection.md) · [ADR-028](028-structure-relational-projection.md) · [ADR-029](029-caller-scoped-verification-obligations.md)

The exact-layout schema in [ADR-068](068-network-byte-order-in-structure-layouts.md) requires a new versioned repository profile. The typed records below describe the existing v15 encoding.

## Context

ADR-024 defines indexed, independently compressed Protobuf records and leaves their partitioning across files open. The table-based profile needs a deterministic mapping from tables to files. Tests also need a readable representation of the Protobuf messages produced by save and decoded by load so they can compare the two paths.

## Decision

1. **Use one dump and one index per table in each package.** Each table declared by the selected dump profile has its own table-specific data file and separate index file, including an empty pair for a table with no rows. Each data file contains only that table's framed Protobuf records. The profile defines stable file names and record order. Record framing and independent compression follow ADR-024.
2. **Store the exact LLMLang language version in a separate package manifest file.** The package has one manifest with a required `language_version` field. The loader reads it before loading table records and selects the supported language semantics for that version. Reject a missing, invalid, or unsupported version. Table indexes use the package-wide version from the manifest. The physical index and Protobuf encoding remain governed by the repository profile.
3. **Index records by Content Hash and byte offset.** Each entry maps the record's Content Hash to its zero-based byte offset from the beginning of that table's data file. The offset points to the start of the record frame. The table file is determined by the index's companion file, and the compressed length is read from the frame header. This refines ADR-024's lookup rule for this profile. A validated cache can be checked by hash before opening the data file. On a cache miss, validate the offset and frame bounds, decode the record, and verify its Content Hash. A frame scan must reproduce the index from the verified records and the profile selected from the package manifest.
4. **Expose an opt-in JSON text dump on both save and load.** Both operations accept a Boolean option, `write_text_dump`, defaulting to `false`. When enabled on save, emit an additional JSON file per table from the same Protobuf messages used to write the binary dump. When enabled on load, emit the corresponding files from the successfully decoded and validated Protobuf messages. Use the Protobuf JSON mapping (ProtoJSON) and preserve table record order. Use a separate output destination on load so that a text export never edits the input package. With the option disabled, neither operation emits JSON. JSON text dumps are auxiliary outputs and do not affect canonical package bytes, indexes, semantic hashes, or binary loading.

In the current repository profile, `FunctionRecord.canonical_body` is a Protobuf `string` containing the source block. Its ProtoJSON representation is a JSON string. Structured scalar workspace bodies stay outside the package format.

The diagram shows the binary save and load paths and the optional outputs. The manifest supplies the language version, and each index entry points to one frame in its companion file.

```mermaid
flowchart LR
    M["Table Protobuf messages"] --> D["Table dump"]
    M --> I["Table index with hash-to-offset entries"]
    P["Package manifest with language version"] --> L
    D --> L["Validated binary load"]
    I --> L
    M -. "Save flag enabled" .-> J["ProtoJSON text dump"]
    L -. "Load flag enabled" .-> J
```

Repository profile `llmlang.spg.tables.v15` stores each textual SHA-256
digest as exactly 64 lowercase hexadecimal digits. This encoding applies to
manifest digests, package snapshot IDs, table hash columns and their
references, and index keys. Prefixes are invalid. Each binary frame stores its
Content Hash as 32 raw bytes. ProtoJSON preserves the text stored in Protobuf
string fields. A migration that changes logical rows regenerates the affected record hashes
and indexes.

## Typed table records

Every SPG package uses profile `llmlang.spg.tables.v15`.
It contains all 15 tables, including empty `exports` and `constants` tables.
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
The loader requires v15 and rejects older repository profiles before reading
any tables. Text dumps use ProtoJSON. MCP and the SPG graph expose logical
rows.

## Alternatives and consequences

A shared dump can reduce file count, at the cost of tracking the table or record kind for each lookup. Per-table files allow independent reads and index rebuilds and increase the number of files in a package. An always-on JSON export would make every save and load perform additional serialization and I/O. The flag lets tests and debugging tools request the readable output explicitly.

Exact file names and extensions, manifest and index encodings, and JSON formatting beyond the ProtoJSON mapping belong in the repository profile specification.

## Validation before claiming support

- Round-trip a package with several tables, including an empty table. Verify that each index resolves only records in its companion file and that rebuilding it yields the same entries.
- Reject a missing manifest or an invalid or unsupported manifest language version. Reject offsets outside the file, malformed frames, and record hash mismatches.
- Check both flag settings on save and load. Confirm that the flag is off by default, that enabled exports represent the same messages in the same order, and that enabling JSON leaves the manifest, binary dump, and index bytes identical.

- Reject older profiles in full-package load, graph load, indexed record lookup, and index rebuild. Verify the v15 writer rejects unknown fields in structured columns.
