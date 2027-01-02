# RT-05 mixed SPG and evidence archive

- **Scope** — [PLAN §1.1](../../../PLAN.md#11-semantic-program-graph-and-program-representation), [LL-006](../../../PLAN.md#9133-ll-006--decide-artifact-granularity-for-the-initial-spgstore).
- **Baseline** — `9176a0144c43833b77511af6c1c71bdcea6d6797`.
- **Status** — Completed for the mixed scalar fixture, with the production archive decision open.
- **Accepted constraints** — [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md), [ADR-027](../../../draft/adr/027-scalar-spg-relational-projection.md), [ADR-028](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/028-structure-relational-projection.md), [ADR-030](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/030-per-table-package-dumps.md) and [ADR-069](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/069-package-verification-run-history.md).

## Question and design

Do the byte-reuse benefits of [callable-level storage](RT-05-SPG-OBJECT-GRANULARITY-2026-11-24.md) survive when tests, models and proof-role evidence accompany the executable graph? Can a layout share those bytes without reusing a receipt for a different implementation or test? The prior [integrated replay](RT-05-INTEGRATED-IDENTITY-REPLAY.md) compared each boundary in a separate fixture. This study exports them together and measures three physical partitions of the exact same records.

The fixture uses the existing scalar compiler, closed graph serializer, graph loader and typed admission checker. A graph value retains its native identity. The mixed interchange container uses candidate version `rt05-mixed-artifact-v1`. It defines a finite observation receipt at the proof role. This receipt can be independently checked by enumeration, with no theorem over other inputs and no trusted issuer assertion.

| Record | Fields and key | Checked constraints |
| --- | --- | --- |
| Container root | Schema string, layout string, either a map of row slots to records or a sorted array of exact block hashes. Root key is the SHA-256 of the compact canonical JSON bytes. | Supported schema and layout. Referenced blocks must exist and their exact bytes must rehash and re-encode. A slot cannot be duplicated across blocks. |
| Graph header | Graph exporter envelope and checksum with the values stored separately. Slot `graph/header`. | Add the stored value rows in digest order, check the native checksum, reconstruct the graph, use typed admission and export again with exact byte equality. |
| Graph value | Native digest, kind, payload and ordered dependency records. Slot `graph/<digest>`. | Retain exporter schema and exact call, operation, interface, contract, type and binding identities. The wrapper kind and address agree with the native row. |
| Test | Exact operation address and ordered integer argument list. Slot `test/<operation-slot>`. | Check the exact selected operation and regenerate the complete test observations. |
| Model | Result scalar kind, integer offset and profile string. Slot `model/<operation-slot>`. | Integer models return argument plus offset. Boolean models return argument equals zero. Both require one `observed` event. The two accepted fixture model versions share these semantics. |
| Proof-role receipt | Exact implementation and binding addresses, test/model SHA-256 digests, checker profile and observed argument/result/trace pairs. Slot `proof/<operation-slot>`. | Check every recorded address against the current selection and exact test and model bytes. Compare the executed result type, result and trace with the independent finite model and recorded observations. |

The layouts use a single whole block, one block per kind, or one block per row, plus a manifest when split. The experiment uses flat manifests. Its byte count includes those manifests and excludes disk framing, file metadata, compression, indexing and garbage collection.

```mermaid
flowchart LR
  S["Scalar declarations and selected binding"] --> G["Exact typed graph export"]
  G --> P["Whole, by-kind or by-record archive"]
  M["Separate test, model and receipt rows"] --> P
  P --> I["Check physical hashes and admit typed graph"]
  I --> E["Execute exact graph on each fixture input"]
  M --> A["Independent arithmetic and trace expectation"]
  E --> C["Check observations and exact receipt scope"]
  A --> C
```

The storage layout must preserve all logical rows and bindings. The evaluator receives integer arguments only. The type edit changes the result from an integer addition to a Boolean equality and reaches the already available Boolean type by reference. The contract edit adds a permitted empty trace while keeping the old computation. The body edit changes one offset, the interface edit changes an observed export, and the parameter-only rename preserves normalized semantics. Test, model-profile and checker edits exercise evidence-only invalidation. Each edit starts from the same baseline.

## Results

Across 27 graph/edit combinations and three layouts, all 81 archives reconstructed the exact logical rows. Rechecking every receipt compared 6,570 typed value-and-trace observations against the independent oracle. The 2,187 receipt checks are repeated across layouts and do not represent unique proofs.

| 64 callable fixture | Whole, bytes | By kind, bytes | By record, bytes |
| --- | ---: | ---: | ---: |
| Baseline archive total | 213,702 | 214,386 | 244,444 |
| Baseline physical objects, count | 1 | 11 | 453 |
| Normalize parameter rename, new bytes | 0 | 0 | 0 |
| Interface edit, new bytes | 213,703 | 207,736 | 50,990 |
| Contract edit, new bytes | 214,061 | 162,612 | 50,701 |
| Result type change, new bytes | 213,713 | 213,616 | 51,091 |
| Body edit, new bytes | 213,702 | 125,174 | 49,697 |
| Test input extension, new bytes | 213,727 | 39,567 | 30,980 |
| Model profile edit, new bytes | 213,712 | 36,663 | 30,919 |
| Checker-only edit, new bytes | 213,702 | 30,783 | 30,818 |

![Horizontal bars comparing logical bytes written for seven edits in three layouts at 64 callables](MIXED-ARTIFACT-ARCHIVE-01/archive-edits.svg)

The chart compares new addresses relative to the same baseline, in KiB. The by-record layout writes fewer new bytes on most edits and stores 453 objects instead of 11. The checker-only edit costs slightly more with per-record storage than by-kind storage because the flat manifest is large. The test-only change preserves the graph's semantic root while requiring a different test and receipt. Changes in any graph role that is in the pinned implementation's dependencies propagate to the addressed implementation. Byte reuse and evidence applicability therefore need distinct checks.

All five rehashed semantic controls failed: stale receipt, wrong artifact kind, absent receipt, changed recorded observation and unrecognized checker. The missing-block and replaced-block controls also failed. These are exact finite observations over three or four integer arguments per callable, not whole-domain conformance evidence. [Raw outcomes](MIXED-ARTIFACT-ARCHIVE-01/evidence.json)

## Recommendation and limits

For immutable, callable-centric SPG archives with localized edits, compare per-record storage with a partitioned index before adopting by-kind or whole-snapshot storage. A by-kind layout remains a plausible option for high object-count overhead or workloads dominated by evidence-only changes. Use separate exact inputs for evidence admission. An end-to-end native storage measurement on compressed or indexed layouts could reverse the observed logical-byte ordering. The current comparison supplies no storage latency, I/O or cache throughput estimates.

This is an executable candidate interchange for a closed scalar grammar and mixed artifact roles. Repo export/import uses the existing prototype wire format, not the production Protobuf dump profile. Recursive groups, foreign resources, arbitrary proof certificates, independently authored source trees and tooling integration still need separate validation. The earlier [recursive groups](RT-05-RECURSIVE-REPRESENTATION-BOUNDARIES-2026-11-25.md) and [evidence layout](RT-05-VERIFICATION-EVIDENCE-GRANULARITY-2026-11-25.md) studies cover relevant but different cases. No draft change is proposed.

## Reproduce and review

The [runner](MIXED-ARTIFACT-ARCHIVE-01/run.py) pins the shared graph sources and uses CPython 3.12.14 on Linux x86-64. There is no random workload. Hash seeds 1 and 37 must agree. The [chart script](MIXED-ARTIFACT-ARCHIVE-01/plot.py) uses Matplotlib 3.10.8.

```sh
fixture=research/semantic-representation/RT-05/MIXED-ARTIFACT-ARCHIVE-01
out=$(mktemp -d "$PWD/.rt05-mixed.XXXXXX")
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
MPLCONFIGDIR="$out" python3 -B "$fixture/plot.py" "$out/archive-edits.svg"
```

Q1–Q3 pass for the pinned candidate objects and execution scope. Q4 passes for the independent finite arithmetic/trace comparison and seven targeted negative controls. Both execution paths share the fixture inputs and slot selection, with separate body interpreter and oracle code. Q5 passes with archive policy and production integration left open. The SVG is generated from the data. Mermaid syntax was inspected in source form.
