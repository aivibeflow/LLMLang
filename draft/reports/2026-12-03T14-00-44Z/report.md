# Report — Safe Average and Checked Division (agent test task 001)

| Field | Value |
| --- | --- |
| Commit(s) under test | base `91632efedf0b6a3a3a311c02ac5f44629605d4b3`; precommit `64aa1e4ad7cf53ab9c788cbbfe5a62de3c98b82c` (verify round 1, interrupted by the infrastructure outage); precommit `691f98ccc2e249c49d2e453f4b97f9958b1e83e8` (verify round 2 — the successful verification, process-case run, and stored evidence); precommit `6879641e0b7f0fd06a543607a67ce62853f62717` (publish/build/run round); the three precommits were squashed into the `build-ok` commit, followed by the final deliverables commit (hashes in the branch log; a report cannot contain its own commit hash). Per-round mapping: log.md. |

## Objective

Exercise the LLMLang toolchain end to end as an agent would: author a small
native package whose integer arithmetic cannot fail silently, specify it
with formal contracts, verify it with the real Boogie/Z3 backend over MCP,
build it natively, run it, and honestly measure the work (timings, error
taxonomy). The result informs how well contracts, diagnostics, and the
publish/build pipeline support autonomous authoring.

Integration channel: every toolchain interaction went through the LLMLang
MCP tools (`llmlang_create_package`, `llmlang_import_package`,
`llmlang_apply_change_set`, `llmlang_verify_workspace`,
`llmlang_commit_workspace`, `llmlang_build_package`,
`llmlang_inspect_workspace`, `list_mcp_resources`) against the running
system daemon (`llmlang-mcp.service`, state dir `~/tmp/llmlang-daemon`). No
own daemons, no direct HTTP, no service lifecycle changes by the agent.

## What was produced

Package `0011-safe-average` (version `1.0.0`, snapshot
`eab4dd4873548c3187330cf4c4619dae88344c3b77e585b3c8079b01e1adef68`),
checked in at `draft/examples/0011-safe-average/` with the complete commit
output: `package.json` (`entry_point: null`), `manifest.json`
(`builtin 0.3.5`, `linux.syscalls v6.12-6`, language `1.5.7.0.0`), thirteen
table dumps with `.gitattributes`, three evidence reports under
`verification/`, `README.md`, `STATS.md`, `timing_log.jsonl`, and a catalog
entry in `draft/examples/README.md`.

Program (functions and verbatim contracts):

- `average(a: I64, b: I64) -> I64` — `ensures result == quotient(a + b, 2)`;
  computes the truncated-toward-zero average of the full `I64` domain with
  no overflowing intermediate (halves first, then a remainder-sum case
  correction); proven overflow-free by the verifier.
- `div_checked(n: I64, d: I64) -> I64` — `ensures result == quotient(n, d)`;
  `error_declaration DivisionByZero` with guard `d == 0`;
  `error_declaration ArithmeticOverflow` with guard
  `n == -9223372036854775808 and d == -1`.
- `quotient_by(n: I64, d: I64) -> I64` — `requires d > 0`;
  `ensures result == quotient(n, d)` (the precondition carrier).
- `halve(n: I64) -> I64` — `ensures result == quotient(n, 2)`; the dedicated
  scalar caller component that discharges the `requires d > 0` precondition
  by construction (calls `quotient_by(n, 2)`), keeping the
  callee-precondition obligation out of the native `main`.
- `main() -> ExitStatus` — native entry with exact SPG call pins; exercises
  `average` on the extreme pairs (`I64::MIN, I64::MAX` and
  `I64::MIN, I64::MIN`), `halve(-7)`, and both `div_checked` error outcomes;
  prints seven deterministic lines; carries process case `PT-0011-01`
  (byte-exact stdout, exit 0).

## What worked

Everything except the infrastructure outage (below) worked on the first
attempt:

- `apply_change_set` ×3: all accepted first try (revisions 0→1→2→3).
- `verify_workspace` (round 2): `ok: true`,
  `PARTIALLY_VERIFIED_AND_TESTED`, `scalar_status: VERIFIED` — all four
  scalar obligations verified (body, refinement, inhabited domains; Boogie
  3.5.8.0 + Z3 4.8.12; "8 verified" plus 2 expected input-domain witness
  probes) — and `process_status: PASSED`: the server compiled the revision
  and ran `PT-0011-01`, observing byte-exact stdout (295 bytes), empty
  stderr, exit 0.
- `commit_workspace`: published the package into the shared state dir
  (snapshot `eab4dd48…`, path
  `~/tmp/llmlang-daemon/packages/0011-safe-average/1.0.0`) under the
  fail-closed evidence policy (`PARTIALLY_VERIFIED_AND_TESTED` — exact
  registered builtin primitive assumptions and the `write` syscall
  boundary; no unsupported obligations).
