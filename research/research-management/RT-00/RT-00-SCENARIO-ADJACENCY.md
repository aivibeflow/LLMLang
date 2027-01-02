# RT-00 numbered Scenario relations in the adjacency queue

- **Study ID:** rt-00-scenario-adjacency.
- **Parent study:** [corpus-reconciliation](../registry/stage-0.json), RT-00, [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) and [§0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules).
- **Status:** Completed for both pinned numbered Scenario adjacency strata.
- **Decision status:** No decision requested.
- **Baseline:** 075f2166ff03b72d52c67579c9cfebe703611913.
- **Queue checkpoint:** c85c8a892d035670601ee456259013083dc5a555.
- **Evidence type:** Mixed. Exact archived sources, qualitative dispositions, and selected bounded executable observations.

## Problem, scope and hypotheses

The strong-cue review completed its 138 pending pairs and left 494 adjacency-only candidates at the earlier checkpoint. Do any of those candidates between two first-party numbered Scenario reports change the accepted story about shared evidence, and which ones indicate a distinct question or a follow-up? Include every original pending pair with cues exactly equal to adjacency whose two paths start with research/, are outside research/references/, and both have basenames beginning with RESEARCH-SCENARIO- followed by one or more decimal digits and then a non-digit or end of name. Include letter-suffixed scenarios. The primary stratum excludes indexes, third-party references, already addressed strong pairs and later nominations. A second disjoint stratum checks first-party Scenario-to-context edges. Include each original pending adjacency-only pair with exactly one numbered Scenario report and one repository document outside research/references/. Include indexes and archived audits in this stratum. Its question is whether cited context, checklist status or execution support is properly distinguished from the actual Scenario claim. Do not infer a pair from text that never became a candidate. Preserve the original queue.

## Completion criteria and evidence

| Criterion and test | Falsifier | Observed result | Evidence and independent check | Remaining obligation |
| --- | --- | --- | --- | --- |
| SA-01. Rebuild and partition the 494 adjacency-only candidates. Apply both exact scope rules to frozen rows. | A candidate outside the original denominator, an eligible candidate absent from the cohort, an exact-input mismatch or a non-disjoint partition. | Six Scenario-to-Scenario pairs and 77 Scenario-to-context pairs are disjoint and exhaust the stated selector. | The runner verifies the old pair count and source cues and keeps the 411 other ordinals. | Other adjacency candidates and missed cue blocks remain open. |
| SA-02. Classify every eligible relationship with both endpoint markers and exact scope. | An edge is dated or scoped differently from its judgment, an endpoint does not support the stated relation, or an eligible edge has no judgment. | All 83 pairs have a scope judgment. Only two of the 81 distinct endpoint documents changed between the two review pins. | The review binds 36 distinct cue blocks and exact endpoint blobs, titles and status markers. It explains the two changed endpoints below. | Cross-report relationships outside this pair cohort remain open. |
| SA-03. Recompute representative finite results against exact archived receipts and check historical versus current applicability. | A counterexample changes a premise, recomputed counts differ, or archived and later sources differ without an applicability disposition. | Four finite suites pass 27 tests at each pin, with identical fixture bytes. Three independent discriminators agree with the claimed observation scopes. | The receipt preserves test inputs, a current ADR boundary and the distinct before/after Scenario 34 status. | General semantic correctness and production correspondence depend on other evidence. |

## Prior evidence and alternatives

The [frozen relationship ledger](SUPERSESSION-CONTRADICTION-01/pairs.jsonl) was nominated from exact source blocks. The [strong-cue pass](RT-00-STRONG-CUE-QUEUE-CLOSURE.md) adjudicated 138 pending replacement/conflict pairs and left 494 pair candidates with only adjacency cues. Read the Scenario endpoints at the new review pin and their original nomination blocks at the original pin. Running a newer text screen could find additional material but would change this denominator. Counting a link as an adjudication would lose evidence distinctions.

## Definitions and assumptions

An adjacency cue denotes a recorded reference to related work. A refinement adds a discriminating condition or measured result to an older question. A complement answers a different question or uses different premises. Provenance links a claim or summary to its exact support. Navigation routes readers without transferring authority. Synthesis combines options from separate scenarios without establishing them as decisions. The classification applies to the particular relationship and both named pins.

## Method and counts

The [review ledger](SCENARIO-ADJACENCY-01/review.tsv) records the distinct scope of each selected pair as a human judgment. The [evidence receipt](SCENARIO-ADJACENCY-01/evidence.json) binds those ordinal judgments to both endpoint paths and blob digests and to the original 36 cue blocks, including source span hashes. The original pair queue order remains unchanged.

