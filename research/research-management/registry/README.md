# Research study registry

Use the [plan](../../../PLAN.md) to choose a question and the
[report index](../../../RESEARCH.md#study-reports-by-id) to find the evidence.
Each checkbox ends with one study link. Search its JSON file for the study ID.
A study can include multiple experiments with their own RT or local experiment
IDs. A report may support multiple studies. The seven archived MVP delivery
records are kept separate so they can be excluded from research counts.

| Scope | Records |
| --- | --- |
| Inventory, semantics, verification and caching | [Stage 0](stage-0.json) · [Stage 1](stage-1.json) · [Stage 2](stage-2.json) · [Stage 3](stage-3.json) |
| Storage, runtime, translation and toolchain | [Stage 4](stage-4.json) · [Stage 5](stage-5.json) · [Stage 6](stage-6.json) · [Stage 7](stage-7.json) |
| Cross-cutting work | [Model-assisted authoring](model-assisted-authoring.json) · [Synthesis](synthesis.json) |
| Historical engineering checklist | [Archived MVP](archived-mvp.json) |

## From question to evidence

Apply the [practical execution plan](PRACTICAL-EXECUTION.md) to each open
criterion before choosing or resuming its next experiment. Preserve original
criteria and historical evidence, but defer work when required artifacts,
hardware, evaluator or proof prerequisites are missing. Record why each study
will produce a reusable implementation, checked proof or materially different
decision on a real pipeline. Do not extend stand-alone toy models or repeat
qualified fixtures just to accumulate results. A deferred criterion remains
open; a preparation protocol does not authorize its execution after a stop.

Before measuring, give the study a stable ID, a goal, testable criteria and
falsifiers. Record the scope and the planned independent check in the
[report template](../../templates/REPORT-TEMPLATE.md). Use a new criterion
when extending the scope. Preserve previous IDs, tests and evidence when
splitting work. A historical result may still be valid for its pinned inputs
while the current version needs a new check.

```mermaid
flowchart TD
    A["Plan row and study ID"] --> B["Write the goal and observable tests"]
    B --> C["Run the experiment and independent controls"]
    C --> D["Publish a scoped report and link evidence for each test"]
    D --> E{"All required tests answered?"}
    E -->|No| F["Keep the row open and describe the next test"]
    F --> C
    E -->|Yes| G["Check the row and record the outcome"]
    F --> H["Refresh the index and validate the plan"]
    G --> H
```

A counterexample can settle a research question. Keep untested integration,
held-out evaluation, platform coverage or other required work open even when
a smaller experiment succeeded. Review decision status separately in the
applicable ADR. An unavailable prerequisite belongs in the report with its
effect on the conclusion and a concrete follow-up.

## Record format

Each file contains `{"version": 1, "studies": [...]}`. IDs use lowercase
letters and digits separated by single hyphens. Study IDs are unique across
files. Criterion and report IDs are local to a study. A new item starts with
an empty report map and an empty evidence list for each criterion. This
example illustrates an entry before any results are available.

```json
{
  "id": "sample-dispatch",
  "goal": "Determine whether a stale provider can be selected after a revision change.",
  "status": "open",
  "reports": {},
  "criteria": [
    {
      "id": "c1",
      "test": "Replay matching and stale revisions and compare the chosen provider with the independent reference.",
      "status": "open",
      "evidence": []
    }
  ]
}
```

Append the link as the last part of the corresponding item, for example
``[Study `sample-dispatch`](research/research-management/registry/stage-6.json)``.
Use the same ID in the report. Map each report ID (for example `r1`) to a
repository-relative Markdown path under `research/`. The sole external target
is the archived CLI release pinned in the MVP file. Cite supporting report IDs
in `evidence`, for example `["r1", "r2"]`. Put precise sections, controls,
raw inputs, failures and limitations in the report.

| Study status | Criteria and reports | Plan |
| --- | --- | --- |
| `open` | All tests open and no report yet | `[ ]` |
| `partial` | At least one report and at least one required test open | `[ ]` |
| `completed` | Every test is `met` with supporting evidence | `[x]` |

## Closing a criterion

Keep the same study and test IDs and wording. Add a criterion for a new
question. Intermediate evidence can be published with the test open.
Leave earlier data and reports intact when reopening a test. Record the
smallest useful rerun in the plan. Do not archive old plans or produce
reports on changes in checkbox counts.

1. Register the open test. Publish a protocol with its inputs, roster,
   exclusions, controls, budgets, decision rule and falsifiers. Confirm the
   full commit is on the shared branch before collecting data. After any
   amendment, publish the revision and rerun affected cases. Put the
   development-only selection in a later, separate commit before examining
   held-out prompts or responses.
2. Save raw attempts, including errors, refusals, exclusions and retries.
   For each actual prompt prove a known valid answer can fit, including
   termination. Preserve request and response identity, revisions, tool
   versions, independent acceptance and measured usage. Analyze paired
   outcomes by independent task or family. Report total spend even for
   zero successes. Identify missing units and actual human involvement.
3. Reconstruct the outcome independently from those inputs. For a source
   review, save the exact source findings and a separate verification of
   the claims. For a proof, record the statements, premises and checker
   output. A second copy of a producer summary is insufficient.
4. For each new `met` verdict include exactly one block like the following
   in a report cited by that criterion. Use repository-relative paths and
   actual full commit IDs. Keep the command and its output in the report.

```research-verdict
{
  "study": "dspy-instruction-optimization",
  "criterion": "c2",
  "protocol": {"commit": "<full protocol SHA>", "path": "research/example/protocol.json"},
  "selection": {"commit": "<full selection SHA>", "path": "research/example/selection.json"},
  "observations": ["research/example/held-out.jsonl"],
  "independent_check": "research/example/audit.py",
  "controls": "All known-valid edits fit their actual token limits including EOS.",
  "paired_analysis": "Every independent task had the same outcome in both arms.",
  "cost": "The usage table includes development, failures and retries.",
  "outcome": "No candidate passed the independent semantic check.",
  "limitations": "Only the two stated families were evaluated."
}
```

For selection experiments include `selection`. For paired studies include
`controls`, `paired_analysis` and `cost`. The checker enforces these fields
for the listed matched trials and the selection for DSPy. Every verdict
needs the other fields. On a shared PR the protocol and any selection
must already be reachable from the previous head when submitting the
verdict. Keep the receipt and its input files intact while the test is
met. Reopen it if the evidence requires correction and retain the original
observation separately. Stage distinct files for protocol, observations,
independent check and report. Cite fresh observations produced after the
protocol and any selection. A retrospective audit can cite new audit
observations alongside the original sources. It cannot retroactively
establish that a trial was registered in advance.

Use full Git history for comparisons. The checker reads the PR base and,
on synchronization, the previous head. When the base predates this check,
the first revision introducing it protects the initial obligations. Only
registry data is compared. No archived plan is required. Git ancestry
establishes commit order. Reviewers must still verify when collection
occurred, whether publication preceded it, the independence of the checks
and the scientific adequacy of each result. CI never executes commands
specified by a report.

When a historical report from PR #1090 names an object outside a squashed
main history, fetch `git fetch --no-tags origin refs/pull/1090/head` and
verify the report's full SHA with `git cat-file -e "$SHA^{commit}"` and
`git merge-base --is-ancestor "$SHA" FETCH_HEAD`. Use an isolated worktree
at that exact revision. If the object is absent, record the missing input
and retain the limitation. A newer file with the same name cannot prove
historical ordering.

### History-preserving linear replay

When main has advanced and the repository requires linear history, retain the
published original commit chain in a dedicated evidence branch and replay the
changes on the new base without modifying the original branch. Do not replace
protocol or selection SHAs in reports, and do not claim the new replay commit
was published before a historical experiment. The [history replay manifest](../history-replays.json)
for PR #1102 pins the original base/tip, replay base/tip and retained remote
evidence ref. A documentation-policy-only base advance is supported: the
transition checker independently verifies the complete linear histories in
order, identical commit messages, and identical Git tree content outside the
actual policy-document delta (AGENTS.md and CONTRIBUTING.md). No source,
registry, report, proof, checker or observation file can be excepted. For a
mapped verdict it checks the original publication and observation chronology,
exact previously submitted verdict and artifact bytes in the retained history,
and the equivalent chronology and artifact bytes on the linear replay.
The ordinary ancestor check remains required for other receipts. Missing
archive objects, altered tree content, missing replayed commits, changed
observations or invalid chronology fail closed.

Keep the evidence branch pinned; do not delete or move it as part of merging
its replay. A full checkout must include the retained remote branch. If absent,
fetch it before running the checker (no replacement Git objects):

```sh
git fetch --no-tags origin refs/heads/research/evidence-pr-1102-original:refs/remotes/origin/research/evidence-pr-1102-original
git rev-parse refs/remotes/origin/research/evidence-pr-1102-original
```

The resulting SHA must match the original tip recorded in the manifest. The
historical research remains scoped to the tested original source, not to any
later production change. A replay is an integration operation, not a new
measurement or an adoption of experimental implementation paths.

## Publish on a shared branch

Follow the [multi-agent development protocol](../../../MULTI-AGENT-DEVELOPMENT.md) for issue ownership, branch isolation and exact integration base. Do not use main as a substitute for a dev PR base. Its content-hash and project-journal chronology mechanism is the target for new research; retain the current commit-based checker until the journal-based migration is accepted.

1. Fetch the latest branch and use an isolated worktree. Change only the
   relevant entries, report, topic index and plan lines. Retain concurrent
   additions. Write commentary outside the generated block in `RESEARCH.md`.
2. Update the record, report and checkbox together. Run the study's own
   reproduction and independent check. Regenerate the index, inspect the
   diff and stage the intended files, including new reports.
3. Run the comparison with the actual PR base and the regression tests.
   After integrating a newer branch tip, regenerate from the combined
   records and rerun the checks. Publish with a fast-forward push.

```sh
python3 -B tools/check_research_registry.py --write-index
# Stage the intended files before the Git comparison.
# Set BASE_SHA to the exact actual PR target base (dev for task PRs, main for promotions).
python3 -B tools/check_research_registry.py --base "$BASE_SHA"
python3 -B tools/check_research_transitions.py --base "$BASE_SHA"
# On synchronization, also pass --previous <full previous PR head SHA>.
python3 -B -m unittest discover -s tools -p 'test_*research*.py'
```

Required CI checks all plan links, IDs, verdicts, report files and the generated
index in both CI modes. On pull requests it also detects lost base study or
criterion IDs and new unassigned reports. Directory indexes, templates,
references and input fixtures in numbered experiment directories are excluded
from new-report discovery. Named RT reports and `REPORT.md` in those directories still count.
Keep declared study and criterion IDs consistent with the cited records.
These checks establish traceability. A reviewer must still verify the claims,
the independence of the controls and the adequacy of the tests.
