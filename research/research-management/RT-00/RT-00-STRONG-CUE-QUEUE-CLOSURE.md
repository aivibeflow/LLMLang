# RT-00 final adjudication of the frozen strong-cue queue

- **Study ID:** RT-00-STRONG-CUE-QUEUE-CLOSURE.
- **Research item:** [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) and [§0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules), RT-00.
- **Status:** Completed for the 32 remaining pairs in the exact historical strong-cue queue.
- **Decision status:** No decision requested.
- **Original queue:** c85c8a892d035670601ee456259013083dc5a555.
- **Baseline:** ed47c9fde55b0fa52cc119adaf37ef195a5fb6af.
- **Evidence type:** Mixed, source adjudication, Git evidence and bounded executable observations.
- **Outcome:** Supported for the frozen strong-cue pair population.

## Problem, hypotheses and inclusion rules

Can the final tranche account for every unreviewed strong candidate in the finite historical queue, distinguish each disposition from structural discovery, and preserve open broader research criteria? Include every originally pending pair with a replacement or conflict cue not covered by the three previously published tranches. Exclude previously reviewed pairs, adjacency-only pending pairs, uncited strong cue blocks, unresolved endpoints, and claims discovered after the queue checkpoint. The two pins separate the population originally nominated from the later checkpoint used to judge the claims. A strong cue is a recorded replacement or conflict signal. Structural nomination alone does not establish that two documents make incompatible claims.

## Completion criteria and evidence

| Criterion ID and observable test | Expected outcome or falsifier | Observed result | Evidence and independent check | Remaining obligation |
| --- | --- | --- | --- | --- |
| SQ-01. Recover the exact residual from all prior receipts. | The three completed tranches are disjoint and subtract from the 138 original strong pending rows. A missing, duplicated, ineligible or unmatched pair fails the check. | Three disjoint receipts account for 26, 29 and 51 strong pairs. Exactly 32 remained. | The runner recomputes set subtraction and verifies the nominated cue-block digests at the original checkpoint. | 494 adjacency-only pending pairs remain. |
| SQ-02. Give every residual pair a source-pinned scope or archive disposition. | Each of the 32 pairs has an explicit disposition and source markers for both endpoints. A stale decision that is presented as current must be distinguished from dated archive text. | 19 compatible scopes, 10 navigation relationships, two scoped supersession rows with one shared provenance discrepancy, and one chronological extension. | The review ledger records both endpoint markers and the basis of each judgment. The runner binds them to unique source lines and hashes. | Implicit and uncited relationships require additional search. |
| SQ-03. Independently recheck selected historical and current evidence boundaries. | Recompute prior pair/claim denominators, compare a historical and current source status, and replay a small accessible source-level comparison where feasible. A different count, exact input, or observed result reopens its disposition. | Ledger denominators, the refund and transfer arithmetic, historical Boolean fixture routes and both eight-test result-policy runs agree. RT-00 E's old run attribution is internally inconsistent. | The receipt preserves exact inputs, arithmetic totals and negative controls, two source revisions and the conflicting fields. | Live toolchain applicability beyond the checkpoint, raw historical link-run attribution, and untested evidence layers remain open. |
| SQ-04. Preserve a disjoint accounting of the candidate queue and explicitly state unbound observations. | Structural-only pairs, unbound blocks and unresolved endpoints remain outside completed work. Equating a completed strong queue with corpus-wide completion falsifies the claim. | Zero strong pending pairs in this ledger. The 494 adjacency-only pairs, 379 unbound strong cue blocks and three unresolved link occurrences remain in distinct units. | The runner states the complete 671-pair partition and identifies the two copied OCI blocks separately. | The remaining §§0.1–0.2 criteria stay visible. |

## Prior sources and alternatives

This pass follows the earlier corpus inventory and three adjudication receipts linked below. Repeating the heuristic scan at a newer revision would produce different candidates and would leave the original subtraction unverified. Using only report summaries would miss ambiguous pins and local differences in scope.

## Definitions and assumptions

An unordered pair is identified by its two paths in the frozen ledger. A historical cue block is identified by its source blob, inclusive line span and exact text hash. A scope judgment compares the relevant assertions at the later pin and leaves the original cue and context intact. Compatibility means the statements can hold together at their stated scopes. Chronological extension changes the later reported measurement or coverage without rewriting the prior observation. Scoped supersession retires a particular status or mechanism within its stated bounds. Navigation cites evidence without adding a statement of its own.

## Method and evidence boundaries

The original [cue inventory](RT-00-CORPUS-SUPERSESSION-CONTRADICTION.md) preserves 767 source blocks and 671 candidate pairs. Of those pairs, 13 already had scoped dispositions, 26 matched previously reviewed endpoint blobs, and 632 were pending. The pending pairs divide into 138 with a replacement or conflict cue and 494 with adjacency cues alone. Subtract the completed [plan authority](RT-00-PLAN-AUTHORITY-RELATIONSHIPS.md), [runtime gate](RT-00-RUNTIME-GATE-RELATIONSHIPS.md) and [verification boundary](RT-00-VERIFICATION-BOUNDARY-RELATIONSHIPS.md) receipts in that order. Their pair sets are disjoint. The 32 rows covered here complete the original 138-pair strong population.

```mermaid
flowchart LR
    A["671 original candidate pairs"] --> B["632 originally pending"]
    A --> C["39 originally reviewed or matched"]
    B --> D["138 pending pairs with strong cues"]
    B --> E["494 adjacency-only pending pairs"]
    D --> F["106 pairs in three published tranches"]
    D --> G["32 final dispositions"]
    H["Exact source markers and selected observations"] --> G
```

