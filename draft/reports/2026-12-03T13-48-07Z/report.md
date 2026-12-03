# Report — 001 Safe Average and Checked Division

| Field | Value |
| --- | --- |
| Commit(s) under test | base 91632efedf0b6a3a3a311c02ac5f44629605d4b3 (toolchain state for the whole run; rounds 1 and the check-in smoke ran on the identical uncommitted tree at this base); precommit b5695d6dded98e194549a865bdf39347ecbab849 (round 2: import, verify, build, run); build-ok f9f63925173b245b03462c4e416b3426c30f2cac (squash of the precommit, identical tree); final commit — the commit introducing this report directory (report and statistics only, no package changes) |

## Objective

Measure how the LLMLang toolchain behaves in agent hands on a contract-first
task: author a program whose integer arithmetic cannot fail silently, have a
real verifier prove its contracts (overflow-free average over the full
`I64` domain; exact error guards for checked division; a precondition
discharged by a scalar caller component), build a native binary, run it, and
honestly record timings and error statistics of the whole workflow. The
default program shape from the task statement was used without
substitutions.

## What was produced

Package `0011-safe-average` (language version `1.5.7.0.0`, package version
`1.0.0`, snapshot
`b71df0ec8a56e410d2f00dc7474e216444c5f7fbfd9239fc98f6047d5a9f7a0f`),
checked in at `draft/examples/0011-safe-average/` with its thirteen table
dumps, `verification_runs.json` evidence, `verification/` reports, catalog
entry, `timing_log.jsonl`, `STATS.md`, and a requirement-to-code README.
Functions and contracts:

- `average(a: I64, b: I64) -> I64` — body computes `half = a / 2`,
  `remainder = a - 2 * half` for both operands, adds the halves, and
  corrects by the floor of the remainder sum through two `if` branches.
  Contract `03a953f0…` has one rule,
  `ensures (2 * result == a + b) or (2 * result == a + b - 1)` — exactly
  the floor average — and declares no errors, so verification proves the
  function returns on the whole `I64 × I64` domain with no
  `ArithmeticOverflow`.
- `div_checked(n: I64, d: I64) -> I64` — body `{ return n / d; }`.
  Contract `c8a5e2b9…`: `ensures result == quotient(n, d)`;
  `error_declaration DivisionByZero` with guard `d == 0`;
  `error_declaration ArithmeticOverflow` with guard
  `(n == -9223372036854775808) and (d == -1)`.
- `div_positive(n: I64, d: I64) -> I64` — body `{ return n / d; }` with
  `requires d > 0` and `ensures result == quotient(n, d)`, no declared
  errors.
- `halve(n: I64) -> I64` — the scalar caller component:
  `{ return call("<div_positive>", "<div_positive_contract>", n, 2); }`,
  `ensures result == quotient(n, 2)`; it discharges the callee's `d > 0`
  precondition by construction (literal `2`).
- `main() -> ExitStatus` — native entry point; exercises
  `average`/`div_checked`/`halve` through exact SPG pins, matches
  `Err(LlmlangError::DivisionByZero)` and
  `Err(LlmlangError::ArithmeticOverflow)`, prints seven deterministic
  report lines, exits 0. Its entry contract carries process case
  `SA-RUN-01` pinning the exact stdout bytes.

## What worked

Everything on the toolchain side passed on the first attempt:

- Three `apply_change_set` batches (revision 0 → 3) validated cleanly.
- `verify_workspace` (revision 3, `run_process_cases: true`): `ok: true`,
  `PARTIALLY_VERIFIED_AND_TESTED`, `failures: []`, `unsupported: []` —
  6.27 s. Formal status `PARTIALLY_VERIFIED` reflects the registered Linux
  x86-64 primitive assumptions of the `builtin`/`linux.syscalls` calls in
  `main`; all 5 `body_conformance` and 9 `call_compatibility` obligations
  are `VERIFIED` (16 `VERIFIED` + 2 `PASSED` rows in
  `verification_runs.json`).
- `commit_workspace` (recheck + publish): 3.60 s; the package embeds the
  verification evidence.
- `build_package` (`linux-x86_64`): 2.51 s; `verification_status:
  "unchecked"` as documented for builds.
- Six executions of the artifact across three build rounds: exit 0, empty
  stderr, byte-identical output every time:
  `average(-9223372036854775808, 9223372036854775807) = -1`,
  `average(3, 4) = 3`, `average(-3, -4) = -4`, `div_checked(20, 4) = 5`,
  `div_checked(1, 0) failed with DivisionByZero`,
  `div_checked(-9223372036854775808, -1) failed with ArithmeticOverflow`,
  `halve(7) = 3`. Both declared division errors fired exactly under their
  guards.
- Import smoke tests (twice): `import_package` on the checked-in directory
  recomputed the exact committed snapshot id, `verify_workspace` on the
  imported snapshot reproduced `PARTIALLY_VERIFIED_AND_TESTED`, and
  `build_package` reproduced a byte-identical run.

