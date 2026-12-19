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

## Publish on a shared branch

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
python3 -B tools/check_research_registry.py --base "$(git rev-parse origin/main)"
python3 -B -m unittest discover -s tools -p 'test_check_research_registry.py'
```

Required CI checks all plan links, IDs, verdicts, report files and the generated
index in both CI modes. On pull requests it also detects lost base study or
criterion IDs and new unassigned reports. Directory indexes, templates,
references and input fixtures in numbered experiment directories are excluded
from new-report discovery. Explicit RT reports in those directories still count.
These checks establish traceability. A reviewer must still verify the claims,
the independence of the controls and the adequacy of the tests.

For a reproducible historical inventory see the
[plan reconciliation](../planning-and-synthesis/PLAN-RECONCILIATION.md#live-study-coverage).
Its earlier counts apply only to their named commits.
