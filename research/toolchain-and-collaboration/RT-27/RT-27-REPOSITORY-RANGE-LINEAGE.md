# RT-27 version selections and Git ancestry through repository range reads

- **Registry study:** `repository-index-round-trip`, criterion c3.
- **Experiment:** REPOSITORY-RANGE-LINEAGE-01.
- **Baseline:** `e21fd5b8690515908a767a659b11231f942bf879`.
- **Decision status:** Research under [ADR-024](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/024-package-directory-and-protobuf-dumps.md) and [ADR-030](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/030-per-table-package-dumps.md).

The [earlier range-read experiment](RT-27-REPOSITORY-RANGE-READS.md)
checks exact indexed reconstruction within several deployed profiles.
This experiment asks whether selected predecessor and successor
versions remain distinguishable through a real export and fresh
checkout, and which part of that check needs Git ancestry separately
from indexed record content.

## Preregistered controls

| Criterion | Scope and falsifier |
| --- | --- |
| L1 · Ordinary versioned selections | Publish three normal Toolchain snapshots of one nullary scalar provider. Version 1 returns 41, version 2 explicitly rebinds to a provider returning 42, and version 3 retains that exact provider while advancing the version label. A wrong binding, source or snapshot identity falsifies the row. |
| L2 · Two range routes | Reconstruct the packages from their exact Git commits and re-export through the archived deployed reader and writer. Compare all decoded frames with deployed JSON indexes and the independent fixed-width sidecars. Read the selected versions, bindings and implementations with exactly matched row identities. An omitted, changed or stale selected record falsifies the row. |
| L3 · Ancestry and same-content control | Prepare an alternative Git commit with the exact version 2 tree and a different predecessor. Equality checks and both range routes should accept the same content. A guard based on the pinned actual predecessor must reject the alternative and accept the original. A false decline of the original or false acceptance of substituted ancestry falsifies the guard. |

The experiment depends on active package selections and exact checked
Git commits. Shared names and equal tree contents supply structural
comparisons. Private file corruption, remote authority, semantic merging
and production sidecar adoption stay outside the present experiment.

## Results and evidence

| Check | Observed result | Independent check |
| --- | --- | --- |
| L1 · Exact selection | All three snapshots publish and reimport with their exact identities and version labels. The selected source changes from the constant 41 to 42. The final version keeps the exact version 2 implementation while changing the version and binding identities. | Resolve version, interface and binding rows from the reconstructed packages and compare to the implementation identities observed at normal authoring. Check the full selected canonical body against the separately declared source. |
| L2 · Exact reconstruction and range | The three v15 snapshots contain 6, 7 and 7 frames, respectively. The deployed Rust reader and writer preserve all frames and deterministic indexes. The independent positional route resolves and checks every frame via the fixed-width sidecars, including the seven-frame repeat for the alternative checkout. | The archived runner checks frame limits, LZ4 decompression, typed Protobuf and the logical Content Hash separately from the Rust lookup. Compare its re-export against the input dump and deployed JSON index for each table. |
| L3 · Ancestry | The normal selected chain contains two exact predecessor edges. The alternative version 2 tree and both range results match, and the normal package importer recovers the same snapshot. The separate direct-parent check rejects the substituted Git commit as a successor of version 1. | Read the cloned tree and parent identities with Git and verify that the alternative is a successor of a distinct, explicitly constructed version 1 copy. |

The [receipt](REPOSITORY-RANGE-LINEAGE-01/evidence.json) identifies
all exact snapshots, Git commits, trees and per-table index and dump
digests. The two runs under seeds 37 and 91 produce byte-identical
receipts. The three genuine versions have 20 frames in total. Each
replay checks another seven on the alternative history.

```mermaid
flowchart LR
    A[Normal local Toolchain publication] --> G[Record actual selected package bytes in Git]
    G --> C[Fresh clone and exact checkout]
    C --> R[Deployed re-export and both range routes]
    C --> I[Recover exact package snapshot through normal import]
    C --> H[Check the pinned direct parent]
    R --> S[Exact selected row content]
    I --> S
    H --> P[Exact version lineage]
```

The diagram shows why two families of checks are present. A package
captured under the alternative commit has the same selected state.
Content checking continues to accept it. The Git parent check addresses
the additional historical relation. For a consumer that requires
ancestry, validating offsets, hashes and logical records alone would
leave that relation unchecked.

The source bodies are known fixture literals. The experiment checks
actual stored bytes and binding selection. It collects no new compiler
or runtime observation about the code generated from those bodies. The
current library uses the deployed JSON indexes. The binary lookup is
the standalone candidate under the same selected tree. The earlier
profile study supplies separate v16 and v17 evidence. Version lineage
in this cohort is the exact direct relation in one local Git history.
Concurrent semantic merges, hostile repository authorization and an
adopting production sidecar profile remain outside the result.

## Reproduction and quality review

Use Linux x86-64, CPython 3.12.14, Protobuf 6.31.1, liblz4 1.10.0,
`libprotoc` 36.2, the archived Toolchain and native range probe from
the [earlier build instructions](RT-27-REPOSITORY-RANGE-READS.md#reproduce).
The [runner](REPOSITORY-RANGE-LINEAGE-01/check.py) creates only disposable
local repositories and extracts each input from a separate fresh
clone. The read and write route reuses the existing deployed library
probe. The independent decoder runs against the same table files and
checks scope before reporting either range result.

```sh
study=research/toolchain-and-collaboration/RT-27/REPOSITORY-RANGE-LINEAGE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$ROOT" "$LLMLANG_SERVER" \
    "$SPG_RANGE_NATIVE" "$PROTOC" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

Q1 and Q2 are covered by exact historical tool and source pins, a
normal fixture, and an independently reproducible range route. Q3 and
Q4 are covered by distinct content and ancestry checks and the
same-tree negative. Q5 limits the conclusion to the measured local
version transitions and candidate lookup layer. No timing data were
collected. Hosted diagram rendering and separate technical review
remain outstanding.
