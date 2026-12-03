# Log — 2026-12-03T11-26-00Z (contract experiment)

Chronological execution log of the contract experiment
([task](task.md) · [summary](report.md)). The measured core is the 22-event
table below, transferred verbatim from `timing_log.jsonl` in
`draft/examples/0011-contract-experiment/` (branch
`issue-contract-experiment` @ `327cc79836723420e8c7099154cf1c32eeee075d`,
not merged; the full event table is preserved below).
All times below are UTC; the underlying JSONL records epoch seconds, and the
experiment's own STATS.md rendered them in local time (UTC+3). Durations are
copied verbatim as recorded. Environment: Boogie 3.5.8.0, Z3 4.8.12 (system),
rustc/cargo 1.95.0 via rustup, and the server built from this checkout
(rows 1–4).

**Commits under test.** The base commit for the whole experiment is
`4b5cf8f96f9606e4e4f15ea5819915a67c33ddd7` — the code and toolchain state:
no file outside `draft/examples/0011-contract-experiment/` changed between
the base and the final commit, and `draft/build/server` was not modified
during the experiment, so the daemon (built from the base tree at 11:32:49Z,
row 4, before the first precommit) and every verification and build round
ran against the base toolchain. Each verify/build round ran on the working
tree right after a precommit commit; the six precommits were squashed into
build-ok `020161fd`, and the final commit is `327cc798`. The per-round
mapping is in the [Commit sequence](#commits-under-test-per-round) section.

## Phases

Wall-clock phases, marked measured or approximate. `fix` is interleaved with
`verify`/`build` rather than strictly sequential.

| Phase | Interval (UTC) | Duration | Basis |
| --- | --- | --- | --- |
| learn | ≈ 11:26:00 → 11:31:48 | ≈ 348 s | approximate — executor estimate (anchor row 20), not a shell measurement |
| setup | 11:31:48 → 11:37:09 | ≈ 322 s | measured (phase anchors); the five instrumented commands inside sum to 118.9 s |
| author | 11:37:09 → 11:39:38 | 148.1 s | approximate — executor estimate (anchor row 21), not a shell measurement |
| verify | 11:39:38 → 11:43:24 | ≈ 227 s | measured (phase anchors); the five logged verify runs sum to 23.0 s — the rest is fix loops and interleaved work |
| fix | interleaved (rows 8, 12, 16) | 110.0 s | measured rows, recorded retrospectively: 60.005 + 30.002 + 20.002 s |
| build | 11:44:06 → 11:45:27 | ≈ 81 s | measured (phase anchors); the five logged build commands sum to 4.8 s |
| run | 11:44:33 → 11:44:34, inside build-and-run-2 | 1.1 s | measured (row 22) |
| verification of the checked-in copy | 11:45:38 → 11:45:41 | 3.5 s | measured (row 18) |
| report | 11:45:27 → 11:48:35 (final commit) | ≈ 188 s | measured from git commit dates; the JSON report row (row 19) records a 300.0 s approximate interval overlapping earlier phases |

**Total.** Measured span inside the log: 1355 s from the learn-phase anchor
start (11:26:00Z) to the amended final commit `327cc798` (11:48:35Z) — 1323 s
to its author time (11:48:03Z); the phase durations above sum to ≈ 1318 s.
The overall duration of the experiment session is ≈ 2155 s (approximate); the
remainder is session time not covered by the logged events.

## Event table (22 events, verbatim from timing_log.jsonl)

Row order and notes are copied verbatim from the JSONL; commands are
abbreviated exactly as the source abbreviates them. The recorded file order
is not strictly start-time ordered (see Recording notes).

| # | Step | Phase | Start (UTC) | Duration (s) | Command | Exit | Outcome | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | toolchain-check | setup | 11:32:42.3 | 0.363 | `rustc --version; cargo --version` | 0 | ok | rustc 1.75 system; rustup default 1.95.0; cargo via ~/.cargo/bin; >=1.85.1 required |
| 2 | boogie-check | setup | 11:32:42.7 | 0.382 | `DOTNET_ROOT=$HOME/.dotnet boogie /version` | 0 | ok | Boogie program verifier version 3.5.8.0, Copyright (c) 2003-2014, Microsoft. |
| 3 | z3-check | setup | 11:32:43.2 | 0.006 | `z3 --version` | 0 | ok | Z3 version 4.8.12 - 64 bit; system z3 4.8.12, CI pins 4.13.3 - version gap noted |
| 4 | cargo-build-server | setup | 11:32:49.7 | 117.855 | `cargo build --locked --manifest-path draft/build/server/Cargo.toml` | 0 | ok | Compiling tower v0.5.3    Compiling llmlang-spg v0.1.0 (/home/iu.diachenko/wt/LLMLang/issue-contract-experiment/draft/build/library)    Compiling hyper-util v0.1.21    Compiling axum v0.8.9    Compiling lz4 v1.28.1    Compiling llmlang-server v0.1.0 (/home/iu.diachenko/wt/LLMLang/issue-contract-experiment/draft/build/server)     Finished `dev` profile [unoptimized + debuginfo] target(s) in 1m 57s |
| 5 | daemon-handshake | setup | 11:37:09.6 | 0.272 | `python3 draft/build/server/mcp_client.py initialize --url $url` | 0 | ok | MCP initialize over Streamable HTTP with bearer token |
| 6 | publish-run-1 | verify | 11:39:38.0 | 5.79 | `PYTHONPATH=draft/build/server python3 draft/examples/0011-contract-experiment/publish.py --url $url --packages .../draft/packages` | 0 | ok | author + verify_formal + verify_with_cases + commit_workspace in one script run |
| 7 | publish-run-2 | verify | 11:41:50.3 | 1.189 | `PYTHONPATH=draft/build/server python3 draft/examples/0011-contract-experiment/publish.py --url $url --packages .../draft/packages` | 1 | error | after E1 fix: mean_checked call routed through scalar caller mean_of_split; per-step elapsed_s in script output |
| 8 | publish-run-2-error | fix | 11:40:25.9 | 60.005 | `PYTHONPATH=... publish.py (run aborted before verification)` | 1 | error | E4: script defect, verbatim: ValueError: unexpected '{' in field name - MEAN_OF_SPLIT_BODY.format() collided with the braced LLMLang body; replaced str.format with an f-string builder mean_of_split_body() |
| 9 | publish-run-3 | verify | 11:42:26.0 | 6.569 | `PYTHONPATH=draft/build/server python3 draft/examples/0011-contract-experiment/publish.py --url $url --packages .../draft/packages` | 0 | ok | full author + verify + commit after E1+E4 fixes; per-step elapsed_s in publish3.log |
| 10 | publish-run-4 | verify | 11:43:18.8 | 5.959 | `PYTHONPATH=draft/build/server python3 draft/examples/0011-contract-experiment/publish.py --url $url --packages .../draft/packages` | 0 | ok | after E3 fix: main unwraps Result from each contract-backed call via match before comparing |
| 11 | build-and-run-1 | build | 11:44:06.2 | 1.49 | `PYTHONPATH=... build_and_run.py --url $url --package <committed-package> --keep ~/tmp/contract-experiment-bin` | 1 | error | import committed package, build_package linux-x86_64, run artifact in 3 modes (plain, /dev/full, broken pipe) |
| 12 | broken-pipe-harness-error | fix | 11:43:29.9 | 30.002 | `build_and_run.py harness fix` | 1 | error | E4: harness defect found while evaluating run 1 - parent held the pipe read end open so the child never saw EPIPE (exit 0 was correct program behavior); fix: close read end before spawning the child |
| 13 | build-and-run-2 | build | 11:44:33.1 | 1.119 | `PYTHONPATH=... build_and_run.py --url $url --package <committed-package> --keep ~/tmp/contract-experiment-bin` | 0 | ok | re-import + build_package + 3 run modes after harness fix |
| 14 | checked-in-import-check | build | 11:45:07.1 | 0.09 | `import_package(<example folder>) + build_package + run` | 1 | error | validate the checked-in copy (tables without verification/ evidence dir) imports and builds |
| 15 | checked-in-import-check | build | 11:45:14.1 | 0.724 | `PYTHONPATH=draft/build/server python3 - (import_package example folder + build_package + run)` | 0 | ok | script ran but import_package returned IoError (see checked-in-import-check-error row); command exit code 0 refers to the wrapper script; verbatim: {"code": "IoError", "message": "No such file or directory (os error 2)"} |
| 16 | checked-in-import-check-error | fix | 11:44:41.0 | 20.002 | `PYTHONPATH=draft/build/server python3 - (import_package example folder)` | 1 | error | E2/E3-class import failure, verbatim: {"code": "IoError", "message": "No such file or directory (os error 2)"} - checked-in copy lacked the verification/ evidence directory referenced by verification_runs.json; fix: copy the verification/ directory into the example folder |
| 17 | checked-in-import-check-2 | build | 11:45:26.2 | 1.383 | `PYTHONPATH=draft/build/server python3 - (import_package example folder + build_package + run)` | 0 | ok | after adding verification/ evidence dir |
| 18 | verify-checked-in | verify | 11:45:38.3 | 3.48 | `PYTHONPATH=draft/build/server python3 - (open_workspace + verify_workspace run_process_cases on checked-in snapshot)` | 0 | ok | verification evidence for the checked-in package import |
| 19 | report-docs | report | 11:42:50.2 | 300.002 | `write README.md + STATS.md, amend timing rows, squash precommits, final commit` | 0 | ok | approximate interval: documentation writing after the last verification run |
| 20 | learn-phase-anchor | learn | 11:26:00.0 | 348.0 | `(documentation reading between tool calls, not a shell command)` | 0 | ok | approximate anchor: README.md, AGENTS.md, CONTRIBUTING.md, draft/docs/{bootstrap,server,lang}.md, examples READMEs, calculator package dump, draft/build/server README, MCP test fixtures |
| 21 | author-phase-anchor | author | 11:37:09.9 | 148.1 | `(file writing between tool calls, not a shell command)` | 0 | ok | program and contract design; wrote draft/examples/0011-contract-experiment/publish.py and build_and_run.py |
| 22 | run-artifact-rounds | run | 11:44:33.1 | 1.1 | `build_and_run.py run_artifact subprocess checks (inside build-and-run-2)` | 0 | ok | 3 run modes: plain (exit 0, PASS line), stdout to /dev/full (exit 1), stdout to broken pipe (exit 1) |

## Verbatim diagnostics

### E1 — caught by the contract verifier (1)

Unsupported obligation returned by `verify_workspace` in publish-run-1:

```json
{"kind": "callee_precondition", "implementation_hash": "b3c551ed…(main)", "callee_impl_hash": "f7200f37…(mean_checked)", "contract_hash": "99031f43…", "reason": "the verifier has no applicable model for the reachable native primitives"}
```

Commit refusal from `commit_workspace` in the same run:

```json
{"code": "VerificationFailed", "message": "required obligations are unsupported"}
```

Cause: `mean_checked` (whose contract has a `requires`) was called directly
from the native `main`; call obligations are keyed by their caller, and a
native caller body is outside the scalar proof fragment. Fix: added the
total scalar caller `mean_of_split`, which proves the precondition from the
type bounds of `x / 2` and `y / 2`; `main` now calls `mean_of_split`. Fixed
between publish-run-1 (ends 11:39:44Z) and publish-run-3 (starts 11:42:26Z),
interleaved with the E4 script fix; the exact fix-only interval is not
separately recorded. The experiment's assessment: this remedy required
understanding the proof architecture and cost the largest share of the fix
loop.

### E3 — caught by the build/compiler (1)

rustc E0308 in the generated native `main`, four comparison sites
(publish-run-3, in `verify_with_cases` and again at `commit`):

```text
error[E0308]: mismatched types … expected `Result<i64, LlmlangError>`, found integer
```

Cause: in native source every contract-backed call returns
`Result<I64, LlmlangError>`, while `main` compared call results with plain
integers. Fix: wrapped each call in
`match … { Ok(value) => value, Err(_) => -1 }` (and matched
`Err(LlmlangError::…)` for the error cases) before comparing. Fixed between
publish-run-3 (ends 11:42:33Z) and publish-run-4 (starts 11:43:19Z).

### E4 — noticed by the agent before running the tools (3)

1. Script crash before verification (publish-run-2, row 8):

   ```text
   ValueError: unexpected '{' in field name
   ```

   Cause: `MEAN_OF_SPLIT_BODY.format()` collided with the braced LLMLang
   body. Fix: replaced `str.format` with an f-string builder
   `mean_of_split_body()`. Recorded fix interval: 60.0 s.

2. Broken-pipe harness defect found while evaluating build-and-run-1
   (row 12): the parent kept the pipe read end open, so the child never saw
   EPIPE — the child exiting 0 was correct program behavior, and the check
   wrongly expected nonzero. Fix: close the read end before spawning the
   child. Recorded fix interval: 30.0 s.

3. One invocation missed `PYTHONPATH=draft/build/server` (E4 per the
   experiment's own classification; the fast 0.09 s exit-1 failure of row 14,
   whose recorded command lacks the `PYTHONPATH=draft/build/server` prefix
   present in the neighboring rows):

   ```text
   ModuleNotFoundError: mcp_client
   ```

   Fix: rerun with `PYTHONPATH` set (row 15, seven seconds later). 

### Recorded but uncounted: checked-in import `IoError`

```json
{"code": "IoError", "message": "No such file or directory (os error 2)"}
```

The log notes call this an "E2/E3-class import failure" (row 16), but the
final classification in the experiment's STATS.md counts E2 = 0 and E3 = 1
(the rustc error), so this diagnostic is recorded here but uncounted in the
E1–E5 totals. Cause: the checked-in copy lacked the `verification/` evidence
directory referenced by `verification_runs.json`. Fix: copy the
`verification/` directory into the example folder (rows 15 → 17). Recorded
fix interval: 20.0 s.

## Commit sequence

| # | Commit | Time (UTC) | Message | Note |
| --- | --- | --- | --- | --- |
| base | `4b5cf8f96f9606e4e4f15ea5819915a67c33ddd7` | 2026-12-02 21:26:46 | Verify exact read-only calls through named parent subobjects (#869) | branch base |
| 1 | `d498485c3632c9cc24c16e78e6b540254f23f2e6` | 2026-12-03 11:39:29 | precommit | reflog only — squashed away |
| 2 | `f57677ebbfa15729398bdd58646a8c83534245b1` | 2026-12-03 11:41:46 | precommit | reflog only — squashed away |
| 3 | `f5d4ffb42a132e7d7d327041c9ef45e3838af52b` | 2026-12-03 11:42:23 | precommit | reflog only — squashed away |
| 4 | `18fa33d4fceec5323c3ee34d599e52a636025bb8` | 2026-12-03 11:43:16 | precommit | reflog only — squashed away |
| 5 | `d1e88494ba45c4e66be479a1cfcfa80b47abd548` | 2026-12-03 11:44:03 | precommit | reflog only — squashed away |
| 6 | `b3154fc57e530b5df2332f311cad0f004a6729c3` | 2026-12-03 11:44:30 | precommit | reflog only — squashed away |
| — | reset to base | 2026-12-03 11:47:50 | — | reflog only — squash preparation |
| 7 | `020161fdd93cb11a67f60d9e8ef8f70203d0f739` | 2026-12-03 11:48:00 | build-ok | squash of the six precommits |
| 8 | `1b57dc9e35477f476859dc59a1f0f3faff795395` | 2026-12-03 11:48:03 | Add the 0011 contract experiment example | amended immediately |
| 9 | `327cc79836723420e8c7099154cf1c32eeee075d` | 2026-12-03 11:48:35 | Add the 0011 contract experiment example | final commit (amend of 1b57dc9e) |

The precommit hashes survive only in this worktree's reflog; the branch
history is `4b5cf8f9` → `020161fd` (build-ok) → `327cc798` (final).

### Commits under test per round

The precommit commits survived the squash in this worktree's reflog (the
objects still resolve), so the exact commit each round ran on is
recoverable: each precommit lands 2–4 s before its run, and its diff
matches the fix narrative of that round.

| Round (event rows) | HEAD at run time | State under test |
| --- | --- | --- |
| publish-run-1 (row 6, 11:39:38Z) | `d498485c3632c9cc24c16e78e6b540254f23f2e6` (precommit, 11:39:29Z) | initial authoring state: publish.py first committed (+301 lines) |
| publish-run-2 (row 7, 11:41:50Z) | `f57677ebbfa15729398bdd58646a8c83534245b1` (precommit, 11:41:46Z) | after the E1 fix: mean_checked call routed through mean_of_split (publish.py +50/−13) |
| publish-run-3 (row 9, 11:42:26Z) | `f5d4ffb42a132e7d7d327041c9ef45e3838af52b` (precommit, 11:42:23Z) | after the E4 fix: f-string body builder (publish.py +11/−10) |
| publish-run-4 (row 10, 11:43:19Z) | `18fa33d4fceec5323c3ee34d599e52a636025bb8` (precommit, 11:43:16Z) | after the E3 fix: main unwraps Result before comparing (publish.py +19/−9) |
| build-and-run-1 (row 11, 11:44:06Z) | `d1e88494ba45c4e66be479a1cfcfa80b47abd548` (precommit, 11:44:03Z) | build_and_run.py first committed (+101 lines) |
| build-and-run-2 (row 13, 11:44:33Z) | `b3154fc57e530b5df2332f311cad0f004a6729c3` (precommit, 11:44:30Z) | after the E4 harness fix: close the pipe read end (build_and_run.py +3/−2) |
| checked-in import checks and re-verification (rows 14–18, 11:45:07–11:45:41Z) | `b3154fc5…` (HEAD) plus uncommitted working-tree content | the checked-in package tables and the `verification/` evidence directory (copied during the row 16 fix) were uncommitted at run time; they first became committed content in the squash `020161fd` |

The toolchain under test never changed: the diff from the base `4b5cf8f9`
to the squash `020161fd` touches only files under
`draft/examples/0011-contract-experiment/` (48 files, 584 insertions), the
final `327cc798` adds README.md, STATS.md, and three timing rows on top
(3 files, 209 insertions), and `draft/build/` is unchanged.

## Recording notes

- **Approximate values.** The learn and author phases are executor estimates
  (anchor rows 20 and 21), not shell measurements. The report-phase
  wall-clock is derived from git commit dates, not from the JSONL; the JSONL
  report row (row 19) records a 300.0 s approximate interval that overlaps
  earlier phases — documentation was written interleaved from 11:42:50Z.
- **Retrospective fix rows.** The three fix rows (8, 12, 16) and the report
  row have near-round durations (60.005, 30.002, 20.002, 300.002 s), and
  their recorded start times do not always precede the runs they diagnose
  (row 8 starts before row 7; row 12 before row 11; row 16 before rows 14
  and 15). The report row's own command includes "amend timing rows", so
  these rows were reconstructed after the fact. Treat them as approximate;
  the sub-second-precision command rows are the reliable measured core.
- **Row order.** The table keeps the JSONL file order, which is not strictly
  start-time ordered: the anchor rows (20–22) are appended at the end, and
  two rows share the step name `checked-in-import-check` (rows 14 and 15).
- **Gaps.** The 42 s between the end of the verify phase (11:43:24Z) and the
  start of the build phase (11:44:06Z) is only partially covered by the
  recorded fix row 12 (11:43:29.9 → 11:43:59.9Z).
