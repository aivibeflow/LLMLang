# RT-00 document-link reachability checkpoint

[PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) asks whether a reader can find the pinned research corpus. The [inventory checkpoint](RT-00-BRANCH-INVENTORY-AND-CONCEPT-REVIEW.md#verification-continuation-checkpoint) finds all 1,495 documents through a combination of direct document links and directory browsing. This follow-up asks which documents require directory browsing before and after adding concrete links to their thematic index. It checks Markdown and MDX at two exact revisions with unchanged report texts.

```mermaid
flowchart LR
  Roots[PLAN and research index] --> Before[Follow document links in the earlier tree]
  Before --> Missing[Identify 65 documents with zero inbound links]
  Missing --> Index[Add document links to nine thematic or reference indices]
  Index --> After[Recheck direct reachability from the same roots]
```

The checker extracts the pinned Markdown and MDX views and compares the changed relative link targets with the original inbound-link report. It recomputes transitive document reachability from the plan and research index. Adding targeted links preserves thematic context. A flat central list would also make paths discoverable but would bypass the existing topic structure. Coverage through a directory remains useful for other artifacts and is a distinct observation.

| Measure | Before `1daecb1e` | After `b6bf16f6` |
| --- | ---: | ---: |
| Pinned Markdown and MDX documents | 1,495 | 1,495 |
| Reachable through explicit document links | 1,419 | 1,495 |
| No inbound link from another document | 65 | 0 |

The nine updated indices link 60 first-party reports and five retained reference snapshot documents. Seventy-six documents become reachable because some of the newly linked documents already point to other reports. Exact file digests confirm that the 65 link targets retain their source bytes at both revisions. The audit establishes document navigation at the two pins. It leaves external availability, historical near-duplicate and contradiction review, semantic audit, and translation parity as separate criteria. A link target missing from the baseline zero-inbound set or a changed target file would invalidate the claimed scope of the index repair.

## Reproduction

Use CPython 3.12.14 and the repository history. The [checker](DOCUMENT-NAVIGATION-CLOSURE-01/check.py) compares two pinned document views with the existing link and reachability tools. The [receipt](DOCUMENT-NAVIGATION-CLOSURE-01/evidence.json) lists all 65 exact paths and their index links with file digests. Both hash seeds produced byte-identical receipts.

```sh
study=research/research-management/RT-00/DOCUMENT-NAVIGATION-CLOSURE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

The diagram was checked against the before-and-after procedure. Hosted rendering was outside local validation.
