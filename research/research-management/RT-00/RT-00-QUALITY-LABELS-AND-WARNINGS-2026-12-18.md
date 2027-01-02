# RT-00 — Evidence labels and structural warning disagreements

**Research item:** RT-00, [PLAN §0.2 evidence labels and review rules](../../../PLAN.md#02-establish-research-quality-and-decision-rules)

**Status:** Completed for the selected disagreements and claim-transfer examples

**Outcome:** The proposed claim vocabulary distinguishes the reviewed evidence. A structural warning is a review cue. It misses some meaningful changes and raises some alarms for information already present.

**Decision status:** Recommendation only. The proposed policy and the reviewed architecture questions retain their status and authority.

**Baseline:** `a68387ed99ec2e127311f0b39215622cdfdf34b4` for the collected audits, with report-specific pins in the [receipt](QUALITY-LABELS-2026-12-18/evidence.json)

**Evidence type:** Source review and executable reconciliation, 2026-12-18

## Question and test

Would a structural warning gate correctly distinguish missing claim evidence from different report layouts, and can the [proposed evidence vocabulary](../QUALITY-REVIEW-PROTOCOL.md#2-report-structure-and-conditional-model) represent differences that affect draft transfer? A warning whose allegedly missing information is present, or a report with no warning whose reproduction boundary changes, disproves the first assumption within this cohort.

```mermaid
flowchart LR
    W["Structural warning or zero-warning result"] --> S["Inspect exact report and receipt"]
    S --> C["Record primary evidence class and missing correspondence"]
    C --> M["Map a proposed draft change to exact claims"]
    M --> D["Separate decision by project authority"]
```

The comparison uses the [24-document dispositions](RT-00-QUEUE-TECHNICAL-AUDIT-2026-12-18.md), [eight-claim handoff](RT-00-HANDOFF-TECHNICAL-AUDIT-2026-12-18.md) and [three-report pilot](RT-00-CLAIM-DELTA-2026-12-18.md). It selects concrete disagreements and verifies the exact cited texts and archived warning lists. It gives no population-level sensitivity, prevalence estimate or human-review efficiency result.

## Findings

| Review example | Observed disagreement | Decision-relevant record |
| --- | --- | --- |
| Historical Scenario crosswalk | The checker did not locate question, result or decision boundary sections. The archived text supplies the question in metadata, the single broad-only path in the method, and the limited conclusion in the final paragraph. | One observation about two filename predicates. Its verified scope leaves the subject of Scenario 16 unknown. |
| Analytical cache estimate | The negative-result warning misses the cold-build slowdown control. | Treat the numerical outputs as conditional model results and label the cost shares and hit rates as assumptions. The observed speedup of a deployed implementation remains unmeasured. |
| Durable invocation receipts | The negative-result warning misses the pre-commit rollback trace and the separate-commit ambiguous window. | A bounded native/profile result with a distinct prospective reproduction baseline. Do not infer original SQLite library identity from a later verified snapshot. |
| RT-35 shortlist cutoff | The report produces zero structural warnings. The unchanged executable procedure still fails byte comparison under Python 3.12.12 because the archived receipt embeds 3.12.14. Every other decoded result field matches. | Preserve the failed byte-level comparison and identify the differing version field. Treat the bounded cutoff comparison and host metadata as separate facts. |
| RT-07 observation rewriting | The proof source and archived kernel receipt support one preservation theorem for all terms in the typed expression grammar. The ordinary report structure cannot certify its axiom policy or the source/compiler bridge. | Link theorem, release and axioms as proof evidence. Keep source extraction and compiler correspondence as separate obligations. |
| RT-24 merge contract | The same historical proposal can be read before and after the separate ADR-014 acceptance event. A date or citation by itself cannot grant the proposal the later authority. | Record the candidate requirement, scoped fixture and accepted ADR as separate entries, each with its exact revision and scope. |

Five selected warnings are verified false alarms for presence of the specific content. Some other warnings describe substantive gaps. The token-efficiency note's lack of a matched instrumented workload, for example, limits its cost-saving claims. The method cannot infer outcome validity from the presence of headings and does not turn a correctly detected missing section into a technical defect without reading the claim.

## Scoped recommendation

Retain the warning-first pilot and pair it with an exact claim transfer record whenever research is used to propose a draft change. Preserve one primary evidence class per claim. Add run/check identity, result and correspondence limits where applicable. Evidence sources can then be updated without transferring old support to a new interpretation.

For the open [LL-003 discovery and substitution question](../../../PLAN.md#ll-003--specify-contract-based-analogue-discovery-and-substitution), a future proposal about unique selection would cite RT35-K1 and RT35-K2 in the pinned [cutoff report](../../semantic-representation/RT-35/RT-35-RETRIEVAL-CUTOFF.md). Name the exact proposed draft section and text when a proposal exists, preserve the synthetic catalog boundary, and test a new second match and a pending alternative outside the returned list before extending the rule. Record who authorizes the exact revision and which scope they approve. The present research supports comparing evidence-backed exclusion with full-catalog validation. It supplies no normative wording or accepted change.

An automated checker can ensure a draft-change record contains a revision, stable claim ID and decision pointer. The claim reviewer still needs to judge whether evidence entails the proposed wording. An independent review on representative documents that finds reliable semantic classification and reduced effort could justify stronger enforcement. Reviewer workload and adoption remain unmeasured.

## Reproduce and limits

Use Git 2.54.0 and CPython 3.9.6 or later. The runner verifies frozen report blobs and warning entries, checks source-line witnesses, compares the RT-35 Python metadata and records the already checked proof axioms. It also checks the original review fields. Mermaid source was inspected as text.

```sh
study=research/research-management/RT-00/QUALITY-LABELS-2026-12-18
out=$(mktemp)
python3 -B "$study/check.py" > "$out"
cmp "$study/evidence.json" "$out"
```
