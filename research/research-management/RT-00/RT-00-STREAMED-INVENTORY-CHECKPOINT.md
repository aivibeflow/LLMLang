# RT-00 streamed inventory checkpoint

- **Research item:** [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus), RT-00.
- **Status:** Completed for the two pinned trees and the navigation control.
- **Outcome:** All 1,536 Markdown and MDX documents in the later checkpoint are reachable by links to concrete files. All 5,770 tracked research artifacts are reachable when following linked directories.
- **Baseline:** `e74323c3d7ea385937b599436bc3249ab0d704d5`.
- **Evidence type:** Executable Git inventory and structural navigation replay.
- **Decision status:** No decision requested.
- **Updated:** 2026-12-19.

## Problem, existing evidence and alternatives

The [previous inventory](RT-00-BRANCH-INVENTORY-AND-CONCEPT-REVIEW.md) recorded the evidence through `e80332e5c07acb492cf51fe142cb7d6bda26ba95`. The later verification and X64 studies add reports and their receipts, including [exact solver evidence](../../formal-verification/RT-33/RT-33-SMT-EXACT-COHORT.md), [the VCG migration gate audit](../../formal-verification/RT-33/RT-33-VCG-MIGRATION-GATE.md) and [the bounded PC99 page-walk check](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-PC99-PAGE-WALK.md). The checkpoint asks whether artifacts remain reachable and whether any exact duplicates, reference snapshots or translation candidates changed. An unreadable Git object, unmatched prior result, reconstructed-tree mismatch or newly detached document would falsify the corresponding observation.

A full extraction can verify bytes by materializing the entire Git tree. A tree-only listing gives artifact names and object IDs without independently checking the bytes. This replay streams bytes from Git and retains only the metadata needed to reconstruct the delta and check navigation. It keeps the historical classification manifest available as a separate source and measures its current metadata coverage.

## Scope and method

The artifact unit is a tracked regular file under `research/`. The 5,770 count includes the historical inventory file, which is excluded only when comparing that manifest against its intended inputs. Git tree metadata supplies the path, mode, blob ID and byte count. The checker uses one `git cat-file --batch` process and independently recomputes each unique Git blob ID from its object framing and bytes. It reads 101,957,151 body bytes across 5,771 unique objects through both snapshots, including the two versions of `PLAN.md`. The procedure writes no checkout. The receipt records the added, changed and removed rows and reconstructs the later path/identity map from the earlier tree and that delta.

The graph starts at `PLAN.md` and `research/README.md`. For comparison with the [previous navigation checkpoint](RT-00-DOCUMENT-NAVIGATION-CLOSURE.md), it reuses the identical pinned extraction function and independently resolves its local targets against the Git tree. The historical mode regards a directory link as a link to its README when present, and counts declared Markdown reference destinations. The stricter mode also excludes directory-to-README resolution and reference-definition-only edges. The separate directory-browsing mode extends directory edges to their tracked descendants.

```mermaid
flowchart LR
    A["Two pinned Git trees"] --> B["Stream and check blob bytes"]
    B --> C["Reconstructible inventory delta"]
    B --> D["Extract local document targets"]
    D --> E["Follow links from plan and research index"]
    E --> F["Concrete files through explicit links"]
    E --> G["Expand linked directories"]
    E --> H["Detach one document as control"]
```

The control distinguishes an artifact that can be found by browsing from one that can be reached by concrete links. The graph covers relative local path destinations. Fragment existence, external URLs, rendered page behavior and substantive claim support lie outside this traversal.

## Results

| Measure | Earlier `e80332e5` | Later `e74323c3` |
| --- | ---: | ---: |
| Tracked research artifacts | 5,657 | 5,770 |
| Markdown and MDX documents | 1,512 | 1,536 |
| Documents reachable with concrete inline or HTML links | 1,512 | 1,536 |
| Artifacts reachable by the historical document-link rule | 4,273 | 4,383 |
| Artifacts reachable when linked directories are expanded | 5,657 | 5,770 |
| Exact duplicate blob groups | 15 | 15 |
| Local snapshot rows matching their declared source blob | 13 | 13 |
| Same-stem Russian/English document pairs | 4 | 4 |
| Unresolved relative path occurrences within retained snapshots | 38 | 38 |

These are exhaustive observations for the two pinned trees. The delta consists of 113 additions, 20 changed path identities and zero removals. The additions include 53 formal-verification, 37 research-management and 23 runtime-and-systems artifacts. A total of 24 are Markdown or MDX documents. No duplicate group changed membership. Equal bytes do not establish equal research roles or justify deleting an artifact.

The source-path parser finds the same unresolved relative path roster as the prior receipt. The 38 occurrences are 32 in OCI and six in Alive2. Root-relative site links such as the MCP omissions documented in the [external snapshot audit](RT-00-D-CURRENT-MAIN-SNAPSHOT-COMPLETENESS-DELTA-2026-11-23.md) are outside this parser's relative path scope. All 13 reference snapshot rows match their pinned, declared blob IDs. This does not imply compilation closure, documentation closure or renewed external acquisition.

The navigation control removes incoming links to the [verification archive report](RT-00-VERIFICATION-ARCHIVE-ROUTES.md) from three document sources in memory. Its path remains tracked and reachable through linked-directory browsing. The direct graph loses the report and both evidence files that it links. A directory-only census would retain all three paths through this detachment. No source file was altered for the control.

### Historical manifest coverage

The [historical inventory](../RESEARCH-CORPUS-INVENTORY-2026-11-20.json) retains 953 records with the original source label. Its contents are identical at both checkpoints. At the later pin, it omits 4,816 tracked paths when excluding itself and has 89 stale identities among its original paths. All original paths still exist. The earlier pin omitted 4,703 paths and had the same 89 stale rows. These figures compare Git metadata and do not invalidate historical classifications.

## Limitations and decision boundary

The previous receipt's navigation totals, duplicate groups, unresolved path occurrences, snapshot entries and translation candidates are independently reproduced as cross-checks. The stricter traversal removes declared-only edges and confirms that all documents remain reachable. Markdown and MDX handling remains a structural extraction using the pinned heuristic. It does not establish rendering behavior for arbitrary markup or validate anchors.

The four translation pairs are identified by same-stem filenames. This does not measure clause-level translation parity. The inventory delta establishes tracked artifacts and exact identities while leaving semantic overlap, contradiction review, claim validity and incomplete classification work open. It provides a new input for §0.1. No draft specification or project decision is affected.

## Reproduction and traceability review

**Fixture:** the two pinned Git commits, the exact historical extraction-function blob and the earlier inventory receipt, recorded in [evidence.json](STREAMED-INVENTORY-01/evidence.json).

**Tool versions:** CPython 3.12.14 and Git 2.56.1 on Linux.

**Expected output:** [the runner](STREAMED-INVENTORY-01/check.py) exits 0 when both trees, their structural navigation results and the in-memory detachment control reproduce the recorded JSON byte for byte.

```sh
study=research/research-management/RT-00/STREAMED-INVENTORY-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --verify "$study/evidence.json" || exit 1
done
```

Q1 traceability, Q2 method, Q3 classification, Q4 negative control and Q5 decision boundary pass for this scoped replay. The independent extraction-free implementation shares the pinned Markdown target parser with the historical inventory. It uses no private evaluator fixtures or external requests. The diagram was checked against the implementation. Hosted visual rendering was outside local validation.
