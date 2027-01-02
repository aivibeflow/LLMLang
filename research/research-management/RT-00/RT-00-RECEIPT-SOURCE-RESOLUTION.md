# RT-00 — Resolving receipt aliases and historical source identities

[PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules) asks whether the sources cited by research claims support their exact scope. The [earlier receipt screen](RT-00-BRANCH-RECEIPT-PROVENANCE.md) checks ordinary paths and same-named files. This follow-up compares source digests across every indexed file regardless of basename. It checks whether ambiguous fields can be traced to their producer and distinguishes historical reference changes from genuine errors in a new replay.

## Method

The branch is pinned at `6361ff9c47719d6feb24b5839236895a4e2dd55b`. The checker reuses the earlier flat receipt-field parser and supported source file kinds. It indexes candidate paths by exact archive SHA-256. Exact bytes in multiple files, or at a path with no demonstrated connection to the producer, give leads for investigation. This matters for a source file with the same contents in two study directories, an input named by its role, or an archived receipt with a different revision.

~~~mermaid
flowchart LR
    R["Read flat source declarations from exact receipts"] --> D["Compare path and digest with pinned archive"]
    D --> M["Verify ordinary path or explicit historical pin"]
    D --> C["Find equal bytes at any supported source path"]
    C --> A["Find the producer statement or retain a candidate"]
    M --> E["Record evidence disposition"]
    A --> E
~~~

The independently checked alias cohort has six fields in three reports. The records show the exact runner line that constructs each path and the line that reads that source. The contract-CNL runner binds separate original and differential runners. The BAML and Guidance runs bind their own runners and the shared scalar proof control. Three further direct-path discrepancies belong to the [archived quality protocol study](RT-00-EVIDENCE-PROTOCOL-AND-AUTHORITY-2026-11-25.md). Its explicit historical pin supplies byte-identical copies of the architecture authority record, quality protocol and report template. Replaying the archived protocol checker still produces its original receipt.

| Disposition at branch pin | Number of digest fields |
| --- | ---: |
| Verified ordinary path and bytes | 960 |
| Verified at explicit historical revision | 3 |
| Verified alias from exact producer code | 6 |
| One matching content candidate without producer binding | 203 |
| Multiple candidate paths without producer binding | 1 |
| No content candidate in the indexed source set | 163 |
| **All recognized fields in 747 receipts** | **1,336** |

The broader lookup reduces the work needed to follow aliases across separate study directories. It cannot establish which of multiple paths was read, whether an unindexed field identifies generated or external inputs, or which claims are supported by the underlying experiments. The six source checks establish scoped field meanings without refreshing the original execution evidence.

The [all-file-type follow-up](RT-00-RECEIPT-ALL-FILE-TYPES.md) revisits these 376 flagged fields. It recovers exact paths outside the suffix filter and separately checks self-source fields, generated inputs and external bytes.

## LLVM provenance correction

The original [LLVM floating-point flag replay](../../compiler-and-translation/RT-13/RT-13-LLVM-FP-FLAGS-2026-11-25.md) used `run.py` for its imported binary64 reference and omitted the primary driver. These two roles need separate identities. The corrected receipt binds both drivers, the C host and LLVM IR under repository-relative paths. Two real replays at Python hash seeds 37 and 91 produced identical corrected receipts. Each evaluates 6,859 binary64 triples under each of two LLVM 19.1.7 pipelines. The versions, input digest, optimized IR excerpts, differing counts, witnesses and raw native result digests agree exactly with the archived receipt. The [validator](RECEIPT-SOURCE-RESOLUTION-01/check.py) independently checks the unchanged observations and all four new path-bound digests. An outcome change or a mismatch at a qualified path would falsify that conclusion.

## Reproduce

Use Git 2.56.1 and CPython 3.12.14. The [machine-readable triage](RECEIPT-SOURCE-RESOLUTION-01/evidence.json) records every field needing the second pass. Run the LLVM study's command to reproduce the native outputs on a Linux x86-64 FMA host. The audit compares exact archive bytes and categorical observations. The diagram was checked against the script. Hosted rendering was not tested.

~~~sh
fixture=research/research-management/RT-00/RECEIPT-SOURCE-RESOLUTION-01
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" > receipt-resolution.json
cmp "$fixture/evidence.json" receipt-resolution.json
~~~
