# RT-00 exact endpoint recovery from unbound cue blocks

- **Study ID:** rt-00-unbound-cue-recovery.
- **Parent study:** [corpus-reconciliation](../registry/stage-0.json), RT-00.
- **Status:** Completed for exact endpoint recovery and the research-management source-role census.
- **Decision status:** No decision requested.
- **Baseline:** 04f9aaac6050cefc3edf97aad24be4bf406362e8.
- **Queue checkpoint:** c85c8a892d035670601ee456259013083dc5a555.
- **Evidence type:** Mixed. Exact Git and text observations, source review and deterministic retrieval controls.

## Problem, scope and hypotheses

Can an exact in-block document name recover a missing endpoint nomination, and does reading the two endpoints justify a document relationship? Review every originally retained cue block that has a replacement or conflict cue and an empty target array. Preserve original cue spans and endpoint tuples. Search the original first-party Markdown/MDX path roster, plus draft ADRs, using only these same-block identifiers:

1. A literal Markdown basename including extension, with whole-token boundaries. A fully spelled repository-relative path takes priority for the matching occurrence. Unqualified duplicate filenames remain ambiguous.
2. A literal level-one Markdown document title of at least five words and 30 characters, linked to tracked candidates at the original pin. Normalize whitespace and case; keep the rest of the text exact.
3. A literal two-digit SCW or COR identifier. Track its own filename-qualified family as a separate evidence stratum, resolving only report basenames beginning with that identifier or RESEARCH- plus that identifier, followed by a dash or the Markdown extension. No inference from broad RT identifiers.

Exclude foreign HTTP URLs from local identity matching. Use whole-token boundaries and the same exact source block, with no nearest-link, neighboring heading or fuzzy matching. Competing distinct non-self destinations stay ambiguous. A self-reference does not nominate another document. An absent explicit filename stays a missing target, without choosing a path from a later revision. Exclude the originally bound blocks and the copied upstream occurrence errors. For a uniquely recovered candidate, distinguish existing adjudicated or pending pairs, a source-scoped new relationship, and a technical/index mention with no substantive relationship. The historical cue ledger and previous review population remain immutable.

As a separate author-scope census, classify every unbound source block whose source path begins with research/research-management/. This is the direction responsible for explicit contradiction, supersession and source-evidence triage. Classify each block by whether it actually names or textually identifies a document relationship, presents aggregate review methodology, records a dated disposition without sufficient local evidence, or uses the trigger term in technical subject matter. A qualitative reading can resolve the role of a block without proving there was any eligible target. Use the exact location and original wording, double-check later revisions only for live evidence impact, and never promote an inferred target without an explicit scoped basis.

In a separately labelled follow-up, resolve only explicit relative file destinations that begin with `./` or `../` using the source file's parent directory, and add the exact root `PLAN.md` because it is the archived corpus criteria authority. Preserve the original-rule outcome for every block. Reject targets outside the eligibility roster, root escapes and URL paths. Match at document level, leaving any fragment validity outside the claim. A literal filename inside a non-rendered table cell qualifies for source audit; it does not certify that the document renderer recognized the link.

## Completion criteria and evidence

| Criterion and test | Falsifier | Observed result | Evidence and independent check | Remaining obligation |
| --- | --- | --- | --- | --- |
| UC-01. Recover all 379 original unbound blocks and verify exact source text and blob identity. | A retrieved block differs from its stored span digest or falls outside the independent population calculation. | All 379 blocks and their source spans agree. | The receipt retains source blobs and exact block hashes for every row in the original population. | Implicit or multilingual cues outside the historical ledger. |
| UC-02. Resolve explicit same-block report identifiers through the original Git roster and record all dispositions. | A missing, ambiguous, duplicate, self or substring control is silently promoted to a unique external endpoint. | First pass finds two unique matches. Explicit relative paths and the root plan raise this to eight. The other 371 remain outside unique resolution. | Ten separate selection controls cover absent, ambiguous, self and substring cases and relative paths. | Leave named missing, ambiguous and unidentified blocks open. |
| UC-04. Complete the source-role reading of unbound research-management blocks. | A block from this direction is absent, a cue used for methodology is reported as a substantive contradiction, or a retired historical status is imported as a current finding. | Read all 157 research-management blocks. Twelve refer to documents; none establishes a new direct contradiction. | Each row has a source-role judgment bound to its archived block ID. | Other directions' unbound prose remains outside the source-role census. |
| UC-03. Read every uniquely recovered pair against both original endpoints and prior pair ledgers. | A reconstructed endpoint is declared substantively authoritative without a matching claim, or previously nominated work is counted as newly discovered. | Eight reviewed source-to-target pairs are absent from the original pair queue. All eight are context or evidence links. | The receipt compares exact source and target blob identities with the review checkpoint and retains the explicit PLAN changes. | Broader implicit relationship coverage and claim reproduction remain open. |

