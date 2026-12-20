# RT-00 historical run attribution for the link audit and QF_LIA profile

- **Registry study ID** `corpus-reconciliation`, criterion c5.
- **Experiment** RT-00-ATTRIBUTION-DISCREPANCY-01.
- **Applicability baseline** `6b5302ce55425fd1a172938040e2d907486f6428`.
- **Evidence** Exact historical Git sources, GitHub metadata captured on 2026-12-20, and local Python replays.
- **Decision status** No specification or verification policy decision.

## Problem and scope

The [strong-cue adjudication](RT-00-STRONG-CUE-QUEUE-CLOSURE.md)
flagged conflicting checkout and occurrence counts in the E link audit.
The [semantic review](RT-00-SEMANTIC-CUE-REVIEW.md) identified separate
chronological scopes in Scenario 32. Reading only the current text can
attach an older denominator or proof-tool result to the wrong execution.
The [scope](ATTRIBUTION-DISCREPANCY-01/scope.md) fixes these two discrepancies.
The independent checks join report identity, commit and workflow fields,
and replay the named Python suite at three exact commits. A word match
between later reports supplies weaker evidence than a matched historical
blob and separate workflow record.

## Findings and remaining obligations

| Discrepancy and test | Falsifier | Result and affected claim | Remaining work |
| --- | --- | --- | --- |
| E link audit attribution. Join each named PR merge with its actual Git tree and the relevant Actions run and artifact metadata. | An absent or different report blob, mismatched PR head, or invalid count partition. | Recovered the earlier 2,890-occurrence attribution and distinguished it from two separate reports of 2,891 and a later report of 3,142. The 256-document cohorts have the same path membership and different exact blobs. The reports count offline local link and available-target anchor observations only. | Raw ZIP and available attempted log downloads returned HTTP 403 after redirection. The repository API reported the four artifacts as unexpired at collection. The row-level occurrence classifications were not re-executed. |
| Scenario 32 focused test wording. Match the historic prose with repository source cohorts and repeat the exact test file. | The cited denominators cannot be recreated with the exact tracked source or a supposedly unchanged cohort has different test identities. | 27 tests passed at `11b884f3`. The three specific factor-pair tests raise the suite to 30 at `81510bff`, and the same 30 test names pass at the applicability pin. The separately reported compatibility-fixture execution is still a historical observation. | Its original external compatibility fixture and log are unavailable in this review. |
| Scenario 32 Lean decoder status. Inspect the schema discriminator, program source, workflow and job on both historical revisions. | A successful workflow is attributed to the wrong schema or to a different fixture. | The cited §7 job at `121612be` is the version-1 decoder. A separately verified successful job at `7f63cff6` executes the version-2 decoder. That job has the same decoder and workflow bytes as the 30-test status commit and a distinct `Main.lean` fixture. | Raw Lean job logs were unavailable. This is a workflow and source attribution; no local Lean proof replay or source-to-query soundness theorem was added. |

## Link scan attribution