- `build_package`: artifact built in ~8.4 s and ~9.4 s (commit snapshot and
  re-imported check-in snapshot respectively); both runs of the binary
  exited 0 with stdout byte-exact against the expected payload and empty
  stderr (~6 ms and ~10 ms).
- Import smoke test: re-importing the checked-in directory reproduced the
  exact commit `snapshot_id`, confirming the checked-in bytes (including
  `verification/` evidence) match the recomputed identity.

## What did not work or was difficult

- **Infrastructure outage (E-infrastructure, outside the E1–E5 agent-error
  taxonomy):** the first `verify_workspace` failed with
  `"Boogie and Z3 executables are required"` because the daemon had been
  restarted at ~13:07 UTC without the verifier toolchain environment
  (`BOOGIE`/`Z3`/`DOTNET_ROOT`/`RUSTC`). The agent audited the daemon
  environment (`/proc/<pid>/environ`), confirmed no compliant fix existed
  (no writable PATH directory, no root, service restart forbidden by the
  task rules), and stopped for an operator decision. The operator added a
  second EnvironmentFile with absolute tool paths and restarted the
  service. The open workspace survived the restart, so no re-authoring was
  needed. Cost: ~608 s of wall clock that is not agent work.
- **Timing-log bookkeeping (disclosed, not program errors):** one row's end
  time was first recorded as an estimate and corrected to a measured bound;
  one row was lost to a scripting error and reconstructed from measured
  date calls with a disclosure note.
- No contract, type, build, or runtime errors occurred at any point.

## Timings

Complete phase table (copied from STATS.md / timing_log.jsonl; every MCP
duration includes the sandwich overhead — two bash `date` calls, ~10 ms
each, plus tool dispatch; total overhead across 15 MCP events is bounded by
roughly 0.3 s):

| Phase | Duration (s) | Events | Basis |
| --- | --- | --- | --- |
| setup | 17.53 | 2 | measured (1 end approximated) |
| learn | 290.80 | 4 | measured anchors around file reads |
| author | 124.71 | 6 | measured; 1 upper bound (batch2) |
| verify | 86.13 | 6 | measured (3 precommits, 2 verify runs, 1 commit_workspace) |
| infra-recovery | 621.34 | 2 | 608.47 s operator outage + 12.88 s measured inspect |
| build | 30.40 | 4 | measured; 1 approximated (check-in copy) |
| run | 0.02 | 2 | measured |
| report | 123.82 | 1 | measured anchors around document writing |
| **Total (agent work, excluding outage)** | **~686** | | excludes the 608.47 s operator window |
| Total wall clock | ~1614 | | includes the outage |

The report phase excludes its own finalization tail (~2 minutes: report.md,
this table regeneration, squash/final commits) — disclosed in log.md.

Per-command highlights: verify round 2 took 31.4 s including process-case
compilation and execution; commit 10.6 s; builds 8.4 s / 9.4 s; binary runs
6 ms / 10 ms.

## Error statistics

| Class | Count | Detail |
| --- | --- | --- |
| E1 (contract verifier) | 0 | no contract rejection ever occurred |
| E2 (type checker / schema / import) | 0 | all batches validated first try |
| E3 (build / compiler) | 0 | both builds succeeded first try |
| E4 (self-review) | 0 program errors | 2 timing-log bookkeeping corrections, disclosed |
| E5 (binary run) | 0 | both runs byte-exact |

Attempts: `verify_workspace` 2 (1 infrastructure tool error, 1 success),
`commit_workspace` 1, `build_package` 2, `import_package` 3, binary runs 2,
`apply_change_set` 3 — every attempt logged in timing_log.jsonl.

Verbatim diagnostics (full text in log.md):

```text
"diagnostic":"Boogie and Z3 executables are required"
```

```text
Boogie program verifier finished with 8 verified, 2 errors
```

```text
input-domain witness requested
Execution trace:
    obligations.bpl(50,3): anon0
```

(The two Boogie "errors" are the expected input-domain witness probes;
`expected_input_domain_probe_errors: 2` in the report.)

## Assessment

- **Did contracts catch anything types/build would not?** The verifier's
  value here is not a caught bug — the program was correct first-try — but
  the *proof of the hard property*: that `average` produces
  `quotient(a + b, 2)` with no overflow for every `I64` input pair. No
  type system or compiler check could establish that; the Rust build only
  sees my correction arithmetic, not the mathematical claim. The
  `callee_precondition` obligation additionally forced the
  architecture-level decision the task asked for: a native `main` cannot
  carry call-precondition proofs (fail-closed `UNSUPPORTED`), so the
  precondition lives in the scalar caller `halve`, where it is proven.
