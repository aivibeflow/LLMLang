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

## Latest checkpoint and repeated proof inputs

Revision `4e658923111fc972e5b13e5dcd4526e349567209` contains 4,904 research artifacts, including 1,382 Markdown/MDX documents. Relative to `b2cb9703`, 91 paths are added, 17 have modified content and none disappear. Relative to the original 4,266-file inventory, the [reconstructible delta](BRANCH-INVENTORY-01/continuation-4e658923-delta.tsv) has 638 additions and 43 modified paths. The archive comparison verifies the bytes for each of the 4,904 records. Directory browsing reaches them all. Document links alone reach 3,540 artifacts, including 1,303 Markdown/MDX documents. The same 38 unresolved references remain confined to the local OCI and Alive2 subsets. All 13 selected snapshot files match their declared source blobs. See the [checkpoint receipt](BRANCH-INVENTORY-01/continuation-4e658923.json).

There are eleven groups of exact byte repetitions, one more than at the earlier checkpoint. The new group is the two SMT-LIB inputs for the wider-provider and wrong-body cases of the [I64 public refinement study](../../formal-verification/RT-33/RT-33-I64-PUBLIC-REFINEMENT.md). Both cases use the same public and provided relations. The receipt separately identifies the Boogie body and compatibility procedure for each binding. The audit replays their 13 shared queries in the recorded Z3 image and runs the four selected procedure checks directly in the recorded Boogie image.

```mermaid
flowchart LR
    S["One byte-identical SMT-LIB query set"] --> Z["Same 13 relation outcomes"]
    W["Wider-provider Boogie file"] --> A["Body and refinement pass"]
    F["Wrong-body Boogie file"] --> B["Body fails and refinement passes"]
    Z --> C["Keep the two subject-specific records"]
    A --> C
    B --> C
```

The shared queries agree with both archived relation reports. Separate Boogie checks find the expected body postcondition failure for the wrong implementation, while both refinement procedures pass. The exact bytes are repeated evidence for the same **relation** claims. They are linked to **two** implementation subjects with different body dispositions. Dropping a reference based solely on the repeated SMT-LIB bytes would lose this distinction. The [role-check runner](I64-REPEATED-EVIDENCE-01/check.py) reads the pinned Git objects, and its [receipt](I64-REPEATED-EVIDENCE-01/evidence.json) records the four exact checks. A difference in the explicit query responses or a verified wrong body would falsify the role assessment. The diagram was inspected against the actual procedure selections. Hosted rendering and the completeness of external snapshot copies remain unverified.

Both the inventory and the role-check receipts reproduced under CPython 3.12.14 with hash seeds 37 and 91. Use Git 2.56.1 and run the inventory command below with `--branch 4e658923111fc972e5b13e5dcd4526e349567209`, then compare the two `continuation-4e658923` files. For the role check use Boogie 3.5.5 with .NET 8.0.419 and Z3 4.13.3-1 and run:

```sh
check=research/research-management/RT-00/I64-REPEATED-EVIDENCE-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$check/check.py" "$BOOGIE" "$Z3" > "$out"
cmp "$check/evidence.json" "$out"
```

## T69 checkpoint

