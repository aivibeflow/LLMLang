# RT-00 — ADR status references and a recovered transaction baseline

[PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) asks where research text misstates the current decision or needs an exact revision. The earlier [relationship review](RT-00-RELATIONSHIP-DELTA-REVIEW.md) corrected one related reference in RT-24. This study screens the research tree at `9a50eb5afed59317d10cd53b2171aff0f9b0e69b` for explicit status cues attached to ADR-014 and ADR-015, reads the matching occurrences in context, and checks whether a dated comparison can still reproduce its component evidence.

## Method and authority boundary

Both ADRs were Proposed in `f796e3c5e13783924367f4662848ca0a69a36182`. Commit [`7bfb1d87`](https://github.com/aivibeflow/LLMLang/commit/7bfb1d878fafc70600222c45443b1b8ebe990eb0) records acceptance on 2026-11-25. ADR-014 defines the current Git reconstruction and semantic merge boundary. ADR-015 defines the transport-neutral Toolchain API, explicit workspaces and changes, immutable accepted snapshots and optimistic synchronization. Proposed single-instance deployment, worktree integration and transaction recovery require their own evidence and decisions. [ADR-014](../../../draft/adr/014-git-semantic-merge.md) · [ADR-015](../../../draft/adr/015-toolchain-server-semantic-api.md)

~~~mermaid
flowchart LR
    L["Status wording in pinned research files"] --> R["Compare dated scope with exact ADR history"]
    A["Pre-acceptance and accepted ADR blobs"] --> R
    R --> H["Preserve dated evidence"]
    R --> N["Fix current wording or pin a moving link"]
    R --> E["Recover a broken baseline reference and run its two suites"]
~~~

| Disposition | Occurrences | Treatment |
| --- | ---: | --- |
| Live ADR and proposal boundaries in RT-19, RT-22 and RT-23 | 3 | Update present-tense claims and keep specific research choices provisional. |
| Dated baselines in RT-19 MCP and RT-24 replay | 2 | Link to the historical ADR revisions and identify the current decision. |
| RT-19 transaction comparison | 1 | Recover the source baseline, replay its checks, and identify the adopted reconstruction constraint. |
| Historical status within dated comparisons and reviews | 12 | Preserve the original statements. |
| Existing before-and-after explanation | 1 | Preserve the explicit temporal distinction. |

The checker found these 19 occurrences in 1,346 Markdown and MDX files. It screens explicit status phrases and does not classify implicit contradictions or every ADR reference. A research result that needed a different consistency model would still need to be reviewed separately, even if its status wording agreed with this audit. Exact occurrence lines, file hashes and dispositions are retained in the [evidence ledger](ADR-STATUS-REFERENCES-01/evidence.json).

## RT-19 transaction comparison

The published report originally printed `4b253db6f1a098d0f249ec6481a7f68a5b0b4dd6`. Local Git could not resolve that object and the upstream fetch returned `not our ref`. The report's introduction commit `4da3fea5f21b851e385286ecbedd7d8ce378166f` has one parent, `4b253db7152d58d3859e159fbc3f868fbfd28a77`. The parent also matches the reported seven-character prefix and an independent contemporaneous source citation. It contains both prototype suites and reproduces the reported 9 Toolchain tests and 9 Content Store tests. The report now cites the recovered baseline and identifies its basis. The original execution environment and intended full hash were not independently attested. This replay checks the component contracts. The candidate coordinator and journal require separate process-recovery evidence. [Transaction comparison](../../toolchain-and-collaboration/RT-19/RT-19-TRANSACTION-RECOVERY-PROTOCOL-COMPARISON-2026-11-24.md) · [Contemporaneous reference](../../runtime-and-systems/RT-37/RT-37-CORTEX-M3-SYSTICK-GPIO-2026-11-24.md)

## Reproduce

Use Git 2.56.1 and CPython 3.12.14. The [checker](ADR-STATUS-REFERENCES-01/check.py) reads exact archived source files, validates the six corrected occurrences in the review publication `fdc0c642d4c8f37252906ffa4d41b28b02063ecd`, and runs both suites in a temporary export of the recovered parent. The result agrees byte for byte at hash seeds 37 and 91. The diagram was compared with the review and replay flow. Hosted rendering was not tested.

~~~sh
fixture=research/research-management/RT-00/ADR-STATUS-REFERENCES-01
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" > adr-status.json
cmp "$fixture/evidence.json" adr-status.json
~~~
