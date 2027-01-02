# RT-00 residual public interface and package relationships

**Study:** `corpus-reconciliation/c5` · **Experiment:** `RT12-ADJACENCY-01` · **Status:** Partial.

**Applicability baseline:** `153976c60f209f761da543f3a8b7e3e3760287f9`. **Published protocol:** `518d5269b5f7fe64a888a229e254b2fb6ba3e12f` ([protocol](RT12-ADJACENCY-01/protocol.json)). **Evidence:** Source review and independent archival recomputation. No accepted decision changes.

## Question and method

Do the remaining frozen RT-12 links identify competing package designs, or do they describe different scopes? Also check whether the snapshot packaging performance report can inherit the writer-overlap evidence from its linked predecessor, and whether its archived measurements identify the exact script that ran.

From the [329 residual ordinals](RT05-ADJACENCY-01/evidence.json), select every pair with an endpoint under RT-12. The seven pairs and their seven source cues join to nine unique endpoint blobs. Their exact blob identities agree across the frozen cue revision, applicability baseline, and draft #1090 at `b617cd30bd2c407cb17679585d8855d7b9f540eb`. That comparison says the reviewed text transfers; it does not transfer a workload or proof to a new compiler. The [raw review ledger](RT12-ADJACENCY-01/evidence.json) retains all source coordinates, exact cues, blob identities, claims, falsifiers and 322 other residual ordinals.

```mermaid
flowchart LR
  Q["329 residual pairs"] --> C["Seven RT-12 relationships"]
  Q --> O["322 other pairs remain open"]
  C --> I["Six complementary boundaries"]
  C --> S["One finite evidence extension"]
  S --> A["Recompute archived trial aggregates"]
  S --> P["Check source attribution separately"]
```

The two checks on the evidence extension have different outcomes: the archived finite aggregates agree, but the historical scale runner is not identified by the archived input map.

## Scoped dispositions

| Ordinal | Boundary | Finding |
| --- | --- | --- |
| 349 | [Library assumptions](../../packages-and-ecosystem/RT-12/LIBRARIES-AND-TEMPLATES.md#explicit-assumptions-and-conditional-verification-rt-36-proposed) and [RT-36 proof closure](../../formal-verification/RT-36/RT-36-FORMAL-VERIFICATION-ASSUMPTIONS-AND-TRUST.md#2-logical-model-and-foreign-boundary) | Policy or an opaque provider contract may give a premise; neither proves body conformance. |
| 460 | [Artifact-store lookup](../../packages-and-ecosystem/RT-12/GLOBAL-SEMANTIC-ARTIFACT-STORE.md#public-interface-integration-2026-11-24-proposed) and [RT-05 resolution](../../semantic-representation/RT-05/PUBLIC-INTERFACES-AND-CONTRACT-REFINEMENT.md#8-repository-integration-and-resolution-model) | Catalog resolution, exact provider choice and ABI are complementary relations. |
| 461 | [Library/template integration](../../packages-and-ecosystem/RT-12/LIBRARIES-AND-TEMPLATES.md#public-interface-integration-2026-11-24-proposed) and RT-05 | Instantiated providers need applicable body and refinement evidence; interface-only packages do not become executable merely by publication. |
| 462 | [Logical index](../../packages-and-ecosystem/RT-12/PACKAGE-INDEX-LOGICAL-SCHEMA.md#public-interface-integration-2026-11-24-proposed) and RT-05 | The existing export row is not proof that separate operation and provider row forms are implemented. |
| 463 | [Manifest identity](../../packages-and-ecosystem/RT-12/PACKAGE-MANIFEST-AND-IDENTITY.md#public-interface-integration-2026-11-24-proposed) and RT-05 | Binding changes may affect the candidate package root without changing the public operation. This is a proposal, not a new schema revision. |
| 464 | [Package delivery](../../packages-and-ecosystem/RT-12/PACKAGE-SYSTEM.md#public-interface-integration-2026-11-24-proposed) and RT-05 | Dynamic delivery, exact provider closure and authority to execute are separate. |
| 466 | [Writer-overlap replay](../../packages-and-ecosystem/RT-12/RT-12-PUBLIC-SNAPSHOT-REPLAY-2026-11-25.md) and [three-size benchmark](../../packages-and-ecosystem/RT-12/RT-12-PUBLIC-SNAPSHOT-SCALE.md) | The second experiment extends package size and codec comparisons but explicitly does not overlap writer and reader. Its archive has a producer attribution gap. |

## Recomputed results and provenance discrepancy

The [independent checker](RT12-ADJACENCY-01/audit.py) does not import either producer. The writer-overlap receipt records three equal archive digests and exact API observation counts; the checker independently compares the three raw entries, all six status fields and seven source digests. These comparisons do not rerun the writer schedule.

For the scale receipt, the checker groups all 60 trial rows across three sizes, two readers and two block-sorting budgets, verifying the five repeat IDs in each cell and recomputing all 72 reported medians. It verifies per-object counts, three within-codec parity groups, and the two distinct archive identities per size. In particular at 1,024 objects the archived sizes are 1,655,680 bytes stored and 898,718 bytes DEFLATE (45.72% smaller). For SQLite with sorting budget 4,096, the archived median assembly and DEFLATE verification times are 256.911513 ms and 172.265875 ms respectively. These are recomputed from archived observations, not fresh timings or distribution throughput. One altered snapshot result, one altered median and one changed stored size are all refused. A new chart would duplicate the benchmark figure without adding measurements.

The historical scale `input_sha256` map gives one key named `run.py`, even though the [maintained scale runner](../../packages-and-ecosystem/RT-12/PUBLIC-SNAPSHOT-SCALE-01/run.py) inputs both its own source and the predecessor script. SHA-256 recomputation of the eight pinned file bodies finds that the archived lone `run.py` digest matches the predecessor, not the distinct maintained scale runner. The other six shared source digests match by basename. The maintained runner now emits repository-relative paths, so it separates the two sources. This is consistent with basename aliasing in the retained archive; it does not prove the historical producer revision or justify rewriting its metadata to claim today's script produced those timings. A fresh reproducer should retain both source paths/digests and time results under its own run identity. The precise historical scale producer remains unverified.

## Replay and limits

The stage-0 claim is seven adjudicated adjacency rows, not completion of c5. The other 322 relationships and unrelated bilingual, external citation and copied-source gaps stay open. The reviewed text advances no package design or execution policy. Raw archive bytes are not packaged with the scale ledger; the archive identities compared here are recorded values, not independently recomputed ZIP digests. Hosted rendering was not exercised. Q1 traceability is scoped to the exact Git blobs, Q2/Q3 distinguish source review and archive recomputation, Q4 is exercised with three mutations, and Q5 preserves the open decision boundary. Final independent review has not yet run.

The checker ran in CPython 3.12.16 with the two JSON inputs fetched from exact Git revisions via GitHub and independently recomputed source byte digests (`--connector-input`). From a full checkout with all the preregistered Git objects available, the default path also recomputes the queue partition rather than using the connector's separately checked selection:

```sh
study=research/research-management/RT-00/RT12-ADJACENCY-01
python3 -B "$study/audit.py"
```

Use the [raw evidence ledger](RT12-ADJACENCY-01/evidence.json) to compare the computed archive summaries and remaining ordinal list. The default full-history checkout route was not run on this read-only host.
