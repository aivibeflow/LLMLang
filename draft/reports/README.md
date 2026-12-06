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
  (example: `2026-12-03T14-32-42Z`).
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

## Auxiliary scripts

Executing agents in the recorded runs needed client-side glue beyond the
MCP tools: authoring drivers, timing wrappers, harnesses, and diagnostics
scripts. This section holds the convention for such scripts — the typical
kinds, why they arise, the candidate toolchain features they point at, and
where each script must live — so future experiments do not reinvent the
wrappers and reviewers know what to expect. The per-run script reports
themselves live in each experiment's `report.md` under `Auxiliary scripts`,
not here. Scripts are experiment equipment; nothing here changes the
toolchain contract or adopts any design decision.

### Typical inventory

| Script kind | Purpose | Needed because |
| --- | --- | --- |
| Authoring driver | Drives the create, apply, verify, and commit chains and composes caller bodies between batches, substituting the 64-digit call pins returned in `identities`. | A braced source body accepts only literal hashes in `call(...)`, and the result of one `apply_change_set` is the only place its local-to-canonical identity map appears. |
| Identity capture file | Persists workspace IDs and the captured `identities` map across client invocations. | There is no persistent local-name-to-hash lookup; the map is returned exactly once, in the apply result. |
| Timing sandwich and JSONL appender | Wraps each client invocation, records start, duration, exit code, and command into one JSONL line. | An MCP call cannot measure itself, and shell or binary commands the agent runs exist only at the client; `log.md` requires this data verbatim. |
| Event-table renderer | Renders the JSONL timing data into the `log.md` and `STATS.md` tables. | The tables must be transferred verbatim from the recorded data; hand transcription has already cost one recorded run a lost row that had to be reconstructed. |
| Binary-run harness | Hex-encodes the expected stdout of a process case, runs the artifact, and compares exit status and streams. | Process cases record streams as hex bytes, and the artifact must be checked the same way outside the server's supervised runs. |
| Smoke re-import script | Imports the published package in fresh server processes, compares the snapshot ID, then opens a workspace, verifies, and builds. | One-shot CLI invocations open their own MCP sessions and cannot carry state between steps. |
| Infrastructure audit | Inspects `/proc/<pid>/environ`, `pgrep`, `systemctl cat`, `PATH`, and `sudo -n` when the verifier fails. | The refusal diagnostic names the missing executables but not where the server looked for them. |

One-line examples from the recorded task 001 runs — illustrations, not the
per-run record, which lives in each experiment's `report.md`:
`publish.py` and `author.py`/`fix_batches.py` as authoring drivers,
`state.json` and identity capture files, `timed_run.sh` with
`append_event.py` and inline heredocs for timing, `smoke.py` for the smoke
re-import.

### Inherent versus eliminable

Two kinds of glue are inherent under every channel:

- **Client-side timing.** The server supervises its own process cases, but
  any measurement of a client-invoked shell command or artifact run exists
  only at the client.
- **Client-side pin composition.** Exact call pins exist only after the
  callee's batch is applied and is returned in `identities`; until braced
  source accepts local pins, the caller bodies are composed between batches.

The remaining glue is a candidate for toolchain or protocol work. Each
item below was observed in one of the recorded task 001 runs, whose
`report.md` improvements sections carry the per-run accounting. Every item
is a research observation, not an accepted decision; the design work
belongs to the existing directions
[RT-19 — Toolchain Server and semantic development API](../../research/toolchain-and-collaboration/RT-19/RT-19-TOOLCHAIN-SERVER-AND-SEMANTIC-DEVELOPMENT-API.md)
and
[RT-20 — LLM patch planning, caller migration, hash propagation, and verified commit](../../research/toolchain-and-collaboration/RT-20/RT-20-LLM-PATCH-PLANNING-AND-HASH-PROPAGATION.md):

- Identity lookup by request-local ID after an apply, or a persistent
  local-name-to-hash mapping.
- A pipeline or session mode for the CLI client, carrying several
  `tools/call` requests over one MCP session.
- A per-call `duration_ms` in each tool result's `structuredContent`; the
  server's `LLMLANG_TIMING_DIR` journal already measures the server-side
  work.
- Symbolic or local pins in braced source, so one package ships in one
  batch and the authoring driver and batch fix-ups disappear almost
  entirely.
