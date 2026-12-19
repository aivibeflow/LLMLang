# RT-00 — Receipt audit of four public policy studies

[PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules) requires checking material claims against evidence and identifying what could refute them. This cohort reviews T14–T17 at `2851dd71a397ddfbaeec18e0284bf2e39a19b347`. The selection keeps adjacent studies together because policy 1 pricing is reused in T15 and verified refund arithmetic in T16 is reused in T17. The checker reads the 26 exact Git blobs and uses independently written calculations without loading the experiment runners.

```mermaid
flowchart LR
    A["Pinned reports and machine receipts"] --> I["Verify blob identities and stream digests"]
    S["Archived native streams"] --> I
    I --> P["Recompute prices, tags, credit prefixes and allocation vectors"]
    I --> H["Check recorded recovery, retry and proof binding observations"]
    P --> C["Assess the stated finite claim"]
    H --> C
```

The diagram separates re-evaluating original observations from checking evidence identities and state snapshots. Each archived stream is the canonical copy for its variant. The source reports establish the accounting across optimization settings and catalogs.

| Material claim | Independent result | Falsifier and affected work |
| --- | --- | --- |
| T14 preserves policy-specific price and recorded history at activation. | Recompute all 160,004 retained rebates by explicit price intervals. Check the old route, post-commit exit, normal commit and mixed-generation refusal. Compare the two successful new-generation snapshots, including old and new prices, journal responses, deadlines and event order. | Any differing price, accepted mixed generation or changed historical reply would invalidate the scoped preflight. This recheck consumes the observed recovery receipt. It does not repeat the subprocess exits or expand the service model. [T14](../../language-design/RT-01/RT-01-T14-POLICY-CUTOVER.md) |
| T15 distinguishes winning reason from discount amount. | Recompute 1,280,032 archived decisions using the independently checked T14 base price stream. The tie mutation changes only the reason on 24 rows. The other mutations change amounts on 78,646 and 76,558 inputs, respectively. | Any incorrect reason on the reference would invalidate tagged choice even with the same amount. The verification and authoring refusals remain separate from the native observation. [T15](../../language-design/RT-01/RT-01-T15-PROMOTION-CHOICE.md) |
| T16 preserves exact incremental entitlement and rejects the two arithmetic changes. | Recompute 435,456 prefix observations across three streams and independently count 32,193 unique partitions per candidate. Verify the three production Boogie body identities and each replay file's procedure roster. Check the recorded repeated reply and unchanged counters. | An admitted prefix inconsistent with the cumulative floor or a different procedure binding would invalidate the corresponding claim. This audit reads the solver dispositions without invoking it again. The production source correspondence question remains broader than this slice. [T16](../../language-design/RT-01/RT-01-T16-PARTIAL-REFUND.md) |
| T17 detects position errors even if the order total is correct. | Independently sort quotient residues for 203,646 archived allocation vectors. All states conserve the discount, but reverse ties and misplaced cents affect 13,230 and 57,592 vectors. The grouped-product control also preserves the total while shifting a cent. | A different per-position reference amount would falsify exact public allocation. New service-level persistence, arbitrary collections and general verified contracts remain open. [T17](../../language-design/RT-01/RT-01-T17-DISCOUNT-ALLOCATION.md) |

The [checker](PUBLIC-POLICY-CLAIM-AUDIT-01/check.py) and [receipt](PUBLIC-POLICY-CLAIM-AUDIT-01/evidence.json) use CPython 3.12.14 and Git 2.56.1. The two runs with hash seeds 37 and 91 match. This is an independent computational route over existing observations in the same research session. It covers four selected claims and does not establish independent human review, corpus-wide semantic coverage or live participant performance. No language decision follows directly from the audit. Mermaid source was inspected against the checker. Hosted rendering was not tested.

```sh
fixture=research/research-management/RT-00/PUBLIC-POLICY-CLAIM-AUDIT-01
out=$(mktemp)
PYTHONHASHSEED=37 python3 -B "$fixture/check.py" > "$out"
cmp "$fixture/evidence.json" "$out"
```
