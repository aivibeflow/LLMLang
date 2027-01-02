# ADR-024 — Package repository format, Protobuf records and indexes

- **Status** — Accepted design. Candidate and proposed encodings have their own adoption gates.
- **Source decisions** — [ADR-024](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/024-package-directory-and-protobuf-dumps.md) · [ADR-030](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/030-per-table-package-dumps.md)
- **Record rules consolidated from** — [ADR-021](https://github.com/aivibeflow/VeriLang/blob/059d3552c6df126347f746d6c17369dfb361c99a/draft/adr/021-structures-and-data-layout.md) · [ADR-029](https://github.com/aivibeflow/VeriLang/blob/059d3552c6df126347f746d6c17369dfb361c99a/draft/adr/029-caller-scoped-verification-obligations.md) · [ADR-062](https://github.com/aivibeflow/VeriLang/blob/059d3552c6df126347f746d6c17369dfb361c99a/draft/adr/062-package-private-static-variables.md) · [ADR-066](https://github.com/aivibeflow/VeriLang/blob/059d3552c6df126347f746d6c17369dfb361c99a/draft/adr/066-closed-enums.md) · [ADR-070](https://github.com/aivibeflow/VeriLang/blob/059d3552c6df126347f746d6c17369dfb361c99a/draft/adr/070-scheduling-effect-contracts.md) · [ADR-085](https://github.com/aivibeflow/VeriLang/blob/059d3552c6df126347f746d6c17369dfb361c99a/draft/adr/085-function-contract-composition.md)
- **Scope** — The package directory and physical encoding of manifests, table dumps, and indexes.

This ADR owns the package directory, on-disk manifests, record framing, indexes and table wire encodings. [ADR-014](014-git-semantic-merge.md) describes Git authority and semantic merge. Semantic record identities and logical relations retain their definitions in the linked decisions. Apply the [release migration policy](079-release-only-package-migration.md) when admitting historical formats.

## Package records and deterministic export

Each package is a directory. Records are explicitly framed Protobuf messages with independently readable and decompressible LZ4 payloads. A companion index locates a frame by Content Hash; on a cache miss, verify bounds, decode it and check the logical hash. Rebuild an index only from verified records, and fail import explicitly if data or pinned dependencies cannot be verified. Export is byte-identical for the same logical package and profile. File locations, offsets and compressed bytes do not determine SPG identities.

The unified format uses the Protobuf index. A future repository profile must explicitly adopt the fixed-width alternative below.

## Table files and loading

1. **Use one dump and one index per table in each package.** Each table declared by the selected dump profile has its own table-specific data file and separate index file, including an empty pair for a table with no rows. Each data file contains only that table's framed Protobuf records. The profile defines stable file names and record order. Record framing and independent compression follow the frame and record requirements above.
2. **Store the exact LLMLang language version in a separate package manifest file.** The package has one manifest with a required `language_version` field. The loader validates it and the component registry digest before loading table records under the current language definition. Reject a missing, invalid, or unsupported version. Table indexes use the package-wide version from the manifest. The physical index and Protobuf encoding remain governed by the repository profile.
3. **Index records by Content Hash and byte offset.** Each entry maps the record's Content Hash to its zero-based byte offset from the beginning of that table's data file. The offset points to the start of the record frame. The table file is determined by the index's companion file, and the compressed length is read from the frame header. A validated cache can be checked by hash before opening the data file. On a cache miss, validate the offset and frame bounds, decode the record, and verify its Content Hash. A frame scan must reproduce the index from the verified records and the profile selected from the package manifest.

## Unified storage format

Validate exactly one `manifest.pb` before reading any tables. Require a supported edition and its recognized registry digest. Reject unknown fields. The manifest selects the registered encoding. A decoding failure ends the load.

| File | Encoding |
| --- | --- |
| `manifest.pb` | Protobuf package manifest. Required strings are `language_version` (2) and `language_component_registry_digest` (3). Reserve field 1 and the name `profile`. |
| `<table>.dump` | Independently framed and compressed Protobuf records in primary-key order. An empty dump contains only the header. The raw record limit is 1 MiB. |
| `<table>.index.dump` | Protobuf index with strictly increasing 32-byte record hashes and their unsigned 64-bit frame offsets. An empty table has a zero-byte index. |
| `package.pb` | Protobuf server descriptor with package name and selection, including optional label and entry-point metadata. Validate it against the admitted tables. |

Use typed Protobuf messages for structured values. MCP and diagnostic reports can render the decoded values.

`StoredValue` represents a typed scalar or a container with ordered children. Only object children have keys. Require unique keys in ascending UTF-8 order, exact signed and unsigned integers, finite binary64 values and canonical round trips. Limit the representation to 96 edges from the root and enforce narrower semantic limits at admission.

Use Protobuf for durable state, journals, mappings and receipts. Reject mixed manifests and incompatible encodings. Read an admitted historical release using its original codec.

## Fixed-width binary table index (`index-v1`)

An adopting repository profile may select a fixed-width index to support binary lookup and parallel range reads without materializing the full index. Its companion dump and index must validate as one immutable generation. Re-encoding the index preserves logical records and semantic identities.

See the [candidate byte format](../spec/unified-spg-profile.md#candidate-fixed-width-table-index-index-v1).

## Record encoding

See the [unified codec](../spec/unified-spg-profile.md#5-codec) for table schemas, framing, and admission checks.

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
- Round-trip the two-field unified manifest. Reject field 1 even when its value matches the edition. Validate the recognized component registry before opening tables.
- Exercise format compatibility only for supported releases. Reject unsupported input in full-package load, graph load, indexed lookup and rebuild.
- For `index-v1` compare two independent encoders on zero, one and a million entries. Check the empty index bytes `4c 4c 49 58 01 00 00 00 00 00 00 00 00 00 00 00`, reversed input order, nonmonotone offsets and a frame beyond 4 GiB. Exercise each malformed case above, including a count that would overflow the file-size computation.
- Verify cache hits perform no frame I/O. Compare sequential and parallel lookup results. Measure cold and warm lookup, rebuild time, peak memory and Git pack deltas for insertions and deletions under fixed workloads. Verify migration from each supported source and restoration without a cache.

## Package format validation

### Implementation checks

Verify byte-identical export under a fixed profile, clean-checkout reconstruction, index rebuild and corruption rejection, cache hits without payload reads, and independent reads of multiple record ranges in one data file. Check canonical encoding across the supported Toolchain implementations and measure the resulting format on representative SPG workloads. [RT-27 storage requirements](../../research/toolchain-and-collaboration/RT-27/RT-27-SPG-REPOSITORY-STORAGE-FORMAT-REQUIREMENTS.md)