```mermaid
flowchart LR
    A["494 pending adjacency-only pairs"] --> B["6 Scenario-to-Scenario pairs"]
    A --> C["77 Scenario-to-context pairs"]
    A --> D["411 pairs outside both strata"]
    B --> E["Pinned source comparison and judgment"]
    C --> E
    F["Exact fixture replay and independent discriminators"] --> E
```

The three outgoing paths partition the original pending adjacency-only population. The separate strong-cue, unresolved endpoint and unbound block counts are outside this partition. Overall dispositions are 35 synthesis references, 18 complements, 11 contextual navigation links, 11 refinements and eight provenance references.

## Findings and evidence class

| Scenario pair | Observed relation and boundary |
| --- | --- |
| 121 and 122 | Local close recovery assumes a complete statement set; Scenario 122 tests freshness and reinspection under effects. The replay passes eight focused freshness tests at each pin. |
| 62 and 109 | The language optionality comparison is broader than one JSON field. The independent witness has three distinct input states, of which two collapse to the same one-level option. The JSON adapter tests preserve the three states with the appropriate representation. |
| 47 and 110 | Source and ABI evolution questions remain separate from the four old/new wire combinations. An independent explicit-false control stays false under two defaults while an omitted field follows the default. |
| 94 and 112 | A repeatedly enabled but intermittently disabled task can starve under weak fairness for the archived trace. Strong fairness forbids this trace under its stated infinite-repeat assumption. Neither establishes progress for the hosted runtime. |
| 98 and 102 | A depth-three AST coverage fixture and a conservative solver result policy test distinct evidence. Path enumeration success alone cannot justify pruning a solver timeout or untrusted verdict. |
| 95 and 95 Execution | The follow-up validates comparative references and specifies a diagnostic envelope and evaluation design. It does not provide participant evidence or establish an implemented production contract. |

The Python replays cover the close-evidence, optional-presence, schema-default and scheduler-fairness suites. All 27 tests pass at historical verification commit `b808c3a8f984bbc5c175ecf45d61e0e8db7a00bb` and the later review pin. Source and test bytes match across both commits. The independent presence, default and fairness discriminators use basic finite cases without importing those models. Their negative cases distinguish representation collapse, default changes and two fairness predicates. This is bounded observation and model evidence.

Two of the 81 endpoint documents changed between the queue pin and review pin. The research index changed navigation. [Scenario 34](../../formal-verification/RT-07/RESEARCH-SCENARIO-34-SOURCE-TO-QUERY-SEMANTIC-CORRESPONDENCE.md) now credits SCW-31–33 with JSON, Logos interpretation and source-derived CPC binding for the admitted fragment. Its status still marks SCW-34–41 open for checker verdict and acceptance work. The historical README CI citation cannot replace those evidence boundaries. [Accepted ADR-023](../../../draft/adr/023-immutable-components-and-toolchain-compatibility.md) scopes build compatibility to one coherent Toolchain version. The wire comparisons do not imply that production needs cross-version schema negotiation.

## Limitations and remaining work

The 411 other adjacency-only candidates still need source adjudication. The preceding queue also records 379 unbound strong cue blocks and three unresolved endpoint occurrences in two copied OCI blocks. Those are separate block and occurrence counts. The receipt preserves excluded adjacency ordinals so another pass can build a disjoint tranche. These observations say nothing about relationships the earlier screen never nominated or about exact evidence added past the review pin. The replays did not run the native Toolchain, compile the LLVM examples, replay Lean or exercise a hosted scheduler.

## Decision boundary and traceability

This scoped result supplies a partial finding for the parent corpus reconciliation study. It neither changes an architecture decision nor closes the full §0.1 or §0.2 items. An incompatible normative authority statement, a missing exact dependency, an invalid fixture or a stronger checked correspondence claim would reopen the affected judgment. An independent reader has not re-adjudicated all 83 relationships.

## Reproduction and quality review

The [runner](SCENARIO-ADJACENCY-01/check.py) reads exact local Git objects and runs Python standard-library tests. Use Git 2.56.1 and CPython 3.12.14.

```sh
study=research/research-management/RT-00/SCENARIO-ADJACENCY-01
PYTHONHASHSEED=37 python3 -B "$study/check.py" > /tmp/llmlang-scenario-adjacency.json
cmp "$study/evidence.json" /tmp/llmlang-scenario-adjacency.json
```

Hash seeds 37 and 91 agree byte for byte. Q1 passes for exact traceability, Q2 for the inspectable selection and replay method, Q3 for the explicitly bounded source and experimental evidence, Q4 for the falsifiers and independent negative discriminators and Q5 for preserving the accepted and open decision boundaries. The recorded denominator is finite. There are no timing measurements or confidence intervals. The diagram was verified against the receipt counts, without hosted rendering.