- **Did diagnostics localize problems?** The one failure was an environment
  error, and its single-line diagnostic named the missing precondition
  exactly ("Boogie and Z3 executables are required"); localizing the root
  cause (daemon environment) took an audit, not guesswork, guided by the
  documented resolution order. The success report was precise down to
  per-obligation status, witness arguments for domain inhabitability, and
  the expected-probe classification — enough to trust the result without
  re-reading Boogie output.
- **Verdict:** the contract-first workflow is effective for exactly the
  class of program this task targets: small total functions where the
  interesting claim is arithmetic, not control flow. The fail-closed
  unsupported-obligation gate shaped the program structure in the intended
  direction, and the whole verify→publish→build→run cycle is fast enough
  (≈86 s of tool time for the full publish round) to stay inside an
  agent's inner loop. The one operational risk observed is
  environmental: scalar verification silently depends on the daemon's
  process environment, and the failure mode (tool error at first verify,
  not at daemon startup) surfaces late.

## Improvements

- Fail daemon startup (or expose a health/metadata resource) when the
  verifier toolchain is unresolvable, so the gap surfaces at service start
  rather than at the first proof (tied to the verify-round1 event).
- Report which environment variables were consulted in the diagnostic, e.g.
  `BOOGIE unset and boogie not on PATH` (log.md, event 14).
- `shutil.which`-style resolution happens per proof; surfacing the resolved
  tool paths in `tools` was helpful (Boogie/Z3 versions and digests in the
  round-2 report) — keeping that in failure reports too would shorten
   audits.

## Auxiliary scripts

The MCP channel needed no persistent scripts: all the glue was one-shot inline shell/python fragments (heredocs) between tool calls, none of which touched the toolchain beyond ordinary MCP calls and plain git/bash.

| Script | Purpose | Why needed | Where it lives |
| --- | --- | --- | --- |
| Sandwich timer + `timing_log.jsonl` appender (~12 inline fragments) | A `date` sandwich before/after each MCP call, JSON-line assembly, and append | The protocol requires measured wall-clock time for every verify/build/run; an MCP call cannot be timed from within a single step, so the timer lives on the client only | Inline one-shot; the intervals and rows are verbatim in `timing_log.jsonl` and the event table of [log.md](log.md) |
| Expected-stdout hex encoder + run comparator | Python assembly of the expected 295-byte stdout and its hex encoding for process case `PT-0011-01`; bash `xxd -p` capture-and-compare for the two binary runs | The `process_case` format accepts stdout only as hex bytes and no helper tool exists for it; artifact execution is deliberately client-side (`build_package` returns the path) | Inline; the payload is stored hex-encoded in the package's `contract_rules.json` and `verification/` |
| Event/phase table generator | Python conversion of the 26 `timing_log.jsonl` rows into the verbatim Markdown table, plus recomputation of the UTC intervals and phase sums for `log.md` and `STATS.md` | The convention requires verbatim transfer, and manual transcription of 26 × 9 cells is error-prone (one row was lost to an append scripting error and honestly reconstructed) | Inline; the generated tables are committed artifacts in `log.md` and `STATS.md` |
| Infrastructure audit | `/proc/<pid>/environ` (with the token masked), `pgrep`, `systemctl --user cat`, a check of the daemon's writable PATH directories, and a `sudo -n` probe | The "Boogie and Z3 executables are required" diagnostic does not say which paths were consulted, and the root cause (the daemon's missing toolchain environment) required operator-level evidence | Inline bash commands; the checks and findings are verbatim in the log (events 14–16) |

Reproducibility: every MCP call, build, import, and run is reproducible from the verbatim `command` column of the event table in [log.md](log.md) plus the stored expected payload in `contract_rules.json`; the inline fragments were not preserved as files, and the table formats and sums are computed deterministically from the committed `timing_log.jsonl`.

Toolchain candidates: a duration/server-timestamp echo in the `structuredContent` of every tool result (would remove the sandwich), a plain-text or hex-helper option for the `process_case` payload (would remove the encoder), and health/fail-fast diagnostics — already proposed in the Improvements section of this report.md (would remove the audit).

## References

- Package (branch `issue-safe-average-mcp`): `draft/examples/0011-safe-average/`
- Raw timing data: `draft/examples/0011-safe-average/timing_log.jsonl`
- Statistics: `draft/examples/0011-safe-average/STATS.md`
- This experiment: `draft/reports/2026-12-03T14-00-44Z/`
- Published package in shared server state: `~/tmp/llmlang-daemon/packages/0011-safe-average/1.0.0` (snapshot `eab4dd4873548c3187330cf4c4619dae88344c3b77e585b3c8079b01e1adef68`)