## Prior sources and alternatives

The [original occurrence ledger](SUPERSESSION-CONTRADICTION-01/occurrences.jsonl) uses a rendered Markdown cue block as its unit and records original ordinal, exact source span and any eligible targets. The [strong-cue adjudication](RT-00-STRONG-CUE-QUEUE-CLOSURE.md) exhausts the 138 already nominated pending strong pairs. A separate [Scenario adjacency review](RT-00-SCENARIO-ADJACENCY.md) adjudicates 83 of 494 originally pending adjacency-only pairs. These are distinct pair-level populations. Searching the later corpus could establish present-day documents with similar names but would not recover exact endpoints of the original blocks. Resolving a nearby citation would require a separate contextual judgment.

## Definitions and method

A **block** is one original occurrence identified by exact Git blob and inclusive source line span. A **destination** is an identified tracked document at the original pin. **Unique** means exactly one non-self eligible destination and no remaining explicit named target in the block. **Ambiguous** means more than one eligible non-self destination under the single-target rule. An explicit unresolved name may also be a fragment of vocabulary such as a naming suffix, rather than evidence of a missing document. None of these classifications decides document authority.

The original column uses a 1,604-path first-party Markdown/MDX and ADR roster. The extended column uses the same corpus plus the root plan and resolves explicit relative paths from the archived source parent. Exact effective path spelling is required for a qualified Git path. Basenames and titles are compared case-insensitively. For a title, whitespace is folded and the whole name must have word boundaries. The runner reads Git objects in a batch process and never expands the corpus into a working tree.

| Block disposition | Original exact-name rule | Extended path and PLAN rule |
| --- | ---: | ---: |
| Unique non-self endpoint without unresolved names | 2 | 8 |
| Multiple non-self endpoints | 2 | 5 |
| Explicit unresolved name | 13 | 4 |
| Source identity only | 2 | 2 |
| No exact explicit identifier under the rule | 360 | 360 |
| Total frozen unbound blocks | 379 | 379 |

```mermaid
flowchart LR
    A["379 original unbound cue blocks"] --> B["Eight unique destinations"]
    A --> C["371 blocks outside unique resolution"]
    B --> D["Eight source-to-target judgments"]
    A --> E["157 research-management source blocks"]
    E --> F["157 individual source-role judgments"]
```

Seven of the eight uniquely recovered blocks also belong to the 157-block research-management census. The two ledgers therefore cover 158 distinct source blocks. They record classifications without identifying the reviewers. Human participation remains unverified.

## Findings and evidence classes

The [recovered-pair ledger](UNBOUND-CUE-RECOVERY-01/recovered-pairs.tsv) records all eight unique source-target readings. Four link asserted observations to evidence reports, three cite plan context, and one cites a survey in a known lineage. None occurs among the earlier 671 candidate pairs, although the underlying research claims can already be covered by an earlier study.

