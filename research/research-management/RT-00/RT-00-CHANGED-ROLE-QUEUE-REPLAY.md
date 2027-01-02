# RT-00 changed-role inventory queue replay

- **Research item:** [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus), RT-00.
- **Status:** Completed for the original 24-record queue and its later changes through the pinned checkpoint.
- **Outcome:** All 24 roles received a first-pass recheck after relocation. Eight manifest records have stale Git identities at the later checkpoint. The receipt gives the matching identities for those records.
- **Decision status:** No decision requested.
- **Baseline:** `9681fe4440fd0113485a8b3e98f682af66f91681`.
- **Evidence type:** Executable repository accounting and bounded content inspection.
- **Updated:** 2026-12-19.

## Problem and hypotheses

The [original reconciliation](RT-00-A-CURRENT-MAIN-INVENTORY-RECONCILIATION-2026-11-24.md) identified 24 tracked files whose recorded Git blob or byte count lagged the audited tree. It refreshed their Git metadata and deferred their roles. A **role** here means the inventory category, research item links and Plan-stage mapping used to route an artifact for review. This study checks whether the [thematic refresh](RT-00-A-THEMATIC-INVENTORY-REFRESH-2026-11-24.md) addressed exactly those 24 records after three moves, and whether the resulting records still describe the same files at the pinned checkpoint.

## Existing evidence and alternatives

The original reconciliation, thematic refresh and B.11 review used different baselines and cohort rules. This replay uses the three publications to distinguish the historical queue from later metadata drift.

The replay tests whether the original tree reproduces the queue, whether the cohort maps bijectively to the thematic review, and whether the later files retain those roles. A missing row, ambiguous relocation, absent role-review marker or changed purpose would invalidate the respective claim. Identifying a role supports corpus search and avoids repeating a resolved review. Claims within a file require their own evidence.

## Scope and assumptions

The original cohort is the intersection of the audited tree and its incoming manifest, filtered to entries where the Git blob ID or size differs. Git blobs identify file bytes, while the tree binds those bytes to a path. The inventory excludes its own path. The replay compares the cohort with the original stored queue and independently follows each relocation. At each move, an unchanged path carries forward. For a removed path, a unique newly added path with the same basename identifies its successor within this pinned cohort. The receipt records the path, mode, blob and size at both ends of each move. Changed bytes remain visible.

## Experiments and method

```mermaid
flowchart LR
    A["Incoming manifest at the audit tree"] --> B["24 paths with stale identity"]
    T["Exact Git tree"] --> B
    B --> C["Follow three pinned moves"]
    C --> D["Compare with 24 thematic role records"]
    D --> E["Join with later manifest and Git tree"]
    E --> F["Review changed files and record matching identities"]
```

The historical join uses only unique move candidates and cross-checks its final paths against the independently stored thematic recheck. A whole-tree rebuild would supply new metadata with weaker historical traceability. Exact-blob-only matching would lose moved files whose links or prose changed. Same-basename matching is an inference limited to these fixed parent–child transitions and fails on ambiguity. For the 12 later changes, the content review inspects the diff and records one exact new excerpt plus an explanation of the file's continuing role. Marker presence is machine-checkable. The explanation is a human-readable review judgment.

## Results and evidence classification

| ID | Observation | Evidence and falsifier |
| --- | --- | --- |
| C-01 | The original manifest covers 610 of 785 tracked paths excluding itself. The tree contains 175 paths missing from that manifest. Of the 610 common paths, 24 have stale identities. | The receipt reconstructs both path sets and the exact queue. A different tree or manifest blob changes the comparison. |
| C-02 | All 24 queued records reached the thematic recheck. There are 14 moves in the first transition, 14 in the second and 2 in the third. Three records received previously empty traceability mappings. | Every replayed path matches its published role record and exact thematic tree identity. An ambiguous move or mismatching review row fails the check. |
| C-03 | All 24 paths exist at the later checkpoint. Twelve have changed since the thematic recheck, and eight of those have stale manifest identities. The content review found the same role for all 12. | The receipt lists the actual and recorded identities and a pinned excerpt for each changed path. A different purpose in a pinned change would require revising the role finding. |
| C-04 | Five of these 24 paths occur in the separate 95-row B.11 review. | The receipt intersects exact moved paths with the [B.11 evidence ledger](RT-00-B-11-CHANGED-ARTIFACT-ROLES-2026-11-24.json). Shared paths can belong to both cohorts for different reasons. |

These observations are exhaustive within the pinned cohort. Counts use artifact records as their unit. The move counts include intermediate path changes and can count the same file across multiple transitions.

### Historical disposition

The old audit tree `548182a67afac67c0403c7bef5a7cd84cff821f0` contains incoming manifest blob `e75fb8d1dddc339173386d08b7b88f787e8177e5`. Its internal `revision` field points to `9135dfbe7724e12f2bbd664b53d860ec2f428d8b`. Reading the manifest file at that label retrieves a different blob and yields 609 records and 176 missing paths against the same tree. This negative control shows why the internal source label cannot identify the manifest bytes that entered the original audit, even when both inputs yield the same 24-path queue.

