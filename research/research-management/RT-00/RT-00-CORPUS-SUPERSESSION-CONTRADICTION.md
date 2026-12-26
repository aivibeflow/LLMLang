# RT-00 corpus supersession and contradiction reconciliation

- **Research item:** [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus), RT-00.
- **Status:** Completed for cue collection, classification of the 90 strong cue blocks with nominated targets, and substantive review of 14 clusters.
- **Outcome:** Two live documentation discrepancies remain visible within the selected scopes. The selected technical studies retain distinct evidence roles. The machine ledger preserves 632 pending document pairs and unbound cue blocks.
- **Baseline:** `c85c8a892d035670601ee456259013083dc5a555`.
- **Evidence type:** Executable structural scan, scoped source review, and independent checks of selected source and receipt claims.
- **Decision status:** No decision requested.
- **Updated:** 2026-12-19.

## Problem and existing evidence

The [previous replacement/conflict review](RT-00-REPLACEMENT-AND-CONFLICT-CUE-REVIEW-2026-11-25.md) read 95 candidate pairs on a smaller tree. The [continuation](RT-00-RELATIONSHIP-CONTINUATION-REVIEW.md) found predecessor links its screen could miss, and the [cue expansion comparison](RT-00-RELATIONSHIP-CUE-EXTENSION.md) quantified the cost of broader wording. The current task is to keep an exact candidate queue across the whole new tree, distinguish report relationships from language inside a fixture or quoted audit, and identify the affected decisions when a dated statement is read as current.

A **scoped supersession** is a replacement of a specified claim, status or section by a successor with matching subject and authority. A **direct contradiction** would require the same subject, scope, assumptions, evidence role and time with incompatible propositions. A **status discrepancy** can instead arise when live wording retains an earlier state or when a file fails to distinguish its original date from its later implementation. Complementary studies may share a workload or dependencies while addressing different properties.

## Scope, method and alternatives

The scan streams every tracked research Markdown and MDX document from the pinned Git tree. A rendered inline block is the unit of cue collection. Link endpoints resolve within that tree or, for explicit forty-character LLMLang GitHub blob links, against the exact local historical object. Strong blocks can also nominate a uniquely resolved literal Scenario or ADR ID. An ordinary nomination uses the source document and a cited endpoint. A strong block with two to four eligible destinations also nominates their pair as a co-citation. The ledger binds each block to its exact source span and digest, and records the endpoints, their revisions and cue words. An English replacement or conflict term puts a block in the **strong** stratum. An **adjacency** cue suggests predecessor, follow-up or replay scope.

The structural parser handles ordinary inline and reference-style links, including references split across source lines, and excludes fenced examples. It does not parse every MDX expression or foreign-language cue, derive prose entailments, or require detection of a sentence linking two independently named concepts. The source annotation step reads each of the 90 strong blocks that has an endpoint nomination and classifies what the cue discusses. The deeper review reads pinned endpoint passages and records the narrower proposition being compared. The ordered queue preserves candidate pairs outside that review. A separate carry-forward field identifies earlier review rows whose current endpoints still have the exact earlier blob IDs.

```mermaid
flowchart LR
    T["All research documents at pinned Git tree"] --> B["Rendered prose blocks and exact endpoints"]
    B --> C["Replacement, conflict and adjacency cues"]
    C --> Q["Candidate pairs and unbound blocks"]
    C --> R["Read all 90 strong blocks with nominated endpoints"]
    P["Previous reviews and explicit new scope comparisons"] --> J["Adjudicate 14 clusters against pinned passages"]
    R --> J
    J --> L["Document findings and retain pending pair rows"]
    Q --> L
```

An all-pairs wording comparison can find duplicate passages but misses replacements expressed in different words. A broad link graph can recover generic navigation but leaves the intended relation unspecified. A stable source excerpt and endpoint tuple make this queue auditable at lower review cost. A score alone would still collapse negation, technical terms, quoted historical wording and actual replacements. The synthetic control confirms this distinction: a reference-style link with “does not supersede” is nominated, without an automatic supersession disposition, and a matching link inside fenced code is excluded.

## Corpus results

| Observation at the pin | Count |
| --- | ---: |
| Research Markdown and MDX documents | 1,544 |
| Retained cue blocks | 767 |
| Block marks for adjacency / conflict / replacement | 313 / 277 / 199 |
| Strong blocks with target nominations, including unresolved destinations | 90 |
| Strong blocks with no eligible target nomination | 379 |
| Unresolved target occurrences | 3 |
| Candidate document pairs | 671 |
| Candidate pairs with a scoped disposition from this pass | 13 |
| Candidate pairs with an earlier review and both exact endpoint blobs unchanged | 26 |
| Pending candidate pairs | 632 |
| Pending candidate pairs with a replacement or conflict cue | 138 |

