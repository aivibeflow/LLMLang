# RT-00 source correspondence and archival verification boundaries

- **Study ID:** RT-00-VERIFICATION-BOUNDARY-RELATIONSHIPS.
- **Research item:** [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) and [§0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules), RT-00, RT-07, RT-32, RT-33 and RT-36.
- **Status:** Completed for the selected tranche.
- **Outcome:** Reviewed 51 pairs. Scoped source-binding work is recorded in the Scenario 34 body despite its stale overview, and Scenario 32 still describes its historical CI as current. Full verdict trust and acceptance remain open.
- **Baseline:** `a8e39b3b93aea8b4dde7aded2c316946b741ad01`.
- **Evidence type:** Exact source review and executable scoped retrospective replay.
- **Decision status:** No decision requested.
- **Updated:** 2026-12-19.

## Problem and hypotheses

Can later verification reports fulfill a narrow source-to-query criterion while leaving a stronger wrapper or checker acceptance criterion open? This tranche compares linked sources whose roles include process-level tests, typed source correspondence, proof and artifact checking, research synthesis, and adopted authority. It asks which live statements are stale and whether a chronological or evidential distinction resolves apparent disagreement.

## Completion criteria and evidence

| Criterion ID and observable test | Expected outcome or falsifier | Observed result and scope | Evidence link and independent check | Remaining work and next test |
| --- | --- | --- | --- | --- |
| VB-01. Select from the remaining strong pair queue by declared technical blocks. | The cohort reconstructs after removing both earlier tranches. A wrong source block, a repeated prior pair, or a missing endpoint disproves the result. | **Met.** The 83 pending strong pairs yield 51 adjudications from three groups. | [Exact selection and endpoint dispositions](VERIFICATION-BOUNDARY-RELATIONSHIPS-01/evidence.json). The runner verifies prior receipt digests, rehashes the source blocks at the original queue checkpoint and binds every reviewed endpoint at the new pin. | Inspect the remaining 32 strong pairs and other pending strata separately. |
| VB-02. Replay the Scenario 29 historical process fixture. | The archived source blobs yield 15 passing fake-executable tests. A failure, changed pin, or execution of a real solver would invalidate this stated replay. | **Met within scope.** 15/15 passed from source snapshot `2c7f3d1035a86fe10d90c038adc71775db5549fa`. | [Historical provenance ledger](../../quality-audit/2026-11-23-publication-provenance.json) and [fresh replay evidence](VERIFICATION-BOUNDARY-RELATIONSHIPS-01/evidence.json). The runner checks both recorded Git blob IDs and reconstructs a scratch tree with only those two files. | The original execution identity remains unverified. Real solver–checker interoperability requires its own fixture and result. |
| VB-03. Distinguish current source-correspondence status from verdict and acceptance gates. | The exact proof source, archived fixture and theorem reports support the checked subgoals. A pin, fixture sort or theorem mismatch would falsify that boundary. | **Met for documentary and artifact consistency.** SCW-29–33 are checked in the report. SCW-34 and SCW-35–41 remain open. Two JSON fixtures retain Int and Bool factor sorts. | [Scenario 34 §7.6](../../formal-verification/RT-07/RESEARCH-SCENARIO-34-SOURCE-TO-QUERY-SEMANTIC-CORRESPONDENCE.md#76-qf_lia-admissibility-and-external-wirechecker-boundary), [typed JSON report](../../formal-verification/RT-07/RT-07-TYPED-JSON-CORRESPONDENCE.md), [program bridge](../../formal-verification/RT-07/RT-07-LOGOS-PROGRAM-ASSUMPTIONS-2026-11-24.md) and [checked artifact identities](VERIFICATION-BOUNDARY-RELATIONSHIPS-01/evidence.json). The replay independently checks named source declarations, both JSON envelopes and the retained axiom logs. | Recheck the preserved verdict trust premise and run the dedicated proof/negative-fixture CI before broader acceptance. |
| VB-04. Distinguish accepted decision texts from dated status and companion evidence. | ADR-014 changes from Proposed to Accepted while ADR-017 limits accepted JSON exchange to MCP-facing objects. An opposite pinned text or broader accepted scope falsifies this disposition. | **Met.** ADR-014 changes at `7bfb1d878fafc70600222c45443b1b8ebe990eb0`. ADR-017 preserves a separate repository canonicalization decision. | [ADR-014](../../../draft/adr/014-git-semantic-merge.md) and [ADR-017](../../../draft/adr/017-mcp-agent-object-format.md). The runner reads three ADR-014 versions and the current ADR-017 scope independently of historical wording. | Adjudicate any later accepted encoding or policy change against its exact successor decision. |
| VB-05. Keep higher-level checker acceptance and full corpus reconciliation visible. | Closure needs the full verdict rule evidence, dependency trust and remaining scope/negative coverage, and dispositions for all relevant corpus candidates. | **Unmeasured by this tranche.** The existing checker and corpus gates stay open. | [Scenario 34 §7.7](../../formal-verification/RT-07/RESEARCH-SCENARIO-34-SOURCE-TO-QUERY-SEMANTIC-CORRESPONDENCE.md#77-adversarial-validation-and-ci) and the [pending pair queue](SUPERSESSION-CONTRADICTION-01/pairs.jsonl). | Verify SCW-34 against exact Logos rules and pinned dependency trust, then exercise SCW-35–41 and the remaining candidate comparisons. |

## Prior art and alternatives

The [corpus relationship audit](RT-00-CORPUS-SUPERSESSION-CONTRADICTION.md) preserved a structural candidate queue rather than assuming semantic equivalence from a citation. The [first](RT-00-PLAN-AUTHORITY-RELATIONSHIPS.md) and [second](RT-00-RUNTIME-GATE-RELATIONSHIPS.md) targeted tranches reviewed 26 and 29 disjoint pairs. This tranche reuses those exact completed ledgers. A fresh broad screen could change recall or produce new candidate pairs, while the present question concerns the already enumerated pairs. Rebuilding the external checker would support its execution provenance but would not settle whether two archived reports made equivalent claims.

## Scope, method and assumptions

The selection retains every still-pending strong candidate nominated by the listed groups of source blocks in the original `c85c8a89` occurrence ledger. Block IDs and prior pair exclusions are recorded in the receipt. The grouping was declared by technical subject and authority; it carries no statistical sampling claim.

| Source-block group | Reviewed pairs | Subject |
| --- | ---: | --- |
| Query correspondence | 31 | Scenario 29–34 lineage, declaration contexts, associated source or audit records |
| Decision authority history | 10 | Proposed and accepted Git authority, MCP JSON scope, historical summaries |
| Verification evidence layers | 10 | Dafny caller/provider evidence, proof composition, LLVM and Rust companions, replay and cache scope |
| **Total** | **51** | **Out of 83 pending strong pairs** |

```mermaid
flowchart LR
    Q["Frozen strong pair queue"] --> E["Remove 55 earlier dispositions"]
    E --> T["Select 51 exact nominations in three subject groups"]
    T --> L["Read current and archived endpoint claims"]
    L --> P["Replay historical fake-process checks"]
    L --> S["Bind current source and retained theorem reports"]
    L --> A["Compare pinned decision history"]
    P --> R["Record distinct evidence classes and dispositions"]
    S --> R
    A --> R
    E --> U["Retain 32 unreviewed pairs"]
```

The diagram separates the experiment on historical process source from the documentary checks on current applicability. The main source checkpoint is `a8e39b3b93aea8b4dde7aded2c316946b741ad01`. At the separate applicability checkpoint `caca483f3b6f4c827556fcd5c0e981ccb2e6c29e`, the six selected primary Scenario, Lean and ADR paths have the same bytes. No statement is made about later edits or the other files in that tree. The historical test replay uses an isolated worktree with the earlier tracked ledgers and a separately constructed two-file scratch directory from the pinned Scenario 29 source snapshot.

## Results and evidence classification

| Claim ID | Observation and evidence class | Scope and falsifier |
| --- | --- | --- |
| VB-R1 | **Historical executable replay.** Scenario 29's fake adapter tests pass all 15 cases and preserve the distinction between an external checker report and a proven claim. | [Scenario 29](../../formal-verification/RT-07/RESEARCH-SCENARIO-29-VERIFIED-PROOF-CHECKER-AND-ENCODER-VALIDATION.md) and the exact historical sources. Treating this result as a real cvc5/Logos check would change the experimental subject. |
| VB-R2 | **Chronological source observations.** Scenario 30's source-only statement precedes the compiled parser bridge in Scenario 33. Scenario 31 now distinguishes its initial design from the typed successor. Scenario 32's header still describes pinned CI as running for the current revision, while its own §9 describes the compiled implementation and exercised CI comparison. | [Scenario 31](../../formal-verification/RT-07/RESEARCH-SCENARIO-31-STRICT-QF-LIA-PROFILE.md), [Scenario 32](../../formal-verification/RT-07/RESEARCH-SCENARIO-32-CANONICAL-TYPED-RELATIONAL-QUERY-IR.md) and [Scenario 33](../../formal-verification/RT-07/RESEARCH-SCENARIO-33-CPC-PARSER-STATE-BINDING.md). Date the Scenario 32 status or point to the bounded successor. An exact workflow showing an actually running current-revision job would be a different claim and require its own pin. |
| VB-R3 | **Source and retained theorem observation.** The Scenario 34 header says JSON correspondence and source-derived CPC binding remain open. The body records SCW-31 through SCW-33 as checked for exact accepted Int/Bool envelopes, validated binding shapes and ordered assumptions. The broader trust composition remains open. | The retained JSON acceptance theorems characterize an accepted decode; they do not assert that every admitted source round-trips successfully. The accepted-assumptions result requires its wire and valuation premises. A relevant rejected fixture, missing bridge proof, or fuller approved verdict-soundness evidence would change the corresponding claim. |
| VB-R4 | **Accepted decision with historical comparison.** ADR-014's prior Proposed status is correct for the dated record and superseded for present authority. ADR-017's Accepted status applies to agent-facing MCP SPG-object exchange. | The [historical cross-cutting review](../RESEARCH-CORPUS-CROSS-CUTTING-ALIGNMENT-REVIEW-2026-11-20.md) preserves prior context. Git serialization and content hashing would require a decision with that scope; a nearby mention of JSON does not supply it. |
| VB-R5 | **Document and evidence-role review.** The Dafny synthesis, LLVM preservation study and generated Rust owned-result results retain distinct sources, targets and assumptions. Checked terms, runtime checker verdicts, exact source attribution and evidence-policy receipts cannot substitute for one another. | [Dafny relationship study](RT-00-B-14-DAFNY-RELATIONSHIP-REVIEW-2026-11-25.md), [duplicate/supersession review](RT-00-B-04-CORPUS-DUPLICATE-AND-SUPERSESSION-AUDIT-2026-11-21.md) and the [pair-level adjudications](VERIFICATION-BOUNDARY-RELATIONSHIPS-01/evidence.json). Similar archived summaries were read in scope. No new native run would resolve their editorial linkage. |

### Negative results and remaining scope

The selected pairs expose stale overview wording rather than competing accepted semantics. Scenario 34 can state the bounded results for SCW-31–33 without claiming that public verdict soundness or the acceptance suite has passed. The earlier process replay returning `CHECKER_REPORTED_CORRECT_UNBOUND` is a negative boundary case: a result status without source-bound proof identity does not justify the corresponding source claim. Archived status reports describe their original source revision even when the current checkpoint has advanced.

## Reproduction and quality-gate review

**Fixture:** the exact source pins, prior machine-readable ledgers and [manually scoped review input](VERIFICATION-BOUNDARY-RELATIONSHIPS-01/review.json). The [receipt](VERIFICATION-BOUNDARY-RELATIONSHIPS-01/evidence.json) records every source read, the two JSON factors and axiom reports, and all 51 pair dispositions.

**Tool versions:** Git 2.56.1 and CPython 3.12.14 on Linux.

**Expected output:** the [runner](VERIFICATION-BOUNDARY-RELATIONSHIPS-01/check.py) exits 0 when the exact pinned selection, archived sources, and fresh isolated tests reproduce the recorded evidence byte for byte.

```sh
study=research/research-management/RT-00/VERIFICATION-BOUNDARY-RELATIONSHIPS-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --verify "$study/evidence.json" || exit 1
done
```

Q1 traceability, Q2 inspectable method, Q3 scoped evidence classification, Q4 falsifiers and Q5 decision boundary pass for this tranche. The historical fake adapter was rerun; the retained Lean theorem and axiom logs were inspected and were not executed afresh. No separate human approval or hosted Mermaid rendering was performed. The diagram tracks the selection and evidence checks.

## Limitations, traceability and decision boundary

The original strong-cue queue retains 32 unreviewed pairs after these three tranches. The other candidate strata remain open. Scope differences and date qualifiers explain these judged pairs but do not prove semantic consistency of the entire corpus. A current checked Logos rule-to-verdict theorem with an applicable trust disposition, followed by the required acceptance fixtures and CI evidence, would support reassessing SCW-34–41. No draft decision or acceptance checkbox is changed by this tranche.
