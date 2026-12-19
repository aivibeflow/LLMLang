# RT-00 — Research branch inventory and concept clause review

[PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) requires exact inventory and review of evidence discrepancies. The [main-tree reconciliation](RT-00-CORPUS-RECONCILIATION-2026-12-18.md) verifies 4,266 paths. The [relationship pass](RT-00-RELATIONSHIP-DELTA-REVIEW.md) and [bilingual companion report](RT-00-BILINGUAL-COMPANION-PARITY-2026-12-18.md) record earlier navigation and translation observations. This scoped update verifies the research branch through `1b131a3fe48c22c14acbe30be4007a3c86adeae5` and compares the complete numbered structure, examples and major technical clauses of the pinned English/Russian concept.

```mermaid
flowchart LR
    A["Earlier exact inventory plus archived branch tree"] --> I["Verify every branch artifact independently"]
    I --> D["Retain a reconstructible path/blob delta"]
    I --> N["Follow document and browsable directory links"]
    B["Exact English and Russian concept source blobs"] --> P["Pair section and code identities"]
    P --> C["Read scope, modality and relevant omissions"]
```

## Exact research branch inventory

The branch has 4,676 research files and 1,338 Markdown/MDX documents. An independent Git archive extraction and recomputation of Git blob framing verify every tracked artifact. Against the earlier 4,266-artifact tree, 410 paths are new, 26 existing records have changed identities and none disappear. Applying the [delta](BRANCH-INVENTORY-01/inventory-delta.tsv) to the exact earlier inventory reconstructs the full branch path, mode, byte count and blob identity map.

The scanner reaches all 1,338 research documents when linked directories are browsable, and 4,673 of the 4,676 total artifacts. It finds three detached artifact files in that scope. The established controlled-language timing report now links its [measurement and chart scripts](../../formal-verification/CONTRACT-CNL-REVIEW-PROFILE.md). The [plan reconciliation](../planning-and-synthesis/PLAN-RECONCILIATION.md) now links its input matrix of unresolved items. The timing and plan evidence preserve their observed values and previous exact source identities. The scanner again reports 38 unresolved relative-path occurrences, confined to the copied OCI and Alive2 subsets. All 13 tracked upstream snapshot blobs match the declared snapshot manifest. Those checks are for the named local copies. The earlier [external citation scan](RT-00-CORPUS-CITATION-REACHABILITY.md) separately records acquire failures and unverified remote targets.

Ten groups of equal bytes retain distinct tracked path roles and sources. The structural inventory does not decide supersession between near copies. The previous branch relationship audit separately identifies the scoped correction to stale ADR-014 guidance. Roles of repeated result/fixture bytes and substantive claim equivalence require review of the linked evidence.

## Continuation checkpoint

At `b2cb970399eda57fe1e1068fb2eb1df60107374b` the same archive and content check verifies 4,813 artifacts, including 1,365 Markdown/MDX documents. The base-to-checkpoint delta has 547 added paths, 40 changed paths and zero removals. With directory browsing all 4,813 artifacts are reachable. Document links alone reach 3,468 artifacts, including 1,286 Markdown/MDX documents. The 38 unresolved local-path occurrences are confined to the original partial upstream snapshots: 32 in OCI and six in Alive2. The 13 selected upstream files still match their declared snapshot bytes.

The [checkpoint receipt](BRANCH-INVENTORY-01/continuation-b2cb9703.json) and [reconstructible delta](BRANCH-INVENTORY-01/continuation-b2cb9703-delta.tsv) reproduced byte for byte at Python hash seeds 37 and 91. Run the same inventory command below with `--branch b2cb970399eda57fe1e1068fb2eb1df60107374b`. This checkpoint measures reachability of tracked contents and leaves claim-level semantic relationships to the separate corpus reports.

## Concept clauses and consequences

