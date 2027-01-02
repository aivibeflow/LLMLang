# ADR-024 — Package repository format, Protobuf records and indexes

- **Status** — Accepted design. Candidate and proposed encodings have their own adoption gates.
- **Source decisions** — [ADR-024](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/024-package-directory-and-protobuf-dumps.md) · [ADR-030](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/030-per-table-package-dumps.md)
- **Record rules consolidated from** — [ADR-021](https://github.com/aivibeflow/VeriLang/blob/059d3552c6df126347f746d6c17369dfb361c99a/draft/adr/021-structures-and-data-layout.md) · [ADR-029](https://github.com/aivibeflow/VeriLang/blob/059d3552c6df126347f746d6c17369dfb361c99a/draft/adr/029-caller-scoped-verification-obligations.md) · [ADR-062](https://github.com/aivibeflow/VeriLang/blob/059d3552c6df126347f746d6c17369dfb361c99a/draft/adr/062-package-private-static-variables.md) · [ADR-066](https://github.com/aivibeflow/VeriLang/blob/059d3552c6df126347f746d6c17369dfb361c99a/draft/adr/066-closed-enums.md) · [ADR-070](https://github.com/aivibeflow/VeriLang/blob/059d3552c6df126347f746d6c17369dfb361c99a/draft/adr/070-scheduling-effect-contracts.md) · [ADR-085](https://github.com/aivibeflow/VeriLang/blob/059d3552c6df126347f746d6c17369dfb361c99a/draft/adr/085-function-contract-composition.md)

This ADR owns the package directory, on-disk manifests, record framing, indexes and table wire encodings. [ADR-014](014-git-semantic-merge.md) describes Git authority and semantic merge. Semantic record identities and logical relations retain their definitions in the linked decisions. Apply the [release migration policy](079-release-only-package-migration.md) when admitting historical formats.

## Package records and deterministic export

Git stores authoritative package inputs and metadata. A checkout and its explicitly pinned dependencies must reconstruct the program and its indexes. Produce a readable semantic diff by comparing reconstructed graphs.

Each package is a directory. Records are explicitly framed Protobuf messages with independently readable and decompressible LZ4 payloads. A companion index locates a frame by Content Hash; on a cache miss, verify bounds, decode it and check the logical hash. Rebuild an index only from verified records, and fail import explicitly if data or pinned dependencies cannot be verified. Export is byte-identical for the same logical package and profile. File locations, offsets and compressed bytes do not determine SPG identities.

The unified format uses the Protobuf index. A future repository profile must explicitly adopt the fixed-width alternative below.

## Table files and loading

1. **Use one dump and one index per table in each package.** Each table declared by the selected dump profile has its own table-specific data file and separate index file, including an empty pair for a table with no rows. Each data file contains only that table's framed Protobuf records. The profile defines stable file names and record order. Record framing and independent compression follow the frame and record requirements above.
2. **Store the exact LLMLang language version in a separate package manifest file.** The package has one manifest with a required `language_version` field. The loader validates it and the component registry digest before loading table records under the current language definition. Reject a missing, invalid, or unsupported version. Table indexes use the package-wide version from the manifest. The physical index and Protobuf encoding remain governed by the repository profile.
3. **Index records by Content Hash and byte offset.** Each entry maps the record's Content Hash to its zero-based byte offset from the beginning of that table's data file. The offset points to the start of the record frame. The table file is determined by the index's companion file, and the compressed length is read from the frame header. A validated cache can be checked by hash before opening the data file. On a cache miss, validate the offset and frame bounds, decode the record, and verify its Content Hash. A frame scan must reproduce the index from the verified records and the profile selected from the package manifest.

## Unified storage format

Read and validate exactly one manifest before opening tables. The unified manifest carries only the edition and component registry digest.
Reject unknown fields, a manifest `profile` field, and any `dependencies` member, including an empty one. Never infer the codec from table contents
or retry a failed decode with another reader.

The manifest is the only stored source for the language edition. Recover the edition from `manifest.pb` when rebuilding the existing canonical VersionHash input. Preserve the hash for an identical selection under the same edition.

Unified packages use `(library, type, version)` imports, canonical LLMLang
function text and the `static_variables` table. Check the edition and
component registry before admitting the package.

The unified repository stores structured objects as Protobuf, including
nested operands, declarations and version selections. It never wraps a
serialized JSON object in a string or bytes field. Keep the canonical
preimage rules for each hash. Reconstruct those bytes from validated
logical values. MCP and diagnostic reports can present these logical values independently of storage.

| Unified file or field | Protobuf message and constraints |
| --- | --- |
| `manifest.pb` | `UnifiedPackageManifest` with required strings `language_version` (2) and `language_component_registry_digest` (3). Reserve field number 1 and the name `profile`. |
| `<table>.dump` | Independently framed and compressed Protobuf records in primary-key order, including an empty dump with its header for an empty table. Limit each complete raw record to 1 MiB in this implementation. |
| `<table>.index.dump` | `UnifiedTableIndex.entries` (1), repeated `UnifiedIndexEntry` with strictly increasing 32-byte `content_hash` (1) and the matching frame's unsigned 64-bit byte `offset` (2). An empty table has a zero-byte index. |
| `SemanticFunctionRecord.canonical_text` (8) | Require the existing versioned canonical LLMLang text under [ADR-020](020-immutable-objects-and-implhash-calls.md#canonical-bodies-and-duplicate-discovery). Reconstruct and validate the typed AST, check canonical reprinting and derive BodyHash from the semantic projection. Include the exact versioned text in ImplHash. The separate `canonical_body` field (3) belongs to the experimental draft. |
| `SelectedVersionRecord.selected_manifest` (2) | Required `SelectedManifestRecord` with implementation and interface hashes (2–3), function and structure bindings (4–5), unversioned import keys (6), exports (7), constant and structure hashes (8–9), contract requests (11), explicit roots (12) and selected static pairs (13). Reserve field numbers 1 and 10 and the name `profile`. Validate canonical ordering and reconstruct the outer record’s VersionHash (1) and the version-stamped rows. |
| `package.pb` | Server descriptor with the owning `name` and `selection`, including optional label metadata and entry point. Validate against the admitted tables. |

The [record schema](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/build/library/proto/spg.proto) and
[storage schema](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/build/library/proto/storage.proto) record the source field types and numbers. Apply the changes in this ADR for the adopting format. `StoredValue` uses a typed scalar or a container with
ordered children. Only object children carry keys. Require unique keys
in ascending UTF-8 order, exact signed or unsigned integers, finite
binary64 real values and a canonical round trip. Limit `StoredValue` to
96 child edges from its root at depth zero. Apply the stricter semantic
limits separately. Use Protobuf for durable unified state, journals,
mappings and stored receipts. Reject mixed manifests, incompatible
encodings and unknown fields. Historical packages retain their original
manifest, index and record codecs.

## Fixed-width binary table index (`index-v1`)

A future repository profile must explicitly select `index-v1` before
using it. Preserve one `<table>.dump` and one `<table>.index.bin` per
table. Choose the codec through the registered repository profile for the manifest edition. Never reinterpret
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

Table records use explicit Protobuf fields, named messages and closed `oneof` variants. Reject unknown fields and noncanonical records. The table below identifies the structured payloads. A release reader selects the precise wire schema for its registered profile.

| Table | Structured payloads |
| --- | --- |
| `exports` | Required `declaration: CExportDeclaration`. |
| `functions` | Unified records store the versioned canonical text and exact function identities. The foreign declaration is represented in the canonical text. |
| `contracts` | Optional `state_signature: StateSignature` and ordered `review_records: repeated ContractReview`. A state role shape selects a view or an exact structure implementation. |
| `contract_rules` | Optional `predicate: RulePredicate`. Its `oneof` selects a Boolean, expression, state predicate, process case, or conversion check. A state predicate selects a Boolean, signed integer, field observation, negation, or binary expression. |
| `structures` | Required `canonical_declaration: StructureDeclaration`, with named fields, parents, copy policy, and optional contract, cleanup, resource, and variants. |
| `structure_types` | An exact `type_hash` and its pinned `layout_hash`. The declaration supplies logical members. |
| `structure_layouts` | Required `target_abi_profile: TargetAbiProfile` and `layout_descriptor: LayoutDescriptor`, with byte offsets, sizes, alignment, padding, and stride. |
| `constants` | Required `canonical_declaration: ConstantDeclaration` with a literal or enumeration arm. |

`ExportRecord` has the composite primary key `(version_hash, interface_hash)`.
Its required fields are `1 version_hash: string`, `2 interface_hash: string`,
and `3 declaration: CExportDeclaration`. The hashes reference `VERSIONS` and
`INTERFACES`. The declaration has required `1 abi: string` and
`2 symbol: string`, with optional `3 signature: CSignatureDeclaration`.
The [source schema](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/build/library/proto/spg.proto) records the baseline field numbers and message types. Apply the explicit format changes in this ADR when adopting this format.
Reject unsupported profile and edition combinations before reading
any tables. The MCP inspector exposes decoded logical values for unified bodies and version selections.

### Constant records

The typed Protobuf representation stores one declaration
arm per row. Scalar type identifiers use stable numbers, and integer
literal values use Protobuf integer encodings.

| Message | Protobuf fields |
| --- | --- |
| `ConstantRecord` | `2 constant_hash: string`, `3 name: string`, and `5 canonical_declaration: ConstantDeclaration` are required logically. Fields 1 and 4 and the name `key` are reserved. |
| `ConstantDeclaration` | Required oneof with `1 literal: ConstantLiteral` or `2 enumeration: ConstantEnum`. |
| `ConstantLiteral` | `1 type: ConstantScalar` is required. The value oneof contains `2 bool_value: bool` for `Bool`, `3 signed_value: sint64` for signed integers, or `4 unsigned_value: uint64` for unsigned integers. An explicit zero or false still selects an arm. |
| `ConstantEnum` | `1 copy_forbidden: bool`, where omitted or false means `copyable` and true means `forbidden`. `2 variants: repeated ConstantVariant` preserves declaration order and must contain at least one entry. |
| `ConstantVariant` | Required `1 name: string` and packed `2 payload: repeated ConstantScalar`. An empty payload denotes a unit variant. |

Scalar type IDs are `BOOL=1`, `I8=2`, `I16=3`, `I32=4`, `I64=5`,
`U8=6`, `U16=7`, `U32=8`, and `U64=9`. Type ID 0 is
`CONSTANT_SCALAR_UNSPECIFIED`. A declaration must use an assigned
nonzero ID. Decode to the canonical logical row before
validating the declaration and checking the record Content Hash.
Reject a missing value arm, a value arm incompatible with the scalar type,
or a numeric value outside its declared type. The textual digest encoding
remains 64 lowercase hexadecimal digits.


### UTF-8 constant encoding

In a future repository profile, extend the typed constant record with
`ConstantScalar.UTF8 = 10` and the literal value oneof arm
`5 utf8_value: string` in `ConstantLiteral`. A UTF-8 literal uses type
`UTF8` and a present `utf8_value`, including for empty text. The UTF-8
identifier is valid for this literal arm. Enum payload types retain
their existing scalar set. All existing field numbers, hash encodings,
and framing rules carry forward. The logical row and its hashes stay
independent of the wire representation.

Assign the new repository profile before enabling the writer. Existing profiles, including v14 and
v15, retain their current meanings and accepted scalar sets. A reader selects the schema from the
repository profile and validates text and literal-arm agreement before
admitting the logical row. This decision does not register an adopting profile. Current writers
continue to use their existing profiles.

### Fixed scalar array records

Candidate increment under [ADR-021](021-structures-and-data-layout.md).

Persist the new member as Protobuf `MemberType.fixed_array` oneof tag
6, whose `FixedScalarArray` message has `optional string element = 1`
and `optional uint64 length = 2`. Both fields must be present.
Existing oneof tags 1–5 and their encodings are unchanged. Non-array
records keep their canonical bytes and hash preimages.

### Verification run records

In an adopting repository profile, add the optional message
`VerificationRunRecord.certificate = 8`, with `string format = 1` and
`bytes payload = 2` inside the certificate message. Use optional string
fields 9, 10 and 11 for `certificate_size_bytes`, `solver_cpu_ns` and
`certificate_cpu_ns`, respectively. Field 6 remains reserved. Existing runs require no backfill. [ADR-029](029-caller-scoped-verification-obligations.md) governs run admission, certificate selection and reuse.

### Static variable records

The Protobuf row contains exactly `name`, `struct_impl_hash` and `canonical_initializer`. The physical dump and index use the canonical JSON string `[package,name,ContentHash]` as the record key to retain revisions. Verify the key, decoded row and frame/index digest on read. The revision suffix belongs to the physical key and does not enter the logical hash preimage. [ADR-062](062-package-private-static-variables.md) specifies the logical row and revision identity.

### Syscall boundary rule records

The Protobuf `RulePredicate.syscall_boundary` message contains the exact `implementation_hash`, ABI and kernel provenance, and the syscall entry. Admit it as a function contract rule under [ADR-059](059-linux-syscall-result-domains.md). The contract and provenance policy come from that decision.

### Scheduling effect rule records

Use Protobuf oneof arm `RulePredicate.scheduling_effects = 7`. Its `SchedulingEffectBound` message has one required logical member, `optional uint32 allowed_mask = 1`. The oneof arm and field presence distinguish an explicit zero bound from malformed data or absence of the rule. [ADR-070](070-scheduling-effect-contracts.md) defines the rule semantics and native catalog evidence.

### Proposed contract composition records

This schema requires an adopting profile under [ADR-085](085-function-contract-composition.md). `StateSignature` and `ContractReview` retain their existing wire definitions.

```protobuf
message ContractRecord {
  reserved 1, 4, 5, 9;
  reserved "key", "profile", "typed_signature";
  optional string contract_hash = 2;
  optional string contract_kind = 3;
  StateSignature state_signature = 6;
  repeated string user_request_texts = 7;
  repeated ContractReview review_records = 8;
  ContractComposition composition = 10;
}

message ContractComposition {
  oneof expression {
    string ref = 1;
    ContractOperands all_of = 2;
    ContractOperands any_of = 3;
  }
}

message ContractOperands {
  repeated ContractComposition items = 1;
}
```

## Historical release reader notes

A supported release uses its registered codec. Older C imports use the schema below. Unified foreign functions use canonical text and an exact import declaration.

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

## Alternatives and consequences

A shared dump can reduce file count, at the cost of tracking the table or record kind for each lookup. Per-table files allow independent reads and index rebuilds and increase the number of files in a package.

Fixed-width entries remove hex and decimal parsing and permit direct byte
addressing. They do not prevent an insertion near the start of the dump
from changing many frame offsets. Keep the one-index design and measure
the consequences on representative Git histories before considering
additional partitioning. [RT-27 storage requirements](../../research/toolchain-and-collaboration/RT-27/RT-27-SPG-REPOSITORY-STORAGE-FORMAT-REQUIREMENTS.md)

## Validation before claiming support

- Round-trip a package with several tables, including an empty table. Verify that each index resolves only records in its companion file and that rebuilding it yields the same entries.
- Reject a missing manifest or an invalid or unsupported manifest language version. Reject offsets outside the file, malformed frames, and record hash mismatches.
- Round-trip the two-field unified manifest. Reject field 1 even when its value matches the edition. Reject field 1 in the selected version record too. Rebuild the edition input from the package manifest and verify that an unchanged selection reproduces the same VersionHash.
- Exercise format compatibility only for supported releases. Reject unsupported input in full-package load, graph load, indexed lookup and rebuild.
- For `index-v1` compare two independent encoders on zero, one and a million entries. Check the empty index bytes `4c 4c 49 58 01 00 00 00 00 00 00 00 00 00 00 00`, reversed input order, nonmonotone offsets and a frame beyond 4 GiB. Exercise each malformed case above, including a count that would overflow the file-size computation.
- Verify cache hits perform no frame I/O. Compare sequential and parallel lookup results. Measure cold and warm lookup, rebuild time, peak memory and Git pack deltas for insertions and deletions under fixed workloads. Verify migration from each supported source and restoration without a cache.

## Package format validation

### Implementation checks

Verify byte-identical export under a fixed profile, clean-checkout reconstruction, index rebuild and corruption rejection, cache hits without payload reads, and independent reads of multiple record ranges in one data file. Check canonical encoding across the supported Toolchain implementations and measure the resulting format on representative SPG workloads. [RT-27 storage requirements](../../research/toolchain-and-collaboration/RT-27/RT-27-SPG-REPOSITORY-STORAGE-FORMAT-REQUIREMENTS.md)