Categories can overlap within one block or pair. The three unresolved target occurrences arise on two copied OCI blocks referring to omitted `layer.md` paths. The actual 90 strong-block readings are 33 first-party document relationships, 28 navigation or audit-context references, 27 technical/fixture uses, and two third-party snapshot cases. A first-party relationship may state bounded replacement, explicit complementarity, or a cited historical distinction. It does not automatically retire any document.

The scope review covers 21 pairs across 14 clusters, including eight pairs outside the new cue queue. Exact endpoint comparison rather than lexical screening found the terminology issue. The scanner recovers two of four [earlier controls](RT-00-B-13-KNOWN-RELATIONSHIP-CONTROLS-2026-11-25.md) and three of the four [previous explicit omissions](RT-00-RELATIONSHIP-CONTINUATION-REVIEW.md#reviewed-relationships). These controls do not estimate corpus-wide recall. They show that even this broader search misses a real predecessor link and an adjudicated partial survey replacement. The [legacy register](RT-00-B-06-UNIFIED-CONTRADICTIONS-AND-UNRESOLVED-REGISTER-2026-11-21.md) retains all 41 historical rows. Fourteen now link to scoped evidence in this study, without substituting present-day outcomes for their original statuses.

## Material relationships reviewed

| Scope | Disposition at the exact checkpoint |
| --- | --- |
| Implementation identity | [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) is accepted and uses `ImplHash`. [PLAN §1.2](../../../PLAN.md#12-semantic-identity-hashes-and-canonical-encoding) directs new material to that spelling. The [RT-06 dependency index](../../semantic-representation/RT-06/SEMANTIC-DEPENDENCY-INDEX.md) still says the Plan leaves it unresolved, and the [RT-03 candidate semantics](../../language-design/RT-03/CORE-LANGUAGE-SEMANTICS.md) still uses `ImpHash` for concrete implementation identity. Update those live passages when revising them and retain dated terminology findings. The accepted decision does not adopt every candidate identity schema. |
| Git representation | The [older report](../../toolchain-and-collaboration/RT-15/GIT-SEMANTIC-REPOSITORY.md) explicitly routes current architecture to the [focused report](../../toolchain-and-collaboration/RT-15/GIT-REPRESENTATION-AND-SEMANTIC-MERGE.md). [ADR-014](../../../draft/adr/014-git-semantic-merge.md) supplies accepted Git reconstruction authority. This replaces the authoritative external-KV proposal within that role. Other surveyed alternatives retain their historical use. |
| Wire compatibility | [Scenario 134](../../packages-and-ecosystem/RT-18/RESEARCH-SCENARIO-134-WIRE-SCHEMA-EVOLUTION-INTEROPERABILITY.md) is an external format comparison. [ADR-023](../../../draft/adr/023-immutable-components-and-toolchain-compatibility.md) supplies the same-build/internal-component boundary. Treating the matrix as a cross-version internal requirement would exceed that scope. |
| Typed proof path | [Scenario 31](../../formal-verification/RT-07/RESEARCH-SCENARIO-31-STRICT-QF-LIA-PROFILE.md) still says “no code changes yet” before describing its implemented typed IR. Date or mark the introduction as the initial status. Scenarios 32 and 33 supersede the text-oriented representation and the wrapper sketch within scope. The restricted formula profile and remaining correspondence questions stay applicable. |
| Seven versus eight tests | The [current Scenario 102 report](../../semantic-representation/RT-06/RESEARCH-SCENARIO-102-SOLVER-UNKNOWN-AND-SOUND-PATH-PRUNING.md) describes eight result-policy cases. Independent Python AST inspection confirms eight result-policy and three separate SymPy test methods. The [later reproduction](RT-00-C-SCENARIO-102-RESULT-POLICY-REPRO-2026-11-23.md) preserves the seven-test historical observation with unknown original input provenance. |
| Source clarifications | The [provenance fixture](../../language-design/RT-02/RT-02-CLAUSE-PROVENANCE-AUTHORITY-2026-11-25.md) distinguishes authorization from exact source location. The [override fixture](../../language-design/RT-02/RT-02-SCOPED-CLARIFICATION-OVERRIDES-2026-11-25.md) extends that model to four cells. The separate scope calculation confirms only retail success changes from a conflict to seven seconds. Wholesale success remains five seconds and both failure prohibitions remain in force. |
| T33 cancellation | The [runtime projection](../../language-design/RT-01/RT-01-T33-RUNTIME-CANCELLATION-PROJECTION.md) narrows acknowledged observations. The [threaded wake study](../../language-design/RT-01/RT-01-T33-THREADED-WAKE.md) tests physical wait and wake histories. Neither result replaces the other. |
| FFI receipt scope | The [export comparison](../../compiler-and-translation/RT-13/RT-13-FFI-SIX-LANGUAGE-EXPORT-2026-11-25.md) finds behavior diverging under an identical ABI. The [conditional receipt study](../../compiler-and-translation/RT-13/RT-13-FFI-CONDITIONAL-RECEIPTS-2026-11-25.md) uses that distinction at admission. This corroborates an exact behavior boundary, without making ABI identity evidence of semantics. |
| Git publication recovery | The [exact-tree retry](../../toolchain-and-collaboration/RT-23/RT-23-EXACT-TREE-COMMIT-RECOVERY.md) checks before and after a ref transaction. The [visibility follow-up](../../toolchain-and-collaboration/RT-23/RT-23-REF-COMMIT-VISIBILITY-2026-11-24.md) observes a mixed files-backend state during it. The latter limits atomic-visibility extrapolation while preserving the original retry and ABA results. |
| Proof reuse and policy | The [regeneration cache](../../formal-verification/RT-33/RT-33-VCG-REGENERATION-CACHE.md) compares exact requests in a fixed checked fragment. The [typed proof keys](../../formal-verification/RT-33/RT-33-TYPED-PROOF-KEYS-2026-11-25.md) distinguish proof closure from current admission and policy epoch. Proof applicability and policy acceptance are distinct comparisons. |
| REAPI snapshot | The local reference file still omits all eight direct imports. Independent import-graph traversal across the [later closure receipt](RT-00-REAPI-IMPORT-CLOSURE.md) finds 15 files and 23 edges. The pinned external closure supports the descriptor compile without making the local snapshot self-contained. |
| PC99 loader material | The [new handoff study](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-LOADER-MATERIAL.md) uses the same Bochs media as the prior boot observation. The separate receipt check finds three nonoverlapping intervals per image and 8,582,485 bytes per run. The prefix and zero-tail observations precede the initial kernel instruction; the successful user marker follows it. Their conjunction leaves full X64-M3 composition open. |
| Finite model contradiction | [Scenario 101](../../semantic-representation/RT-06/RESEARCH-SCENARIO-101-SOLVER-VS-TRUTH-TABLE-PATHS.md) checks an unsatisfiable route relative to [Scenario 100](../../semantic-representation/RT-06/RESEARCH-SCENARIO-100-FINITE-BOOLEAN-PATH-FEASIBILITY.md). The contradictory formula is an input case, not conflicting conclusions across the studies. |
| SCW-05 status | The [declaration-context breakdown](../../PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding/SCW-05-DECLARATION-CONTEXT-BREAKDOWN.md) now says Complete and contains seven checked task rows. The old evidence audit quotes the earlier open wording before describing the fix. The scope concerns the data model; broader validation and typed correspondence remain separate. |

The independent checks reconstruct counts, matched identities or consequences from pinned artifacts. They do not rerun the original QF_LIA tests, override prototype, Protobuf compiler or emulator. The substantive claim ledger contains exact source lines, endpoint blobs and the affected boundaries for each row.

## Reproduction and traceability

**Fixture:** the pinned research tree, original relationship controls and [strong-block readings](SUPERSESSION-CONTRADICTION-01/strong-block-review.json). The [scope review](SUPERSESSION-CONTRADICTION-01/review.json) gives the manually adjudicated claims. The complete [occurrences](SUPERSESSION-CONTRADICTION-01/occurrences.jsonl), [pair queue](SUPERSESSION-CONTRADICTION-01/pairs.jsonl) and [summary receipt](SUPERSESSION-CONTRADICTION-01/evidence.json) record the results and allow a reader to trace each queue entry to an exact block by ID.

**Tool versions:** Git 2.56.1 and CPython 3.12.14 on Linux, with markdown-it-py 4.0.0, mdurl 0.1.2, linkify-it-py 2.0.3 and uc-micro-py 2.0.0.

**Expected output:** the [runner](SUPERSESSION-CONTRADICTION-01/check.py) verifies all three generated artifacts byte for byte. It streams Git blobs and does not extract a checkout. The optional isolated installation supplies the parser dependencies.

```sh
study=research/research-management/RT-00/SUPERSESSION-CONTRADICTION-01
deps=$(mktemp -d)
python3 -m pip install --no-cache-dir --target "$deps" \
  markdown-it-py==4.0.0 mdurl==0.1.2 linkify-it-py==2.0.3 uc-micro-py==2.0.0
for seed in 37 91; do
  PYTHONPATH="$deps" PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$study" --verify || exit 1
done
```

## Limitations and decision boundary

Q1 traceability, Q2 inspectable method, Q3 evidence classification, Q4 negative controls and Q5 decision boundary pass for this scope. The current corpus still contains unadjudicated links, implicit and multilingual claims and uncited conflict cues. No source was rewritten, no entire study was superseded, and no authorization or architectural acceptance follows from the queue. Broader §0.1 semantic reconciliation remains open. The diagram was checked against the scan and review workflow. Hosted rendering was outside local validation.
