# RT-00 — Technical review of the eight handoff claims

- **Research item** — [PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules).
- **Handoff baseline** — `ff1295c1769bfe8546c4b63590c9f607349215ee`.
- **Review baseline** — `9176a0144c43833b77511af6c1c71bdcea6d6797`.
- **Status** — Eight source-bound claims reviewed, with targeted proof and fixture rechecks.
- **Decision status** — The technical findings exercise the proposed gates. Existing review and approval fields retain their original meanings.

## Method

Can a reader reconstruct the eight exact claims from the pinned inputs and keep each conclusion at its evidence boundary? A claim fails if its scoped result, negative control or assessment of authority disagrees with the pinned sources. This review checks the exact report and reference blobs from the [claim register](../../quality-audit/2026-11-23-claim-cohort2.json), reads the named claim and limit passages, and reruns the selected proof and executable controls. Purely structural checks alone would miss the difference between the historical proposed ADR and the current accepted scope, and between a selected test command and the historical full test count.

The review below is performed by Codex with Git, a separate Lean kernel replay, and direct reference calculations for the wire and scheduler examples. The test reruns share implementations with the original executable studies. The additional test expectations follow the documented wire policies and periodic fairness definitions. Reviewer and execution provenance are captured in the [technical ledger](HANDOFF-CLAIM-REVIEW-01/evidence.json); the [historical handoff](../../quality-audit/2026-11-23-independent-review-handoff.md) is a separate record. The table maps each claim straight to its checks and limits, so no additional architecture diagram is needed.

Q1 checks traceability, Q2 inspectability, Q3 evidence classification, Q4 negative or falsifying coverage, and Q5 decision scope. Claim scope is the exact assertion in the [original register](../../quality-audit/2026-11-23-claim-cohort2.json).

| Claim | Primary evidence | Q1 | Q2 | Q3 | Q4 | Q5 | Finding and remaining limit |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Q285-C2-01-1 | Proof | Pass | Pass | Pass | Pass | Pass | Lean 4.36.0 checked `rewrite_preserves` and reported `propext`, `Classical.choice`, and `Quot.sound`. The equality compares complete evaluated pairs over the typed grammar and integer inputs. Counterexamples for trace reordering and guard elimination checked separately. The LLMLang source, SPG and backend correspondence are outside the theorem. |
| Q285-C2-02-1 | Hypothesis | Pass | Pass | Pass | Pass | Pass | The pinned report's lines 9 and 22 state the proposal and require repository-level consistency. In the pinned ADR the status is Proposed, even though its proposed decision is written imperatively. The [current ADR-014](../../../draft/adr/014-git-semantic-merge.md) is separately accepted with scoped gates and deferrals. Neither authority establishes proved merge correctness. The MERGE-01 control below supplies a falsifier to the stronger Git-implies-semantic-success claim. |
| Q285-C2-03-2 | Observation | Pass | Fail | Pass | Pass | Pass | The historical report distinguishes 122 selected passes, two unsuccessful full-discovery tests and one skip. This replay ran the narrower documented command against the handoff revision and passed 19 tests. The exported report identifies the historical base and describes working-tree changes, leaving the complete original execution input unresolved. |
| Q285-C2-04-2 | Experimental result, historical | Pass | Fail | Pass | Pass | Pass | The execution script builds one nested conjunction per size, takes medians of three observations after warming the solver, and compares path sets. The reported 8-to-18-variable truth-table timing and DPLL2 range match the source table. The timed sample series and original host load are unverified. An all-true assignment and any assignment with a false variable establish two feasible branches independently of either solver; no extrapolation to hard SAT or compilation speed follows. |
| Q285-C2-05-2 | Model result | Pass | Pass | Pass | Pass | Pass | Two defaults changed only the absent field among the three declared forms; explicit false remained false, and null was refused under the default reject policy. The extra raw duplicate-member case decoded to its last Boolean value via Python JSON parsing. The fixture does not validate a duplicate rejection policy. |
| Q285-C2-06-1 | Model result | Pass | Pass | Pass | Pass | Pass | The infinitely repeated intermittent cycle has both enabled and disabled states and never runs B. The continuously enabled starvation control violates both notions. A never-enabled cycle satisfies both. These outcomes classify the periodic fixture and do not prove scheduler or I/O progress. |
| Q285-C2-09-2 | Observation | Pass | Pass | Pass | Pass | Pass | The prospective source ID and its role occur at lines 45–55. This machine returned the same source ID from SQLite. An exact match here is another prospective compatibility observation, and there is still no original invocation receipt containing that identity. |
| Q285-C2-11-1 | Experimental result | Pass | Pass | Pass | Pass | Pass | All seven merge-gate tests passed. MERGE-01 deliberately permits a clean Git merge and graph audit after warming the store, but a fresh closed-tree reconstruction refuses the undeclared exact target. Retaining the declaration is a positive control. Production source admission, dispatch coverage and full semantic merge remain separate obligations. |

The wire and fairness suites contributed 11 passing tests and the additional controls above. The scoped manual reading confirms the historical warning that selected test outcomes and full-discovery failures need separate treatment. It narrows the timing evidence to the published summaries. The separate proof and comparator runs carry stronger evidence for the matched fixtures than a report-heading check. Exact claims and falsifiers should accompany proposed specification changes. The trial gives no measured precision or sensitivity for the document scanner because this eight-claim cohort was deliberately selected.

## Reproduce

Use CPython 3.12.14, Git 2.56.1 and Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9` on Linux x86-64. The runner checks all eight report and source identity pairs before it extracts the source archive. Each case has a 180-second timeout, locale C and Python hash seed 1. The raw output records exact test invocations. The recorded test seconds can vary when replayed. The historical performance claim was source-reviewed, and this procedure does not recreate the original timing measurements.

```sh
fixture=research/research-management/RT-00/HANDOFF-CLAIM-REVIEW-01
out=$(mktemp -d "$PWD/.rt00-handoff.XXXXXX")
python3 -B "$fixture/check.py" "$LEAN_436" "$out/evidence.json"
```

The draft decision comparison uses the pinned and current sources separately. None of the findings changes an ADR. The [24-document review queue](RT-00-DOCUMENT-QUEUE-REVIEW.md) has a separate technical record. The full material claim map remains open.