The exact earlier E report blob `46983f1` names `9b780f67`, run 44941928320, artifact 14722285577 and 2,890
occurrences. Those references were carried forward selectively. The
next recovered E report blob `5f8cc17` updates the heading and second section to `94f459d4`, run 44942627405
and 2,891. Its §1 and §6 still name the earlier merge scope and
count. The [RCA-03 addendum](../RESEARCH-CORPUS-AUDIT-2026-11-20.md#13-current-corpus-local-link-and-anchor-audit--2026-11-21)
records the refreshed checkout. The [B6 follow-up](RT-00-B-06-UNIFIED-CONTRADICTIONS-AND-UNRESOLVED-REGISTER-2026-11-21.md#e-follow-up-result--pr-160)
reports 2,891 for another workflow and merge. The
[latest rerun](RT-00-E-GLOBAL-LINK-AND-ANCHOR-AUDIT-2026-11-21.md#7-latest-main-linkanchor-rerun--2026-11-21)
uses a larger source tree.

| Merge candidate | Workflow run | Artifact | Markdown/MDX documents | Reported occurrences | Accepted | Errors | Excluded |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `9b780f67` | 44941928320 | 14722285577 | 256 | 2,890 | 1,641 | 82 | 1,167 |
| `94f459d4` | 44942627405 | 14721939022 | 256 | 2,891 | 1,641 | 82 | 1,168 |
| `3643ea09` | 44942704138 | 14721739745 | 256 | 2,891 | 1,641 | 82 | 1,168 |
| `1e20da50` | 44951564661 | 14725687794 | 288 | 3,142 | 1,797 | 82 | 1,263 |

The exact projected Git trees independently show 253 Markdown and three
MDX files in each earlier candidate. Only E and the RCA-Audit file
differ between each successive pair of the three earlier trees.
The later tree adds 32 Markdown files and changes 14 of the retained
documents. Each merge candidate's second parent matches the run and
artifact workflow head. This verifies the reported checkout association
at the source and metadata layers. The workflow head alone identifies the
PR input and supplies no direct observation of the actual scan checkout.
The totals recompute from accepted, errors and excluded columns, while
the classifications, unique links and exit code remain reported metrics.
Only the reported excluded count increases from 1,167 to 1,168 for the
earlier refresh. The source diffs alone cannot assign that occurrence to
a particular link.

The GitHub artifact API records the available artifact IDs, workflow heads
and ZIP digests. All four ZIP redirects were refused, so no digest was
checked against downloaded bytes. The exact E source documents were
acquired independently through normal GitHub Git blob reads. Their Git
object IDs match the corresponding tree entries. The archived
initial E self-description `4b094f6` also demonstrates why a report embedded in its own scan input can name a different run from the one that scanned it. The three original texts retain their exact bytes when decoded from the archive. [Recovered source blobs](ATTRIBUTION-DISCREPANCY-01/historical-sources.json)

## QF_LIA Python and Lean chronology

The earlier 27-test statement first occupies its current wording at
`11b884f3`. The Python test suite is replayable from the tracked
source at that commit. It has 27 test methods, and all 27 pass with
the full repository fixture extracted from that tree. This reproduces
the result count under named local inputs without claiming to have
recovered the separately described compatibility shim. The three
added tests check the explicit pair in version-2 wire, a substituted
or permuted pair, and a wrong-sort pair. The maintained 30-test file
completes at `81510bff` and at the applicability pin. Retain 27 as the
historical compatibility-fixture measurement when summarizing the
current 30-test profile. [Scenario 32](../../formal-verification/RT-07/RESEARCH-SCENARIO-32-CANONICAL-TYPED-RELATIONAL-QUERY-IR.md)

The older remaining-work list names the decoder before recording its
implementation in the next section. The §7 CI citation identifies a
version-1 wire job. The later successful version-2 workflow confirms the
separate factor-pair decoder and later fixture. It carries the same
decoder and workflow bytes as the 30-test documentation commit while
adding changes in the Lean test entry point. Its documented scope is
the versioned decoder and assumption-binding fixtures. The pair of
workflow results supports a chronology rather than a single proof of
source-program correspondence. [Version-1 Lean run](https://github.com/aivibeflow/LLMLang/actions/runs/44180154227) · [Version-2 Lean run](https://github.com/aivibeflow/LLMLang/actions/runs/44185102839)

~~~mermaid
flowchart LR
    E["E and RCA report histories"] --> P["Exact historical Git blob and merge tree"]
    P --> A["Separate Actions run and artifact identity"]
    A --> R["Reported counts by exact source cohort"]
    Q["Scenario 32 historical wording"] --> T["Pinned Python test files and fresh runs"]
    Q --> L["Exact Lean schema and separate workflow job"]
    T --> C["Reconcile 27 and 30 tests by version"]
    L --> V["Separate version-1 and version-2 claims"]
~~~

The diagram follows independent source and workflow identifiers rather
than treating a successful job as a count or proof claim.

## Reproduction and decision boundary

Use Git 2.56.1 and CPython 3.12.14. The [remote record](ATTRIBUTION-DISCREPANCY-01/remote.json)
contains stable GitHub API projections rather than raw redirected URLs.
The [replay](ATTRIBUTION-DISCREPANCY-01/check.py) reconstructs the historical
source cohorts from Git, verifies the recovered report blobs, matches the
remote projections and compares three fresh Python executions with an
independent AST test-name census. The [evidence](ATTRIBUTION-DISCREPANCY-01/evidence.json)
records the exact source identities, the 27/30/30 test counts and the
arithmetic on reported scan counts. The categorical data are shown in the
tables. No timing was measured.

~~~sh
study=research/research-management/RT-00/ATTRIBUTION-DISCREPANCY-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "/tmp/attribution-$seed.json" || exit 1
  cmp "$study/evidence.json" "/tmp/attribution-$seed.json" || exit 1
done
~~~

The bounded provenance discrepancy is resolved at the report, Git and
workflow-metadata layers. Keep c5 open for raw scan and Lean log
availability, missing copied upstream resources, unresolved translation or
citation discrepancies, and unseen claim relationships. A recovered ZIP
with a matching digest would allow the link counts and exact checkout to
be reconciled against the raw files. No historical document or measurement
was rewritten. Hosted rendering and a separate human review remain open.
