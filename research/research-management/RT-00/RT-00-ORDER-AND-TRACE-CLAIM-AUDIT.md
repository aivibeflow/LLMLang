# RT-00 claim audit of total order and ordered observations

[PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules) requires checking claims against the exact evidence and recording their limits and falsifiers. This cohort selects three public studies that rely on an ordered sequence: applied checkout records in T40, first-failing arithmetic prefixes in T41 and midpoint probes in T43. The audit reads 24 Git blobs at `5c2e84b2a8c1ac81a21c18a2d2b6df30998f2e26` and verifies source and generated-artifact digests. It does not import any of the primary runners.

```mermaid
flowchart LR
    B["Pinned source, report and receipt bytes"] --> I["Check exact content identities"]
    I --> J["Reconcile journal milestones and TLC witness endpoints"]
    I --> S["Predict tagged prefix results and read boundaries"]
    I --> T["Predict search probe triples from linear membership ranks"]
    S --> H["Compare ordered stream digests and denominators"]
    T --> H
    J --> C["Record supported claims and falsifiers"]
    H --> C
```

For T40 the checker uses persisted records and archived TLC output. For T41 and T43 it generates candidate-independent predictions and compares them to the six previously published native stream digests. The digests commit to order and results without requiring a fresh native build for this audit.

| Claim | Independent check and result | Falsifier and limit |
| --- | --- | --- |
| T40 applies exactly one terminal record after two distinct acknowledgments and preserves one dispatch across takeover. | The two journals each contain seven records with separate votes, decision and acknowledgments. The abort restores both balances; the commit consumes the exact stock and wallet amounts and preserves the original receipt across an active token change. The archived worker-keyed TLC control reaches two dispatches. The no-receipt-fairness control stutters once a receipt is available and status is still pending. | A journal acceptance of duplicate or premature acknowledgment, changed receipt, second dispatch or different witness endpoint would invalidate the scoped claim. The graph totals are reconciled against the recorded TLC runs, without rebuilding either full graph or running all distributed adapters. [T40](../../language-design/RT-01/RT-01-T40-DISTRIBUTED-ORDER.md) |
| T41 returns the first failing index even if the final mathematical sum fits. | Independently accumulate mathematical prefixes over 7,381 arrays. Compare all four native stream digests, 3,882 failure indices, 934 failures with a representable final sum and both signs of the protected-suffix result. | An earlier or later observed overflow index or a different control process exit would invalidate the scoped claim. Recorded digests concern the declared observations. The prefix-order proof and the physical guard-page observations keep their original scope. [T41](../../language-design/RT-01/RT-01-T41-CHECKED-ARRAY-SUM.md) |
| T43 keeps every possible hit in the active interval and produces the expected probe order. | Enumerate 30,030 sorted-array/key inputs and derive the equal-key range by two linear counts. Use that range to predict 71,375 interval/probe triples and the tagged result. Both optimization digests match, with 1,980 duplicate hits. | A different midpoint, interval, hit, miss or stream order would change the digest. The audited stall receipt records a bounded native deadline and points to the checked repeated singleton. The observed triples come from the separate instrumented native route. [T43](../../language-design/RT-01/RT-01-T43-UNSIGNED-SEARCH.md) |

The [checker](ORDER-AND-TRACE-CLAIM-AUDIT-01/check.py) and [receipt](ORDER-AND-TRACE-CLAIM-AUDIT-01/evidence.json) use CPython 3.12.14 and Git 2.56.1. Hash seeds 37 and 91 produced identical results. This is a separately implemented check within the same research session. Independent human review, corpus-wide coverage, production correspondence and live evaluation remain open. The diagram was checked against the checker. Hosted rendering was not tested.

```sh
fixture=research/research-management/RT-00/ORDER-AND-TRACE-CLAIM-AUDIT-01
out=$(mktemp)
PYTHONHASHSEED=37 python3 -B "$fixture/check.py" > "$out"
cmp "$fixture/evidence.json" "$out"
```
