# Independent range reads for deployed SPG packages and a fixed-width index

[PLAN §4.2](../../../PLAN.md#42-git-representation-and-repository-model) asks whether repository profile migrations can preserve exact records and allow independent reads. [ADR-024](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/024-package-directory-and-protobuf-dumps.md) and [ADR-030](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/030-per-table-package-dumps.md) define the current dumps and the prospective `index-v1` format. This study compares deployed v15–v17 packages with a sidecar experiment using that fixed-width design. A record or graph difference after a deterministic export of the same input, or an accepted index that points to a different frame, falsifies the relevant preservation claim. Native restart and lineage decisions are outside the index encoding experiment.

## Scope and exact wire boundaries

| Repository profile | Fixture and version | Selected record schema and directory layout |
| --- | --- | --- |
| v15 | Checked-in `builtin`, edition `2.5.8.1.1` | 15 per-table dump/index pairs. Functions use the baseline `FunctionRecord`, with source in field 4 and a legacy foreign declaration in field 9 where applicable. |
| v16 | Exact-layout package authored through the server's constructor test, edition `2.5.9.1.1` | 15 pairs. The structure, structure type, layout and structure-binding tables select their corresponding `Exact…Record` messages. |
| v17 | Checked-in `darwin_io`, edition `2.5.8.1.1` | 16 pairs, including `ImportRecord` with `import_hash` at field 1 and provider at field 2. `FunctionRecordV17` uses field 4 for a closed source/foreign choice. |

The manifest selects the package and language profiles before a table is decoded. The [pinned Protobuf schema](../../../draft/build/library/proto/spg.proto) supplies the numbered fields, wire types and variants. Each table dump starts with the eight-byte marker `LLSPG\x0b\r\n`. Every frame contains two little-endian u32 lengths (compressed and original), a 32-byte SHA-256 Content Hash, then an independently compressed LZ4 block. There is no cross-record compression context. The logical hash is SHA-256 of the domain bytes `llmlang-spg-content/v1\0` followed by canonical UTF-8 JSON containing the primary-key string and the logical row. Object keys are sorted, arrays retain order and whitespace is omitted. This separates the semantic record from the Protobuf wire and the index bytes.

The deployed compact canonical JSON index maps each lowercase hex Content Hash to its unsigned byte offset at the beginning of the frame. It ends with LF. The experimental binary index instead starts with ASCII `LLIX`, u32 version 1 and u64 entry count, in a 16-byte little-endian header. A sorted entry contains 32 hash bytes and a u64 byte offset. The count fixes the total length to 16 plus 40 bytes per entry. Hashes and offsets must be unique. Offsets may be nonmonotone in hash order, since the dump follows primary-key order. An isolated lookup can use binary search after validating this immutable generation. Full validation must also compare all candidate entries against verified frame starts and contents.

```mermaid
flowchart LR
  M["Manifest selects the exact repository and language profile"] --> P["Deployed Rust package and graph readers"]
  M --> D["Independent LZ4 and Protobuf frame decoder"]
  D --> H["Recompute content hash from logical row"]
  P --> H
  H --> J["Compare frame map to canonical JSON index"]
  H --> B["Construct and verify candidate fixed-width sidecar"]
  B --> S["Parallel positional reads from validated generation"]
  S --> H
```

The Rust harness uses the real writers, full and indexed readers and graph cache. The independent Python route reads byte positions directly, decodes LZ4 through the system library and uses a generated descriptor with the Python Protobuf runtime. It checks deterministic reserialization and ProtoJSON relation for each frame. Logical-row and key inputs come from the deployed Rust reader. The independently computed hash therefore checks exact logical applicability and canonical hashing on those inputs. This experiment does not independently derive every structured logical column from raw Protobuf without using the schema and Rust output.

## Verification outcomes

| Deployed profile | Frames verified and individually read | Tables | Nonempty tables read from an exact entry cache with the dump absent | Nonempty tables reconstructed from the graph cache with the dump absent |
| --- | ---: | ---: | ---: | ---: |
| v15 | 123 | 15 | 9 | 9 |
| v16 | 17 | 15 | 14 | 10 |
| v17 | 89 | 16 | 10 | 10 |

All 229 frames preserve canonical bytes, hash, logical order and exact package membership through the round trip. Source and re-exported manifests and indexes match. Every table's deleted JSON index is rebuilt byte for byte. The previous-graph route preserves graph object identities and outgoing edge counts. In v16 the graph route deliberately rereads the structure, structure type, layout, and structure-binding tables even with a matching graph cache. When those dumps are absent, it fails closed. The individual record cache can supply exact entries for those tables, so the two read paths have distinct guarantees. Across two fresh runs the selected v15 and v17 package ledgers agree. The newly published v16 fixture differs only in its `verification_runs` table identity. Each export compares against its own fixed input and retains that exact run metadata.

Two independent encoders produce identical bytes for index counts zero, one and one million. The one-million-entry index takes 40,000,016 bytes, and the sampled first, middle, last and missing searches take at most 20 entry probes. A sparse synthetic companion file supplies a literal LZ4 frame at offset 4,294,967,313. A direct range lookup at that position succeeds. The sparse control tests offset width and bounds, without claiming full validation of the intervening hole as a valid dump. Twelve candidate-index controls reject bad magic and version, overflow, wrong length, duplicate or unsorted entries, and frame binding mismatches. All three deployed profiles reject requests with an unsupported language version through full, graph, rebuild and indexed readers. The fixed-width sidecars remain research artifacts and are never selected by a deployed profile.

## Local lookup cost

The measurements use a generated index with the same key/offset relation in both representations, at 64, 4,096 and 65,536 entries. They compare opening and reparsing JSON for every request, looking up an already materialized dictionary, and performing positional reads over a previously validated binary index. Each group has seven shuffled 32-lookup batches, including four misses per batch. Seed 30103 controls order. This is warm local CPython lookup on a shared host, with no frame decoding or Git pack cost in the measured interval. The JSON baseline models repeated materialization. It is not a timing measurement of the Rust application.

![Median lookup time and observed range for three index lookup routes and sizes](REPOSITORY-RANGE-01/timing.svg)

At 65,536 entries the JSON index uses 4,888,105 bytes and the fixed-width index 2,621,456 bytes. Median lookup time in the repeated parse route is 32,655.61 µs. Preloaded JSON has median 14.43 µs and a wide observed range of 0.52–24.41 µs. The positional route has median 20.68 µs, with range 14.44–33.94 µs. The tracked Python allocation peak during the lookup batch is 17,450,317 bytes for repeated JSON parsing and 1,898 bytes for positional lookup. The preloaded route's 441 bytes excludes the resident dictionary. The positional route avoids materializing the index. Cached JSON offers very low lookup overhead when the index is already admitted and resident. A fair native comparison needs cold and warm controlled workloads, an exact cache lifecycle, and Git delta measurements over insertions and deletions.

The results support evaluating the sidecar for large indexes under a new registered profile, after validation of a complete migration and publication protocol. Existing readers use their manifest-selected JSON format. Switching formats must preserve validated record identity and exact source lineage separately from encoding. No change to the current format or production profile selection follows from these data.

## Reproduce

Use rustc and Cargo 1.85.1, CPython 3.12.14, Python Protobuf 6.31.1, `libprotoc` 36.2 from the pinned Rust dependency, liblz4 1.10.0 and Matplotlib 3.10.8. Set up the normal server with Boogie and Z3. The [evidence](REPOSITORY-RANGE-01/evidence.json) pins the revision, server, probe, wire schema and outcomes. The [timings](REPOSITORY-RANGE-01/timing.json) retain individual samples and allocation observations.

```sh
fixture=research/toolchain-and-collaboration/RT-27/REPOSITORY-RANGE-01
cargo build --locked --manifest-path draft/build/server/Cargo.toml
deps=draft/build/server/target/debug/deps
rustc --edition=2021 "$fixture/native.rs" --extern "llmlang_spg=$SPG_RLIB" \
  --extern "serde_json=$SERDE_JSON_RLIB" -L "dependency=$deps" -o /tmp/spg-range-native
PYTHONHASHSEED=1 LC_ALL=C python3 -B "$fixture/run.py" --native /tmp/spg-range-native \
  --server "$LLMLANG_SERVER" --protoc "$PROTOC" > /tmp/spg-range.json
PYTHONHASHSEED=37 LC_ALL=C python3 -B "$fixture/measure.py" > /tmp/spg-range-timing.json
MPLCONFIGDIR=/tmp/llmlang-repository-plot python3 -B "$fixture/chart.py" \
  "$fixture/timing.json" /tmp/spg-range-timing.svg
cmp "$fixture/timing.svg" /tmp/spg-range-timing.svg
```

Select `SPG_RLIB` and `SERDE_JSON_RLIB` from the dependency output directory of the same locked server build. Compare all semantic tables, graph counts and range checks across replays. Reauthoring the v16 source can create a fresh proof-history timestamp. Check deterministic export against the exact input archive in each replay. Relative timing comparisons apply only to the measured methodology. The broader [Git storage study](RT-27-SPG-REPOSITORY-STORAGE-FORMAT-REQUIREMENTS.md) tracks transport and lineage separately.
