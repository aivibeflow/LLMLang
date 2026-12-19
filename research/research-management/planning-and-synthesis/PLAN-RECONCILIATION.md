# Research plan reconciliation and remaining evidence

This reconciliation binds the [research plan](../../../PLAN.md) at `f2aacb1349c6acb4c5b099ae87ce4bbe84791424` to its scoped reports, independent checks and unresolved evidence. Its purpose is to complete the audit and recommendation deliverables while preserving real gaps in the research programme. It distinguishes plan items already checked at the pinned revision, bounded investigations with a wider remaining claim, externally dependent observations, and the three reporting deliverables completed in this change.

```mermaid
flowchart LR
    P["Pinned plan checklist and research register"] --> R["Follow exact experiment and review links"]
    R --> B["Record scoped results and open premises"]
    A["Accepted ADR and RFC input blobs"] --> C["Cross-check the feature audit and recommendations"]
    B --> C
    C --> H["Keep unresolved questions and external studies visible"]
```

The [scoped disposition inputs](PLAN-RECONCILIATION-01/open-items.json) identify evidence and remaining work. The [machine reconciliation](PLAN-RECONCILIATION-01/evidence.json) preserves all 79 pinned checkbox entries, heading, line and scope. Of those, 62 already had a checked status. The other 17 contain five broader technical claims, nine external-evidence studies and three final synthesis deliverables. The [feature audit](FEATURE-COMPATIBILITY-AND-FEASIBILITY-AUDIT.md) assesses all 144 registry entries, 18 pairs and 26 groups. The [architecture recommendations](ARCHITECTURE-RECOMMENDATIONS.md) explain the trade-offs and tests that could change the guidance for every one of the 29 numbered open design questions. The [parsed comparison](PARSED-PROFILE-PUBLICATION-COMPARISON.md) uses the same finite source workload and exact publication cases for four policy bundles. It cannot rank fully implemented candidate languages in the absence of shared performance, interoperability, evolution and usability evidence.

## Remaining studies and premises

| Plan scope | Work present and next missing evidence |
| --- | --- |
| §0.1 corpus relationships | Exact inventory, citation reachability, selected duplicate/supersession judgments and bilingual gap checks are present. The corpus still needs broader semantic contradiction and claim-level comparison. Some public and configured external sources were unavailable on the audited route. [Relationship delta](../RT-00/RT-00-RELATIONSHIP-DELTA-REVIEW.md) · [Citation reachability](../RT-00/RT-00-CORPUS-CITATION-REACHABILITY.md) |
| §0.2 all material claims | The two historical review cohorts and scoped current claim audits are retained. They do not cover every claim in 1,325 research documents. Some original-run material remains unavailable; new executions retain their separate chronology. [Continuation cohort](../RT-00/RT-00-CONTINUATION-CLAIM-REVIEW.md) · [Independent handoff](../RT-00/RT-00-HANDOFF-CLAIM-REVIEW.md) |
| §1.3.2 source-to-verifier correspondence | Refuted, unknown, unsupported, conditional and tool-error dispositions are distinguished. The proof-field experiment uses two renderers and two Lean versions. Full production source-to-backend applicability and renderer integration remain missing. [Toolchain verdicts](../../formal-verification/RT-36/RT-36-TOOLCHAIN-VERDICT-REPLAY.md) · [Proof-field matrix](../../formal-verification/RT-32/RT-32-PROOF-FIELD-REPLAY.md) |
| §2.6 Dafny | All five Dafny cases and fault variants were checked with both solvers. LLMLang P01 overlap and the P02–P05 Lean/native boundaries supply bounded evidence. Full source-level proof correspondence and matched live-agent guidance remain open. [Dafny reference](../../formal-verification/RT-07/RT-07-DAFNY-ACCEPTANCE-CORPUS.md) · [Actual P01 source](../../formal-verification/RT-07/RT-07-DAFNY-P01-NATIVE-OVERLAP.md) · [P02–P05](../../formal-verification/RT-07/RT-07-DAFNY-TRANSFER-BOUNDARIES.md) |
| §7.5 pricing and contract-only pilots | T01–T04 reference and defect preflights, 14 frozen role setup packages, and the A–F scoring rehearsal run. Independent live participants, sealed evaluation material, resources and blinded results are absent. The 690 public design cells count as planned possibilities; they do not count as executable sealed trials. [Pricing preflight](../../language-design/RT-01/RT-01-PRICING-PILOT-PREFLIGHT.md) · [Contract-only and A–F](../../language-design/RT-01/RT-01-CONTRACT-STUDY-HARNESS.md) · [Variant protocol](../../../agent-test-tasks/VARIANTS.md) |
| §7.5 formal pilots | T33 native finite transitions, T42 typed copy and T51 native/SQLite/TLC composition are scoped qualifications. A checked source-to-model translation and linearization for T33's shipped runtime, broader native memory correspondence for T42, and further formal source integration remain open. [T33](../../language-design/RT-01/RT-01-T33-NATIVE-TRANSITIONS.md) · [T42](../../language-design/RT-01/RT-01-T42-TYPED-COPY-REPLAY.md) · [T51](../../language-design/RT-01/RT-01-T51-JOINT-LEDGER.md) |
| §7.8–7.9 context, syntax and assistance | Same-revision context recovery, controlled failure attribution, independent build checks and fixed-output tool comparisons are present. Live success, token use, review effort and causal tool/syntax differences are unmeasured. [Context replay](../../toolchain-and-collaboration/RT-14/RT-14-PINNED-CONTEXT-REPLAY.md) · [MCP attribution](../../language-design/RT-31/RT-31-ATTRIBUTION-CAPTURE-LIMITS.md) |
| §4.1 live generation | Real SGLang frontend and DSPy selection tests use scripted outputs. vLLM/SGLang cold/warm request accounting is reproducible on a loopback self-test. No matched live runtime and pinned checkpoint pair ran on the current host. [SGLang](../../language-design/RT-01/RT-01-SGLANG-FRONTEND-REPLAY.md) · [DSPy](../../language-design/RT-01/RT-01-DSPY-INSTRUCTION-REPLAY.md) · [Engine protocol](../../language-design/RT-01/RT-01-ENGINE-PREFIX-TRACE.md) |

The result is a complete index of the pinned checklist and its recorded evidence, including the distinct engineering checklist in §8.1. A checked plan row records its scoped evidence, not whole-language correctness. Record architecture suggestions in the research register and leave decision status in §9.1. The [§8.3 dependency table](../../../PLAN.md#83-external-evidence-and-approval-dependencies) permits bounded reports with missing external premises visible. It does not convert missing commercial model access, native target execution, authorizations or independent review into a successful observation.

## Verification

The [reconciliation script](PLAN-RECONCILIATION-01/check.py) checks all checklist links for local target existence, the explicitly reviewed open sources, recommendation coverage of the 29 exact LL items, and the accepted states of nine cited ADRs. It also verifies that the current copies of these ADRs and the RFC match their corresponding pinned inputs. ADR-014 deferrals for remaining representation, graph merge, recovery and performance work remain scoped in the recommendation. The machine receipt records bibliography and exact relevant inputs from the pinned tree. The two Python hash-seed executions matched under Git 2.56.1 and CPython 3.12.14. Mermaid source was inspected against the reporting paths. Hosted rendering and review of every linked document's entire contents remain open.

```sh
fixture=research/research-management/planning-and-synthesis/PLAN-RECONCILIATION-01
PYTHONHASHSEED=37 python3 -B "$fixture/check.py" > plan-reconciliation.json
cmp "$fixture/evidence.json" plan-reconciliation.json
```