- The [SMT cohort table](../../formal-verification/RT-33/RT-33-SMT-EXACT-COHORT.md) cites its [rational certificate pilot](../../formal-verification/RT-33/RT-33-LINEAR-CERTIFICATE-BINDING.md). In that row the trigger “contradiction” denotes a checked arithmetic outcome. It does not indicate disagreement with the pilot or extend its admission scope. Other table examples reference the bounded T33 threaded wake and RT-19 coherent-read and two-repository publication observations. Their cues describe registrations, observation freshness or an updated state of the evidence.
- The [historical duplicate audit](RT-00-B-04-CORPUS-DUPLICATE-AND-SUPERSESSION-AUDIT-2026-11-21.md) literally names the deep comparison. Inspecting its surrounding bullets shows that the substantive partial supersession is between the old broad survey and that later comparison for the same four projects. Block 466 also names both survey endpoints and [B13](RT-00-B-13-KNOWN-RELATIONSHIP-CONTROLS-2026-11-25.md) already adjudicates their scope. Neither row supports retiring the wider survey.
- Explicit relative destinations in table source recovered evidence references that were invisible to the original rendered-block endpoint nomination. Rows 531 and 532 each name both a bounded fixture and an ADR. Those links identify distinct roles and offer no single conflicting destination. Block 465 similarly names both Git authority reports already adjudicated by B13. The recovered evidence edges do not add semantic dispositions to the previous strong or adjacency pairs.
- One unresolved literal is the old `research/CORE-LANGUAGE-SEMANTICS.md` path, explicitly discussed as missing in a historical account. Two blocks contain SCW work-package IDs without filename-based destinations in the permitted roster. A fourth uses `.ru.md` as a suffix example rather than an instruction to retrieve a specific document. These are four block observations with different causes.

The [author-scope ledger](UNBOUND-CUE-RECOVERY-01/source-roles.tsv) records 69 method/status-vocabulary blocks, 62 dated or already scoped findings, 14 technical uses and 12 document-context blocks. The largest two classes describe how to compare studies or preserve an earlier scope. The technical class includes inconsistent inputs and deprecation inside the thing being modeled. A cue at either of those levels is not a statement that the studies disagree. These counts describe recorded judgments at the stated pin. Measuring performance or whole-corpus recall would require independent labels.

## Limitations and remaining work

The report leaves 371 blocks outside unique endpoint resolution. That count includes two self-references and many blocks whose text supplies no relationship to bind. It is not a count of unsolved contradictions. A broader source-role review of the 222 blocks outside the research-management author scope could address whether an implicit comparison deserves separate investigation, even though one of those blocks already has a unique source-to-evidence reading here. Exact fragment, translation nuance, external snapshot coverage and unrecorded relationship search remain separate. The three missing endpoint occurrences in two copied OCI blocks were originally bound to absent paths and are outside this 379-block cohort. Runtime traces, solver queries and Lean proofs were not rerun for this source-level audit.

## Decision boundary and traceability

The recovered historical identity links improve the §0.1 corpus and §0.2 evidence map. No current authority or research disposition changes. Preserve the exact prior cue ledgers and continue the remaining 411 adjacency-only pair readings separately. Reopen a source judgment if a different Git identity, a directly incompatible proposition or an explicit target absent from this roster changes its scope.

## Reproduction and quality review

Use Git 2.56.1 and CPython 3.12.14. The [runner](UNBOUND-CUE-RECOVERY-01/check.py) rebuilds the roster directly from pinned Git objects. The [receipt](UNBOUND-CUE-RECOVERY-01/evidence.json) retains all 379 source coordinates, matches and exact hashes. It verifies the two classification ledgers cover their complete declared cohorts. Seeds 37 and 91 agree byte for byte.

```sh
study=research/research-management/RT-00/UNBOUND-CUE-RECOVERY-01
PYTHONHASHSEED=37 python3 -B "$study/check.py" > /tmp/llmlang-unbound-cue-evidence.json
cmp "$study/evidence.json" /tmp/llmlang-unbound-cue-evidence.json
```

Q1 passes for exact source and target identity. Q2 passes for inspectable roster, selection and source judgment. Q3 separates deterministic retrieval from the recorded classifications. The ledgers supply no evidence of human assessment. Q4 passes for independent synthetic controls and retaining ambiguous, self, absent and non-matching cases. Q5 passes for keeping broader criteria open. An independent reread of the two ledgers remains outstanding. The diagram matches the ledger and was not rendered in a hosted environment.