The original reconciliation publication `cd99cef56f51d4811b1b1b6010d7f3bfa768e08f` repinned each queued row to its published tree. Within the cohort, its research index alone changed between the audit and publication. The publication's structured queue lists all 24 paths. A retained advisory sentence uses 17 changed and 160 added paths. The exact tree comparison and structured lists resolve the discrepancy.

The thematic publication `6ea8f0891190b9c3029a879fd1f7fa61fb84d7b8` preserves that structured reconciliation verbatim in `previous_post_refresh_reconciliation`. Its later record set explicitly marks each of the 24 roles rechecked. The three added mappings were:

| Previously unmapped file | Research items | Stage |
| --- | --- | --- |
| [Corpus status and exit report](RT-00-G-CURRENT-STATUS-AND-EXIT-REPORT-2026-11-21.md) | PLAN §0.1 | 0 |
| [Source-owned query envelope](../../formal-verification/RT-07/RT-07-SOURCE-OWNED-QUERY-ENVELOPE.md) | RT-07, Scenario 34 | 2 |
| [Git replay source closure](../../toolchain-and-collaboration/RT-24/RT-24-GIT-REPLAY-SOURCE-CLOSURE.md) | RT-24 | 4 |

### Later identity freshness

All eight stale rows are in this table. The other 16 rows have matching blob IDs and byte counts at the checkpoint, including four files that changed after the thematic recheck. The receipt gives the exact byte counts and IDs for each record without editing the original published manifest.

| Stale manifest row | Purpose confirmed in the pinned file |
| --- | --- |
| [LLMLang concept](../../language-design/RT-01/LLMLang-CONCEPT.md) | Concept overview, with added references to accepted verification architecture decisions |
| [Research index](../../README.md) | Research navigation, with links to subsequent audits |
| [Dependency map](../RESEARCH-DEPENDENCY-MAP.md) | Dependency register, with additional dependency and evidence references |
| [Scenario 103](../../semantic-representation/RT-06/RESEARCH-SCENARIO-103-REAL-SOLVER-TIMEOUT-ISOLATION.md) | Solver timeout isolation evidence, with a bounded worker-failure recheck reference |
| [Scenario 118](../../language-design/RT-04/RESEARCH-SCENARIO-118-ATOMIC-EXECUTION-RELATIONS.md) | Atomic execution relation evidence, with a read-modify-write and fence extension reference |
| [Research taxonomy](../RESEARCH-TAXONOMY.md) | Research subject and evidence routing, with additional active-plan entries |
| [RT-25 allocator study](../../runtime-and-systems/RT-25/RT-25-MEMORY-ALLOCATOR-COMPATIBILITY-AND-BENCHMARKING.md) | Allocator evaluation, with a new bounded churn benchmark reference |
| [RT-27 storage requirements](../../toolchain-and-collaboration/RT-27/RT-27-SPG-REPOSITORY-STORAGE-FORMAT-REQUIREMENTS.md) | SPG storage requirements, with an accepted decision baseline and continuing evaluation scope |

## Limitations

The check concerns repository history and navigation metadata. Role inspection establishes whether the existing category and research routing still fit. The study did not rerun underlying prototypes, replay proofs, evaluate external citations, or establish semantic equivalence of relocated files. The cohort is distinct from the [24-document technical quality queue](RT-00-QUEUE-TECHNICAL-AUDIT-2026-12-18.md).

## Decision boundary and draft impact

The original historical role recheck is resolved. The scoped receipt provides fresh identities for eight rows at its checkpoint. The broader Plan §0.1 inventory, coverage and provenance criteria remain open. This report has no draft specification impact.

## Reproduction and quality-gate review

**Fixture:** pinned Git commits, exact inventory blobs and the B.11 ledger listed in [evidence.json](CHANGED-ROLE-QUEUE-REPLAY-01/evidence.json).

**Tool versions:** Git 2.56.1 and Python 3.12.14 on Linux.

**Expected output:** exit code 0 when the recomputed receipt matches the stored receipt byte for byte. The runner uses no external services, additional history fetch, private evaluator inputs or whole-tree extraction.

```sh
base=research/research-management/RT-00/CHANGED-ROLE-QUEUE-REPLAY-01
python3 -B "$base/check.py" --verify "$base/evidence.json"
```

The replay independently implements object lookup and cohort mapping without importing or executing the original inventory generators. The checks share the pinned Git history and the published manifest as inputs. The exact-tree and source-label paths supply competing artifact identities in C-01. Separate in-memory controls removed the successor of a moved path or added two eligible same-basename paths. The relocation function refused both. Q1 traceability, Q2 inspectable method, Q3 evidence classification, Q4 negative controls and Q5 decision boundary pass for this scoped audit. No separate human approval is claimed. Mermaid source was checked structurally. Local visual rendering was not performed.