The diagram shows pair counts. A separate block population contains 379 strong source blocks without an endpoint nomination and three unresolved link occurrences across two copied OCI source blocks. Those occurrences name the omitted `layer.md`. This is a copied snapshot completeness issue. Do not add block or occurrence counts to the pair totals. A broader semantic search could establish relationships the original cues did not nominate. A fresh lexical scan would answer a different question and would not verify the three prior sets against this queue.

## Material findings and open evidence

The [32-row review ledger](STRONG-CUE-QUEUE-CLOSURE-01/review.tsv) records scope and source markers for every disposition. The [machine receipt](STRONG-CUE-QUEUE-CLOSURE-01/evidence.json) gives original cue coordinates, endpoint markers and their exact Git source identities. Row numbers refer to the original [pair ledger](SUPERSESSION-CONTRADICTION-01/pairs.jsonl).

- **Historical link audit, rows 479 and 567.** The earlier [RCA-03 pending status](../RESEARCH-CORPUS-AUDIT-2026-11-20.md#13-current-corpus-local-link-and-anchor-audit--2026-11-21) gives way to reported offline audit coverage. The [RT-00 E report](RT-00-E-GLOBAL-LINK-AND-ANCHOR-AUDIT-2026-11-21.md) assigns different merge refs to the 256-document scan in its header and §1, and gives 2,891 occurrences in §2 versus 2,890 in §6. §7 separately reports a 288-document rerun and confines all 82 reported errors to external snapshots. The present clone lacks the named merge-ref objects and this study did not reacquire the raw workflow artifacts. The exact attribution of the earlier count remains unresolved. Neither historical report supplies current external URL or snapshot completeness evidence.
- **Resource and ledger claims, rows 367 and 388.** Recompute the [T16 refund](../../language-design/RT-01/RT-01-T16-PARTIAL-REFUND.md) credit at each prefix by subtracting the previous cumulative floor-rounded entitlement from the new one. The tracked reference agrees on all 32,193 partitions and 145,152 prefix steps. The two alternative policies disagree at 58,732 and 25,294 steps, giving falsifying controls for conflating the policies. Recompute [T51](../../language-design/RT-01/RT-01-T51-OVERLAPPING-WRITERS.md) from an independent debit/credit formulation across the 4,608 ordered histories and 9,216 saved receipts. These checks use archived observations. They do not rerun the original native server, Boogie, or overlapping SQLite transactions. Production and unrestricted scheduling claims still need their own evidence.
- **Boolean path claims, rows 480 and 518–520.** Independent enumeration yields `FF` and `TT` for the [repeated marker](../../semantic-representation/RT-06/RESEARCH-SCENARIO-99-REPEATED-PATH-PREDICATES.md), and `FF`, `FT` and `TT` for [`x` followed by `x or y`](../../semantic-representation/RT-06/RESEARCH-SCENARIO-101-SOLVER-VS-TRUTH-TABLE-PATHS.md). The [Scenario 102 policy](../../semantic-representation/RT-06/RESEARCH-SCENARIO-102-SOLVER-UNKNOWN-AND-SOUND-PATH-PRUNING.md) source and tests have identical blobs at `b808c3a8f984bbc5c175ecf45d61e0e8db7a00bb` and the review checkpoint. Both fresh standard-library test runs pass eight cases. This preserves the scoped result-policy observation and leaves solver trust and general source-to-path correspondence open.
- **Corpus screen chronology, rows 559, 560 and 580.** The earlier ledger contains 535 nominations. The later delta records 623 and 683 nominations at its two exact checkpoints. The continuation starts at that 683-pair checkpoint, adds 97 nominations without removals, and reviews seven. The independent denominators explain the change to 780 without redefining the older results. The distinct 95-row cue review concerns a subset of the first 535 nominations.

## Limitations

Resolve the archival provenance discrepancy if the raw historical workflow artifacts become available. The original queue also cannot establish semantic closure for implicit relationships, current corpus additions, stale and copied external material or reports whose material claims remain outside the examined cohorts. The machine checks bind sources and observations. Human reading supplies the semantic disposition of each exact pair.

## Decision boundary and traceability

This result narrows §0.1 relationship review and §0.2 claim reconciliation to an exact completed queue stratum. Keep the broader PLAN criteria open. The selected evidence changes no specification, ADR or live verification recommendation. A source mismatch, reassigned historical run or independently reproduced contradictory observation would reopen the relevant findings.

## Reproduction and quality review

Use Git 2.56.1 and CPython 3.12.14. The [runner](STRONG-CUE-QUEUE-CLOSURE-01/check.py) reads narrow inputs at exact Git addresses. It does not rerun the heuristic scanner. In an isolated sparse worktree or an existing checkout holding the study files and pinned objects, run from the repository root:

```sh
study=research/research-management/RT-00/STRONG-CUE-QUEUE-CLOSURE-01
PYTHONHASHSEED=37 python3 -B "$study/check.py" > /tmp/llmlang-strong-cue-evidence.json
cmp "$study/evidence.json" /tmp/llmlang-strong-cue-evidence.json
```

Seeds 37 and 91 produce identical bytes. Counts are exact for these finite receipts. No performance measurements or uncertainty estimates apply. Review coordinates and classifications are machine-readable in the ledger and receipt. The diagram was checked against those counts. Hosted diagram rendering was not exercised.

Q1 passes for exact source traceability, with the ambiguous historical link-run identity recorded as unresolved. Q2 passes for the inspectable selection and replay method. Q3 passes for the stated evidence classes, distinguishing source adjudication, archived observations and fresh test execution. Q4 passes for explicit falsifiers, the two refund alternatives, and the unresolved attribution used as a counterexample to silently equating the run pins. Q5 passes for retaining the open PLAN criteria and decision boundaries. An independent second reading of all 32 judgments has not been performed.