Working commands, verbatim (MCP calls were issued through
`connect_http` sessions of the bundled client against a private daemon on
127.0.0.1:18767 started as
`llmlang-server --daemon --listen 127.0.0.1:18767 --state-dir ~/tmp/llmlang-safe-average-state`):

```text
create_package      {name, language_version "1.5.7.0.0"}
import_package      {path: <repo>/draft/packages/builtin}          → 0.3.5
import_package      {path: <repo>/draft/packages/linux.syscalls}  → v6.12-6
apply_change_set    ×3 (contracts + scalar helpers; halve; entry contract + main + interface + bind)
verify_workspace    {run_process_cases: true}
commit_workspace    {run_process_cases: true}
build_package       {target: "linux-x86_64"}
import_package      {path: <repo>/draft/examples/0011-safe-average}  → same snapshot id
```

## What did not work or was difficult

- One E2 rejection: `apply_change_set` refused a `{"local":...}` contract
  reference across batches (`MissingReference`). Fix: canonical hash from
  the previous batch's `identities` map. Cost ≈ 30 s of diagnosis (the
  message itself was precise).
- Three E4 self-inflicted harness errors (no toolchain involvement): a
  timing-wrapper invocation dropped an argument twice (exit 126 before any
  tool ran; 32.05 s measured fix interval), and the first
  `timing_log.jsonl` was recreated mid-run, losing absolute timestamps —
  resolved by a clean instrumented restart of the entire flow.
- The `halve`/`div_positive` split was a deliberate design response to the
  documented fail-closed gate: a native `main` calling a callee with a
  `requires` rule would produce an unsupported obligation and a refused
  commit. Routing the precondition through the scalar caller kept
  `unsupported: []` empty.

## Timings

Complete phase table (copied from `log.md`; measured values come from
`timing_log.jsonl` anchors, learn is an estimate):

| Phase | Interval (UTC) | Duration | Basis |
| --- | --- | --- | --- |
| learn | before 13:45:46–13:48:07 | ≈ 1200 s | approximate (executor estimate) |
| setup | 13:48:07–13:48:27 | 20.05 s | measured |
| author | 13:48:32–13:48:41 | 8.90 s | measured |
| verify | round 1 43.94 s + smoke 5.42 s + round 2 6.68 s | 56.04 s total | measured |
| fix | 13:48:52–13:49:24 | 32.05 s | measured |
| build | 2.51 + 2.25 + 1.72 s | 6.48 s total | measured |
| run | 0.13 + 0.04 + 0.03 s | 0.20 s total | measured |
| report | 13:52:38–13:55:58 | 204.68 s | measured (interleaved with round 2 and the commits) |

Instrumented total (setup → report end): ≈ 471 s ≈ 7.9 min; with the
learn estimate ≈ 28 min. Sum of measured row durations alone: ≈ 265 s.
Verifier tool time across the four formal runs: 17.2 s
(6.27 + 3.60 + 3.33 + 4.04); builds 6.48 s; six binary runs 0.20 s.

## Error statistics

| Class | Count | Detail |
| --- | --- | --- |
| E1 (contract verifier) | 0 | every formal obligation and process case passed on each first toolchain attempt |
| E2 (type checker / schema validation / import) | 1 | `MissingReference` on a cross-batch local contract reference; fixed by canonical-hash reference |
| E3 (build / compiler) | 0 | all three builds succeeded first-try |
| E4 (self-review / executor tooling) | 3 | two harness invocation misfires (exit 126) + timing-log recreation forcing an instrumented restart |
| E5 (binary run time) | 0 | six runs, all exit 0, expected bytes |

Total attempts: 4 formal verifier invocations (all `ok`), 1 rejected
`apply_change_set`, 3 successful builds (+2 rebuilds inside the round-2/smoke
`build_package` calls), 6 binary runs. Verbatim diagnostics and fixes are in
`log.md`.

## Assessment

- Contracts caught nothing the type checker would have — nothing was
  offered for them to catch: the single E2 was a graph-reference mistake,
  and the E4s were executor tooling. The verifier's value here is the
  positive proofs, which neither the type checker, nor the compiler, nor
  the six concrete runs provide: `average` is proven overflow-free for all
  2⁶⁴ × 2⁶⁴ input pairs via a single `ensures` disjunction; `div_checked`
  errors are pinned to exactly two points of the input space; `halve`
  discharges `d > 0` by construction. The process case adds byte-exact
  executable evidence that the error paths actually fire.
- Diagnostics localized faults precisely. The `MissingReference` message
  named the unresolved object and its kind; no search was needed.
- The fail-closed unsupported-obligation gate shaped the architecture as
  documented in `draft/docs/native-package-authoring.md`: preconditions
  must be discharged in a scalar caller. Designing for the gate upfront
  (no `requires` on callees of `main`) avoided any rejection.