The concept source blobs are unchanged from the latest main-tree companion pass. The new structure check pairs all 85 shared numbered sections or stages and compares all 22 fenced examples exactly. The Russian concept uses English prose for §3.4. The following review reads the technical claims across the shared sections and records significant scope or modality differences. It does not attempt stylistic localization.

| Clause group | What the two documents convey |
| --- | --- |
| §§1–2, programme scope | Both emphasize explicit intent, first-class semantics and human architecture decisions, with ordinary small programs outside the complete design workflow. The English description says an LLM is often the primary author as a possible intended role. The Russian future tense reads as a stronger expectation. Neither establishes measured agent adoption. |
| §§3–4, graph and layering | Object/edge identity, change operations, serialization views and optional program layers all have paired technical content. The unchanged §3.4 text is a localization gap with the same technical text in both. Semantic identity, concrete realization and published source history retain distinct roles. |
| §§5–7, contracts and types | Both give the same contract fragments, layered type/layout/ABI distinction and typed transition boundary. In §5.1 the English explicitly leaves missing or unsupported evidence Unverified. The Russian wording rules out treating a signature or declared binding as proof and names the distinct public, semantic, binding and ABI identities, but omits the explicit status. It also describes exact consumer dependence more categorically. The shared two-step conformance/refinement boundary remains. |
| §§8–11, effects and verification observations | Ownership/lifetime examples, capabilities, scenario traces and separate testing/proof outcomes remain aligned in scope. Russian §8 introduces explicit concurrency with wording that can be read as a requirement; English uses a recommendation. Both require dependent operation order to be defined and qualify deterministic execution by unacceptable cost. |
| §§12–15 and §18A, compiler and proof | Both retain source/proof/native scope, transformation validation and the formal intent boundary. Russian §15.2 phrases evidence for feasible transformation validation more strongly. The [previous §18A review](RT-00-B-CONCEPT-TRANSLATION-PROOF-BOUNDARY-2026-11-25.md) already distinguishes the modality of the guidance on manual duplication and compositional checking. Shared support and proof statuses retain the same scoped meaning. The Russian concept omits English §18A.9 and with it the explicit candidate assumption identity, provider and revocation lifecycle. The [Russian formal overview](../../formal-verification/RT-07/LLMLang-FORMAL-VERIFICATION.ru.md) supplies the comparable research direction. |
| §§16–18 and §§19–22, workflow and remaining design | Proposed workflow, prototype options, language principles, open questions, stages and success criteria have corresponding clauses and code examples. Their shared status is exploratory. Open architecture remains in the plan and accepted decision history. |

This closes section pairing and the stated technical clause reading at the pinned concept blobs. It does not establish a written translation policy, independent review, or parity of future revisions. No translated wording is changed. Broader semantic contradiction review beyond the linked claim cohorts and exact retrieval of inaccessible sources remain open.

## Reproduce

Use Git 2.56.1 and CPython 3.12.14. The [inventory runner](BRANCH-INVENTORY-01/run.py) reuses the original archive and path checks. The [section check](CONCEPT-CLAUSE-REVIEW-01/check.py) binds exact example and wording locations, and its [receipt](CONCEPT-CLAUSE-REVIEW-01/evidence.json) lists every aligned section. Both replays agree at Python hash seeds 37 and 91. The diagram was checked against the corresponding processes. Hosted Mermaid rendering was not exercised.

```sh
study=research/research-management/RT-00
python3 -B "$study/BRANCH-INVENTORY-01/run.py" /tmp/llmlang-branch-inventory
cmp "$study/BRANCH-INVENTORY-01/evidence.json" /tmp/llmlang-branch-inventory/evidence.json
cmp "$study/BRANCH-INVENTORY-01/inventory-delta.tsv" /tmp/llmlang-branch-inventory/inventory-delta.tsv
python3 -B "$study/CONCEPT-CLAUSE-REVIEW-01/check.py" > /tmp/llmlang-concept.json
cmp "$study/CONCEPT-CLAUSE-REVIEW-01/evidence.json" /tmp/llmlang-concept.json
```
