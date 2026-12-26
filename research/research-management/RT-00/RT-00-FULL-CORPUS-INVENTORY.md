# RT-00 full research artifact roster at a pinned Git tree

[PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) requires a reproducible inventory of the corpus. The [earlier streamed checkpoint](RT-00-STREAMED-INVENTORY-CHECKPOINT.md) verified two pinned trees and saved their delta and navigation results. This follow-up materializes every tracked research path at `a8e39b3b93aea8b4dde7aded2c316946b741ad01` as a direct input for corpus analysis. It compares each exact identity with the [historical role inventory](../RESEARCH-CORPUS-INVENTORY-2026-11-20.json) so the older classification can be located without losing the archived source state.

## Completion criteria and evidence

**Study ID:** `FULL-CORPUS-INVENTORY-01`

| Criterion | Falsifying outcome | Result and exact evidence | Remaining scope |
| --- | --- | --- | --- |
| I-01 · Rebuild every tracked research row at the named tree | An absent path or unreadable object changes the rebuilt roster. | All 5,928 paths are reproduced and all 5,907 unique blobs pass independent frame and payload checks in the [receipt](FULL-CORPUS-INVENTORY-01/evidence.json). | Regenerate for any later pinned tree. |
| I-02 · Track the archived manifest's identity applicability | Historical counts fail reconciliation with the full tree. | Every historical row still has a tracked path, and 93 of 953 differ in blob or size. | Review current semantic roles separately for changed and unlisted rows. |
| I-03 · Detect invalid roster exports | A modified or incomplete row is accepted. | Recompressed extra, missing and stale-metadata controls are refused. | The roster does not check navigation, translations or claims. |

## Inventory model and checks

The unit is one tracked regular file under `research/`. The runner reads the Git tree, then streams each unique blob once. It checks the exact Git object frame and size and computes a separate SHA-256 of the payload. The export has one sorted row per path, including Git mode, blob ID, size in bytes, payload digest and the applicability of the old row's byte identity. Paths that share a blob remain separate rows. The historical manifest's own file is counted separately because it does not classify itself. A changed row means that the archived blob or size no longer agrees. A same row says only that the bytes are still identical.

```mermaid
flowchart LR
  Tree["Pinned tree path, mode and blob rows"] --> Verify["Stream and verify exact Git blobs"]
  Verify --> Roster["Canonical complete TSV roster"]
  Old["Pinned historical classification rows"] --> Compare["Compare historical byte identities"]
  Tree --> Compare
  Compare --> Roster
  Roster --> Replay["Rebuild and compare every exported row"]
```

The diagram distinguishes a complete byte inventory from earlier classification. A tree-only export can list object IDs even if some objects cannot be read. A list reconstructed from the earlier delta would require the base and delta for each lookup. The stored compressed TSV gives a direct, queryable roster, and the validator rejects a removed trailing row, an unexpected repeated row and a substituted payload digest. It never extracts the whole tree.

## Results and scope

| Measure | Count |
| --- | ---: |
| Tracked research paths | 5,928 |
| Markdown or MDX paths | 1,570 |
| Unique blobs independently read | 5,907 |
| Unique blob payload bytes read | 105,227,957 |
| Paths with the same historical identity | 860 |
| Paths with a changed historical identity | 93 |
| Paths unlisted in the historical role inventory, excluding its own file | 4,974 |
| Historical paths absent from the pinned tree | 0 |

The four path categories, including the historical manifest itself, account for every path. The 93 changed identities remain traceable to both versions through their Git objects. Current semantic roles, validity of claims, supersession, translation parity and external-source completeness need separate review. The exact roster supplies an input to those comparisons. It neither replaces historical classifications nor changes a plan gate. No timing data was collected.

## Reproduction

The [compressed TSV](FULL-CORPUS-INVENTORY-01/inventory.tsv.gz) and [machine receipt](FULL-CORPUS-INVENTORY-01/evidence.json) are checked by the [runner](FULL-CORPUS-INVENTORY-01/check.py). It reuses the artifact and independent Git object readers from the exact earlier checkpoint script at the pinned revision. Use Git 2.56.1 and CPython 3.12.14. The two seeded checks give identical receipts. The diagram was compared with the runner stages. Hosted rendering was outside the local validation.

```sh
study=research/research-management/RT-00/FULL-CORPUS-INVENTORY-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$study/check.py" --generate --export "$out/inventory.tsv.gz" > "$out/37.json"
PYTHONHASHSEED=91 python3 -B "$study/check.py" --export "$out/inventory.tsv.gz" > "$out/91.json"
cmp "$study/inventory.tsv.gz" "$out/inventory.tsv.gz"
cmp "$study/evidence.json" "$out/37.json"
cmp "$out/37.json" "$out/91.json"
```
