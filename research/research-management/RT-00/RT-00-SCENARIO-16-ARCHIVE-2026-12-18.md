# RT-00 — Scenario 16 archival search

**Research item:** RT-00, [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus)

**Status:** Completed for current scope

**Outcome:** The intended subject of Scenario 16 remains unknown after the archival search.

**Decision status:** No decision requested

**Baseline:** main `9176a0144c43833b77511af6c1c71bdcea6d6797` and research/all `da4e6554ee991a252d7d01b11f40846e32511168`

**Evidence type:** Pinned Git history and public repository records, checked 2026-12-18

## Question and method

The [earlier crosswalk](RT-00-A-SCENARIO-CROSSWALK-RECONCILIATION-2026-11-23.md) reconciles the filename counts and leaves a gap at 16. The hypotheses here are that the report survived at an older path, that Prototype 16 is the missing report, or that an authoritative archive entry assigns the missing number. A matching historical report with its contents, or a dated primary record directly assigning the number, would resolve the gap. Filename presence alone would require inspecting the contents.

The runner enumerates each pinned tip and all reachable history, including merge-parent diffs, root commits, deleted paths and moved paths. It compares the basename against the Scenario 15, 16 and 17 report pattern, ignoring case. Searching commit messages provides a separate textual route with a narrower naming convention. The adjacent report numbers serve as positive controls. A second route follows the actual citation from the original Prototype 16 report and checks the nearby texts and provider archive. The table carries the comparisons directly because there is no process or semantic structure that needs a diagram.

## Results

| Claim | Observation | Evidence |
| --- | --- | --- |
| C-01 Published trees and history | Main has 2,748 reachable commits and research/all has 2,396, with shared history. Both tips contain reports for 15 and 17. Each history exposes five distinct paths for each of those reports and zero matching paths for 16. The commit-message query produced zero hits for 16 at both revisions. | [Pinned history output](SCENARIO-16-ARCHIVE-01/evidence.json) |
| C-02 Prototype numbering | The original Prototype 16 report identifies its related research as Scenario 15. Scenario 17 explicitly describes the tax-rule prototype as preceding its typed Requirement IR proposal. These sources establish the prototype's role without assigning a subject to Scenario 16. | [Original Prototype 16 report](https://github.com/aivibeflow/LLMLang/blob/113377c9f18c198589e2678695fc488c86e9ec54/PROTOTYPES/DEPENDENCY-GRAPH-01/PROTOTYPE-16-RESULTS.md) · [Scenario 17](../../language-design/RT-02/RESEARCH-SCENARIO-17-TYPED-REQUIREMENT-IR.md) |
| C-03 Repository archive | The GitHub issue query returned zero matches. The pull request query returned nine candidates. The earlier audits describe the unresolved gap or the prototype cross-reference. No returned title or description supplies a primary assignment. The comments for issues #284 and #285 also provide no assignment. No public tag was advertised by the remote. | [Search receipt](SCENARIO-16-ARCHIVE-01/github-search.json) · [Issue #284](https://github.com/aivibeflow/LLMLang/issues/284) · [Issue #285](https://github.com/aivibeflow/LLMLang/issues/285) |

The sources support preserving the numbering gap with an unknown subject. They cannot distinguish a reserved number, a never-published report and an unavailable archive. Repository search depends on provider indexing and the pinned history covers named roots. Private records and material outside those roots remain unmeasured. A later authoritative record can update the crosswalk while preserving the historical finding.

## Reproduce

Use Git 2.54.0 and CPython 3.9.6 with the two pinned commits present. The historical report path search is deterministic. The provider results can change with the index. The search receipt records the query and observed candidates, and issues #284 and #285 provide the two discussion threads consulted.

```sh
fixture=research/research-management/RT-00/SCENARIO-16-ARCHIVE-01
out=$(mktemp)
python3 -B "$fixture/run.py" > "$out"
cmp "$fixture/evidence.json" "$out"
git ls-remote --tags origin
```

Q1–Q2 record the question, bounds, positive controls and exact source identities. Q3 uses the prototype's original citation and archive search to check the reachability result by different evidence. Q4 retains the unresolved historical question. Q5 has no specification transfer.
