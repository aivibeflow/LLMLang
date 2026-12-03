# Experiment reports

`draft/reports/` holds long-lived, self-contained reports of experiments that
agents run against the LLMLang toolchain: what was attempted, what worked,
what failed, measured timings, verbatim diagnostics, and what should improve.
A report records one experiment as it actually happened — the task exactly as
the executing agent received it, the chronological execution log, and a
summary. Reports are conventional repository artifacts: they document how the
current toolchain behaves in agent hands and do not adopt any language
semantics or research decision.

Where this directory sits relative to the neighboring material:

- [`research/`](../../research/README.md) — research directions, studies,
  prototypes, and their evidence; exploratory material that does not change
  the candidate specification unless a decision is explicitly accepted.
- [`draft/examples/`](../../examples/README.md) — checked-in example
  packages: program sources, contracts, verification evidence, and run
  instructions.
- `draft/reports/` (this directory) — reports about agents *running tasks*
  with the toolchain: the given task, the log, and the outcome.

An experiment usually leaves its durable artifacts (an example package,
machine-readable timing data, dumps) in `draft/examples/` or another primary
location, and leaves the narrative record here, linked and pinned.

## Directory structure

One directory per experiment, named after the experiment start time in UTC:

```
draft/reports/
└── <YYYY-MM-DDTHH-MM-SSZ>/     # experiment start time, UTC
    ├── task.md                 # the task given to the agent, verbatim
    ├── log.md                  # chronological execution log
    └── report.md               # self-contained summary
```

- `<YYYY-MM-DDTHH-MM-SSZ>` is the UTC time the experiment started — the
  `start` of the earliest event in the experiment's recorded timing data —
  with hyphens inside the time part so the name stays one path component
  (example: `2026-12-03T11-26-00Z`).
- An experiment directory contains exactly the three files above, nothing
  else. Raw machine-readable data and build artifacts stay with the
  experiment's own artifacts (for example in `draft/examples/<package>/`)
  and are linked from the report, pinned to a commit.

## Error classes

Log and report tables classify errors by where they were caught:

| Class | Meaning |
| --- | --- |
| E1 | caught by the contract verifier (`verify_workspace` returned a contract error) |
| E2 | caught by the type checker, schema validation, or import validation |
| E3 | caught by the build or the compiler |
| E4 | noticed by the executing agent itself before running the tools (self-review) |
| E5 | manifested at binary run time |

## Standard phase flow

The experiment protocol names eight phases: `setup`, `learn`, `author`,
`verify`, `fix`, `build`, `run`, `report`. The diagram below is an
illustration of that protocol, not a measurement: a real experiment may
repeat or skip phases, and the recorded report defines what actually
happened.

```mermaid
flowchart LR
    T["task issued"] --> S["setup"]
    S --> L["learn"]
    L --> A["author"]
    A --> V["verify"]
    V -- "rejected" --> F["fix"]
    F --> A
    V -- "accepted" --> B["build"]
    B --> R["run"]
    R -- "defect" --> F
    R -- "green" --> P["report"]
    P --> C["final commit"]
```

## File templates

### `task.md`

Short metadata table, then the task text copied 1:1.

````markdown
# Task — <experiment title>

| Field | Value |
| --- | --- |
| Date | <YYYY-MM-DD> |
| Agent | <who or what executed the task> |
| Worktree | <absolute worktree path> |
| Branch | <branch name> |
| Experiment package | <path to durable artifacts, pinned> |
| Final commit | <full commit hash> |
| Commit(s) under test | <base commit of the toolchain state; the precommit/squash commits the verify and build rounds ran on; final commit — full hashes or a pointer to the per-round mapping in log.md> |

## Verbatim task text

Everything in the block below is the exact task the executing agent
received, without edits. Do not paraphrase, translate, reformat, or
correct it, including its original language. Corrections and commentary
belong in `report.md`.

```text
<the task text, copied 1:1>
```
````

### `log.md`

Chronological record of the execution. The event table is the measured core;
every number that is not measured must say so.

````markdown
# Log — <experiment title>

## Phases

| Phase | Interval (UTC) | Duration | Basis |
| --- | --- | --- | --- |
| learn | … | … s | approximate (executor estimate) |
| setup | … | … s | measured (phase anchors) |
| author | … | … s | … |
| verify | … | … s | … |
| fix | … | … s | … |
| build | … | … s | … |
| run | … | … s | … |
| report | … | … s | … |