- Verdict: the contract-first workflow is fast and usable end to end —
  under 8 minutes instrumented, ~30 s of tool time for authoring, one
  verification round trip per check, with durable evidence the moment the
  workspace commits.

## Improvements

- A cross-batch `{"local":...}` could resolve through the server's
  `identities` history, or the `MissingReference` message could suggest the
  canonical-hash alternative (row: pre-restart batch 2).
- The `identities` map is only in the `apply_change_set` result; a resource
  view keyed by request-local id would remove the client-side state file
  (rows #8–#10 pass `state.json` between invocations).
- An example of a multi-batch native authoring flow exists in
  `draft/docs/native-package-authoring.md`; its statement that local pins
  do not resolve across batches is exactly what caught this executor — no
  change needed, only confirmation.

## Auxiliary scripts

The executor wrote its own glue for this run. None of it is part of the repository: every file lived in `~/tmp/opencode/safe-average/` outside the worktree and was deliberately not committed (the deliverables are the package, its timing data, and this report). The table is the record of what ran; each entry is re-creatable verbatim from its description.

| Script | Purpose | Why needed | Where it lives |
| --- | --- | --- | --- |
| `author.py` | MCP authoring driver with one subcommand per stage (`create`, `deps`, `batch1`–`batch3`, `verify`, `commit`, `build`) over a `connect_http` session; holds the function bodies and composes each batch's `call(...)` pins by substituting the 64-hex implementation/contract hashes taken from the previous batch's `identities` map | The pins must be complete 64-digit hashes that exist only in the `apply_change_set` result of the earlier batch, and the bundled CLI opens one session per invocation with no way to carry results across calls; the timing protocol also required every verifier/commit invocation to be a separately measured process, hence the subcommand-per-stage design | `~/tmp/opencode/safe-average/author.py` (not committed) |
| `smoke.py` | Import smoke-test driver: `import` the checked-in directory and assert the snapshot id equals the commit output, then `open`, `verify` (process cases), and `build`, passing `snapshot_id`/`workspace_id`/`revision` between separately timed invocations | Same one-shot-session limitation as `author.py`; the round-trip assertions (snapshot equality, report status) are client-side checks the CLI cannot express | `~/tmp/opencode/safe-average/smoke.py` (not committed) |
| `timed_run.sh` | Client-side timing wrapper: captures `date +%s.%N` around each command, records its exit code and verbatim shell-quoted command line, and appends one measured row to `timing_log.jsonl` | The statistics protocol demands a measured JSONL row for every verifier, build, and binary-run invocation; the server times only its own integration suites (`run_timing.py`), and MCP tool results carry no durations, so client-side wall-clock measurement is unavoidable for artifact runs and shell steps | `~/tmp/opencode/safe-average/timed_run.sh` (not committed) |
| `append_event.py` | Atomic appender for `timing_log.jsonl`: computes `duration_s` from the measured `start`/`end`, derives `outcome` from the exit code, and writes one JSON object per event | No repository tool writes this experiment-specific log format | `~/tmp/opencode/safe-average/append_event.py` (not committed) |
| `state.json`, `smoke_state.json` | Cross-invocation state files passing `workspace_id`, `revision`, identities, `snapshot_id`, and the artifact path between the staged `author.py`/`smoke.py` processes | Workspaces persist by ID but the one-shot CLI exposes no way to pass values between invocations except stdout scraping; the files are the minimal reliable channel | `~/tmp/opencode/safe-average/` (not committed) |
| Event-table generator (inline Python plus `log_header.md`/`log_tail.md` heredocs) | Renders the 31 JSONL rows verbatim into the Markdown event table of `log.md` and assembles the file around them | The report convention requires transferring every recorded row with its measured values; manual transcription would risk corrupting the measured data | `~/tmp/opencode/safe-average/` (generator and fragments; not committed) |

Reproducibility: because the scripts themselves are not committed, the authoritative record is this table plus the `command` column of the event table in `log.md` — each entry re-creates the exact invocation, and all measured data it produced is committed in `draft/examples/0011-safe-average/timing_log.jsonl`.

Candidate toolchain features that would shrink this glue: the request-local identity lookup is already recorded under Improvements above; the remaining candidates — a CLI pipeline mode (several `tools/call` in one session), server-measured durations in MCP tool results, and `--token-file`/daemon-readiness signaling — would remove the orchestration state files, most of the timing wrapper, and the token/loading shell glue, respectively.

## References

- Package: `draft/examples/0011-safe-average/` (branch `issue-safe-average`)
- Timing data: `draft/examples/0011-safe-average/timing_log.jsonl`
- Statistics: `draft/examples/0011-safe-average/STATS.md`
- Chronological log: `draft/reports/2026-12-03T13-48-07Z/log.md`
- Verbatim task: `draft/reports/2026-12-03T13-48-07Z/task.md`
- Snapshots: commit output and import both report
  `b71df0ec8a56e410d2f00dc7474e216444c5f7fbfd9239fc98f6047d5a9f7a0f`