- `remove_object` accepting the expected implementation hash, an error that
  echoes the expected hash, or `content_hash` in `inspect_workspace`.
- A process-case payload in text, or a helper for hex encoding the expected
  stdout.
- A health resource, `llmlang://server/health`, exposing the resolved
  Boogie, Z3, and DOTNET paths and versions, or a fail-fast daemon start
  check with a precise diagnostic — the current refusal does not say what
  was searched.
- The JSONL-to-table renderer kept as a repository script by convention,
  not as an MCP feature.

### Rules for future runs

- **Commit durable harness scripts.** Scripts the reproducibility of the
  evidence rests on — the authoring driver, the smoke re-import, the
  binary-run harness — belong in the experiment's artifact directory next
  to the package, as `publish.py` and `build_and_run.py` live in the
  contract-experiment package pinned at `issue-contract-experiment` @
  `327cc79836723420e8c7099154cf1c32eeee075d`, and `managed.py` lives in
  `draft/examples/0010-balance-transfer/`. Pin the branch and commit when
  the directory is not merged.
- **Describe one-off glue in `log.md`.** Inline heredocs and throwaway
  helpers are acceptable; record what each one did and, where reasonable,
  the verbatim command.
- **Do not leave methodology evidence outside the repository.** A script
  that survives only in an agent session or chat log is not evidence; every
  script a run used is either committed or documented per the rules above.
- **Treat the timing harness as protocol equipment.** The measured core of
  `log.md` comes from the timing wrapper and the JSONL appender; their
  durations measure client-invoked commands, not server work, and are part
  of the experiment protocol rather than the toolchain.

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
between logged events. Name the scripts that recorded the events
themselves — the timing wrapper, the JSONL appender, any event-table
renderer — because the event table is only as faithful as the tooling
that produced it.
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

## Auxiliary scripts
| Script | Purpose | Why needed | Where it lives |
| --- | --- | --- | --- |

This section is mandatory and is filled in by the experiment's author: it
is the per-run script record behind the auxiliary scripts convention in
the reports README. One row per script or glue the experiment wrote: what
it does, why the stock tools were not enough, and whether it is committed
in the experiment's artifact directory or one-off inline (with the
verbatim command in `log.md`). An empty section is allowed only when the
experiment wrote no scripts at all, and must say so explicitly.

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
- **Phase attribution is canonical.** Attribute phases the same way in
  every run, or cross-run phase comparisons mislead: `author` covers the
  create call, the dependency imports, and the accepted apply batches;
  `verify` covers every `verify_workspace` call and the apply rounds it
  rejected; un-timed edits between failures are recorded as time-to-fix in
  `log.md` and stay out of the phase sums; `build` covers
  `commit_workspace`, the import-and-reverify smoke round for the
  check-in copy, and `build_package`; `run` covers only executions of the
  built artifact; `report` covers writing the documents and the squash.
- **Append timing rows immediately.** Append each timing-log row right
  after its measured sandwich completes. Late appends break the verbatim
  chain to the recorded data; a run that appends late must restore the
  rows verbatim in content and disclose the reconstruction in
  [Recording notes](#logmd).
- **Commit(s) under test are mandatory.** State the exact commit(s) the
  verification and build rounds ran on: the base commit that fixes the
  toolchain state, the per-round precommit or squashed commits, and the
  final commit. Verification evidence is meaningless without the revision
  it covers.
- **Auxiliary scripts are reported.** Document every script or glue the
  experiment wrote in the experiment's report: its name and kind, what it
  does, why the stock tools were not enough, and where it lives —
  committed in the experiment's artifact directory, or one-off inline with
  the verbatim command in `log.md`. The `Auxiliary scripts` section of
  `report.md` is where that record lives; the
  [auxiliary scripts inventory](#auxiliary-scripts) defines the kinds and
  the format.
- **Pinned references.** Link artifacts by stable relative paths when they
  exist on the same branch; pin to a commit (and branch) when the artifact
  may not be merged — for example
  `draft/examples/<package>/ (branch <branch> @ <full hash>)`.
- **Diagrams only from the log.** Prefer Mermaid diagrams for flows that
  were actually observed, with every node and edge traceable to a logged
  event; label protocol illustrations as illustrative.