`fix` intervals are typically interleaved with `verify` and `build` rather
than strictly sequential. Mark each row measured or approximate, and say
where an estimate comes from.

## Event table

One row per logged command or event, transferred verbatim from the
experiment's timing data (step, phase, start, duration, command, exit code,
outcome, notes). Keep the recorded row order and the recorded notes.

| # | Step | Phase | Start (UTC) | Duration (s) | Command | Exit | Outcome | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |

## Verbatim diagnostics

For each error, exactly as the tool printed it: class (E1–E5), verbatim
diagnostic text, cause, fix, and time to fix. Include recorded diagnostics
that the final classification left uncounted, and say so.

## Commit sequence

Every commit on the experiment branch in order: the base, precommit
checkpoints, the squashed `build-ok` commit, and the final commit, with
full hashes and times. Mark hashes that survive only in the local reflog.

## Recording notes

Anything that limits precision of the above: retrospective rows, rounded
durations, anchor rows that are estimates rather than measurements, gaps
between logged events.
````

### `report.md`

Self-contained summary. A reader must be able to interpret the outcome from
this file alone.

````markdown
# Report — <experiment title>

| Field | Value |
| --- | --- |
| Commit(s) under test | <base commit of the toolchain state; the precommit/squash/final commits the verification and build rounds ran on> |

## Objective
What the experiment set out to establish and why it matters to the toolchain.

## What was produced
The durable artifacts (package, functions, contracts), briefly.

## What worked
Verification, build, and run outcomes with exact numbers.

## What did not work or was difficult
Failures, workarounds, and their cost.

## Timings
The complete phase table (copied in full — do not link out for the
numbers), each row marked measured or approximate, plus the total. Include
the per-command breakdown where it matters.

## Error statistics
Counts by class E1–E5, each with cause, fix, and verbatim diagnostics.

## Assessment
What the experiment says about the toolchain, e.g. whether contracts caught
anything types or the build would have missed, and whether diagnostics
localized the fault.

## Improvements
Concrete, fact-backed changes for accuracy or speed, tied to rows in the
log.

## References
Pinned links to the artifacts and evidence.
````

## Rules

- **Language.** Write these documents in English (project language rule in
  [CONTRIBUTING.md](../../CONTRIBUTING.md)). Two things stay verbatim in
  their original language and form: the task text inside `task.md`, and
  quoted tool diagnostics.
- **`task.md` is verbatim.** Copy the task text 1:1, including its original
  language, headings, and any defects. Never edit it after the fact.
- **`log.md` is chronological.** Record the phases in order and every tool
  invocation with its command, exit code, and verbatim diagnostics. Keep the
  event table faithful to the recorded timing data, including failed and
  repeated attempts.
- **`report.md` is a summary and must stand alone.** Include the complete
  timing and error tables inside the report; a reader must not need the
  agent session or chat log to interpret the result.
- **Only real numbers.** Every duration, count, and hash must come from the
  recorded data or the repository. Mark measured values as measured and
  estimates as approximate, and say who estimated. Never invent or polish a
  measurement; a clean first-try run is a valid result.
- **Commit(s) under test are mandatory.** State the exact commit(s) the
  verification and build rounds ran on: the base commit that fixes the
  toolchain state, the per-round precommit or squashed commits, and the
  final commit. Verification evidence is meaningless without the revision
  it covers.
- **Pinned references.** Link artifacts by stable relative paths when they
  exist on the same branch; pin to a commit (and branch) when the artifact
  may not be merged — for example
  `draft/examples/<package>/ (branch <branch> @ <full hash>)`.
- **Diagrams only from the log.** Prefer Mermaid diagrams for flows that
  were actually observed, with every node and edge traceable to a logged
  event; label protocol illustrations as illustrative.

## Recorded experiments

- [`2026-12-03T11-26-00Z`](2026-12-03T11-26-00Z/report.md) — contract
  experiment: authoring, verification, native build, and execution of a
  small LLMLang program with `requires`/`ensures`/`error_guard` contracts.
  The experiment package is
  `draft/examples/0011-contract-experiment` on branch `issue-contract-experiment`
  @ `327cc79836723420e8c7099154cf1c32eeee075d` (not merged to the main branch at
  the time of writing; it may not be merged).