Revision `d1561eea0ea9af6dca9a6495ffbf5a521141b74a` contains 5,364 research artifacts, including 1,443 Markdown and MDX documents. The base-to-checkpoint delta has 1,098 additions, 45 changed paths and zero removals. Document links alone reach 3,786 artifacts, and browsing linked directories reaches all 5,364. The same 38 relative-path occurrences remain confined to the intentionally partial OCI and Alive2 snapshots. The 13 selected upstream copies still match their declared bytes. The [independent anchor checkpoint](RT-00-LATEST-LINK-ANCHOR-REPLAY.md#t69-checkpoint) checks file fragments separately.

The 15 exact-byte groups include four additions since the previous checkpoint. Each new group has a distinct reason for retaining its paths.

| Repeated bytes | Roles confirmed from the report and replay inputs |
| --- | --- |
| T14, T26 and T27 legacy rebate stream | The identical finite values recur across policy transition, transitive re-verification and consumer routing. The callers, published bindings and outcome gates still differ. |
| T14 and T27 current rebate stream | The identical values support the current-policy route in each study. The graph observations remain specific to the individual cutover and multi-consumer runs. |
| T53 safety and sample configurations | The same safety predicate and invariant are used with different model input directories. The bounded sample graph cannot stand in for the full enumerated graph. |
| T55 authored and instantiated abstract modules | The runner copies the exact abstract specification into the generated replay inputs. Equality confirms the intended model is instantiated and supports local model replay. |

See the [checkpoint receipt](BRANCH-INVENTORY-01/continuation-d1561eea.json) and [reconstructible delta](BRANCH-INVENTORY-01/continuation-d1561eea-delta.tsv). Both reproduce byte for byte at Python hash seeds 37 and 91 with the inventory command below and `--branch d1561eea0ea9af6dca9a6495ffbf5a521141b74a`. For the substantive formal claims, see the [separate eleven-study review](RT-00-FORMAL-PUBLIC-CLAIMS.md). Analysis of every near-duplicate, supersession relationship and substantive conflict remains open.

## Verification continuation checkpoint

At `960d8fadfeaa480fd7161ce59cc2a0aebb635a72`, the [inventory receipt](BRANCH-INVENTORY-01/continuation-960d8fad.json) and [reconstructible delta](BRANCH-INVENTORY-01/continuation-960d8fad-delta.tsv) verify 5,582 artifacts, including 1,495 Markdown or MDX documents. The exact delta relative to the earlier main inventory records 1,316 additions, 67 changes and zero removals. Document links reach 3,995 artifacts, and navigation including linked directories reaches all 5,582. The fifteen exact duplicate groups, archival snapshot identities, translation candidates and 38 unresolved third-party local path occurrences agree with the T69 checkpoint. The [independent anchor scan](RT-00-LATEST-LINK-ANCHOR-REPLAY.md#verification-continuation-checkpoint) finds zero first-party errors. Both seed runs reproduced both inventory outputs. The scoped [verification claim audit](RT-00-RECENT-VERIFICATION-CLAIMS.md) checks selected substantive results separately.

## Predicate-transformer continuation checkpoint

The [inventory at `6a60db54`](BRANCH-INVENTORY-01/continuation-6a60db54.json) verifies all 5,619 tracked research artifacts and records a [reconstructible delta](BRANCH-INVENTORY-01/continuation-6a60db54-delta.tsv). Explicit links reach all 1,504 Markdown or MDX documents from the plan and research index. Directory links are needed for some non-document artifacts and reach the rest of the tracked tree. All 13 selected snapshot blobs match their manifest. The fifteen exact repetition groups and named translation candidates agree with the prior checkpoint. The independent [offline anchor scan](RT-00-LATEST-LINK-ANCHOR-REPLAY.md#predicate-transformer-continuation-checkpoint) records the third-party fragment and path boundary. Semantic completeness and the status of external sources require separate evidence.

The archive verifier now streams the same Git tar format into the extractor instead of writing a second copy of the archive to disk. Exact byte verification against Git object framing follows the same process described above. An empty or truncated stream fails because the extracted paths must equal the pinned roster and each byte count and blob identity must match. The two outputs agree across seeds 37 and 91. The updated runner also reproduces both files at the previous `960d8fad` pin byte for byte. Use the inventory command below at commit `6a60db5417993af5228468d3016c129a69503170`.

## Certificate-stream continuation checkpoint

At `e80332e5c07acb492cf51fe142cb7d6bda26ba95`, the [exact inventory](BRANCH-INVENTORY-01/continuation-e80332e5.json) and [reconstructible delta](BRANCH-INVENTORY-01/continuation-e80332e5-delta.tsv) independently verify 5,657 tracked research artifacts. Explicit document links reach all 1,512 Markdown and MDX documents. The same fifteen exact repetition groups, thirteen manifest-bound snapshots and four translation candidates persist. Every selected snapshot still matches its manifest. Both seed runs reproduce the complete outputs. [Offline anchor check](RT-00-LATEST-LINK-ANCHOR-REPLAY.md#certificate-stream-continuation-checkpoint) · [External citation delta](RT-00-VERIFICATION-CITATION-DELTA.md)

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
