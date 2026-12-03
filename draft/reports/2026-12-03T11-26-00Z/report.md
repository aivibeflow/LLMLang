# Report — 2026-12-03T11-26-00Z (contract experiment)

## Commits under test

- **Base:** `4b5cf8f96f9606e4e4f15ea5819915a67c33ddd7` — the code and
  toolchain state for the whole experiment. Nothing outside
  `draft/examples/0011-contract-experiment/` changed between the base and
  the final commit (`draft/build/server` unmodified), so the daemon — built
  from the base tree at 11:32:49Z, before the first precommit — and every
  verification and build round ran against the base toolchain.
- **Rounds:** each verify/build round ran on the working tree right after a
  precommit commit: publish-run-1/2/3/4 on `d498485c`, `f57677eb`,
  `f5d4ffb4`, `18fa33d4`; build-and-run-1/2 on `d1e88494`, `b3154fc5`; the
  checked-in-copy checks (log rows 14–18) on `b3154fc5` plus the
  uncommitted package tables and `verification/` evidence directory. The
  precommit hashes were recovered from the worktree reflog and mapped per
  round in [log.md](log.md#commits-under-test-per-round). All six were
  squashed into build-ok `020161fdd93cb11a67f60d9e8ef8f70203d0f739`, where
  the package content first became committed.
- **Final:** `327cc79836723420e8c7099154cf1c32eeee075d` — the recorded
  experiment package (adds README.md, STATS.md, and the last timing rows on
  top of the squash).

## Objective

Establish, in one honestly recorded session, whether the LLMLang toolchain
supports an agent end-to-end: author a small program **with contracts**
(`requires`, `ensures`, `error_guard`), verify it with the real scalar
verifier (Boogie + Z3 behind `verify_workspace`), publish it through the
fail-closed `commit_workspace` gate, build a native Linux x86-64 artifact,
and run it — while recording every timing and every error. The point for
LLMLang is empirical: do contracts catch anything types or the compiler
would miss, do the diagnostics localize faults, and what does a realistic
agent loop actually cost in iterations and seconds?

The exact task given to the executing agent is in [task.md](task.md); the
full chronological record with all 22 logged events and verbatim
diagnostics is in [log.md](log.md).

## What was produced

The package `draft/examples/0011-contract-experiment/` on branch
`issue-contract-experiment` @ `327cc79836723420e8c7099154cf1c32eeee075d`
(not merged; five functions, package version 1.0.0, language 1.5.7.0.0,
builtin 0.3.5, parameterless `main() -> ExitStatus`):

- `average(a: I64, b: I64) -> I64` — truncating average with no overflowing
  intermediate; `ensures -1 <= 2 * result - (a + b)` and
  `2 * result - (a + b) <= 1` over the whole input domain.
- `mean_checked(x: I64, y: I64) -> I64` — plain `(x + y) / 2`; `requires`
  that `x + y` fits in `I64`; the same `ensures` bound.
- `div_checked(n: I64, d: I64) -> I64` — truncating quotient with exact
  `error_guard` conditions: `DivisionByZero` when `d == 0`,
  `ArithmeticOverflow` when `n == I64::MIN and d == -1`.
- `mean_of_split(x: I64, y: I64) -> I64` — total scalar caller with an empty
  contract; calls `mean_checked` on `x / 2`, `y / 2`.
- `main() -> ExitStatus` — three executable process cases (stdout capture,
  `/dev/full`, broken pipe).

Reproduction scripts (`publish.py`, `build_and_run.py`), the machine-readable
timing log, and a statistics summary live in the same package directory.

## What worked

- **Verification.** 4/4 scalar proof checks (`body` and `refinement`)
  verified for `average`, `mean_checked`, `div_checked`, and
  `mean_of_split`; 3/3 server-supervised process cases PASSED in the
  accepted publishing round, and again for the checked-in copy.
- **Publishing.** `commit_workspace` published the snapshot with status
  `PARTIALLY_VERIFIED_AND_TESTED` (one registered native primitive
  assumption, `builtin__write_utf8`).
- **Native build and runs.** 12/12 run-level checks green in the final
  state: 9 artifact-level checks (plain, `/dev/full`, and broken-pipe modes
  across the three successful native builds) plus the 3 process cases of the
  accepted publishing round; the checked-in copy re-verified 4/4 and 3/3
  with the original snapshot id. The only red run-level verdict ever
  recorded — the initial broken-pipe mismatch in build-and-run-1 — was an
  E4 harness defect; the binary behaved correctly.
- **Fail-closed publishing.** `commit_workspace` refused to publish while a
  `requires` could not be discharged at the call site (E1) and while the
  process-case build failed (E3). Nothing unverified was published.

## What did not work or was difficult

- **E1 — undischargable precondition from a native caller.** The first
  authoring attempt called `mean_checked` directly from the native `main`.
  Call obligations are keyed by their caller, and a native caller body is
  outside the scalar proof fragment, so the `callee_precondition` obligation
  stayed unsupported and blocked the commit. The remedy — routing the call
  through the total scalar caller `mean_of_split`, which proves the
  precondition from the type bounds of its halved inputs — is an artificial
  proof-architecture component that exists only to discharge the obligation.
- **E3 — native `Result` mismatch.** In native source every contract-backed
  call returns `Result<I64, LlmlangError>`, so `main` had to match and
  unwrap call results before comparing them (rustc E0308, four sites).
- **Scalar/native semantic gap.** The scalar verifier accepts
  `small == 8` (errors are a separate outcome dimension in the scalar
  profile), while the native lowering types call results as `Result`. The
  divergence is caught at compile time by rustc, not by the contracts;
  unifying the two views is an open design point this experiment documents.
- Cost overall: three iterations to a publishing package, and the checked-in
  copy initially failed to import (missing `verification/` evidence
  directory).

## Attempt flow

Every node below is a logged event from `timing_log.jsonl` in
`draft/examples/0011-contract-experiment/` (branch
`issue-contract-experiment` @ `327cc79836723420e8c7099154cf1c32eeee075d`,
not merged; times UTC); the fix intervals themselves were recorded
retrospectively (see [log.md](log.md#recording-notes)).

```mermaid
flowchart TD
    P1["publish-run-1 (11:39:38Z)<br>verify UNSUPPORTED,<br>commit VerificationFailed (E1)"]
    P1 --> F1["fix E1: add scalar caller mean_of_split"]
    F1 --> P2["publish-run-2 (11:41:50Z)<br>script crash before verification (E4)"]
    P2 --> F2["fix E4: f-string builder for the braced body"]
    F2 --> P3["publish-run-3 (11:42:26Z)<br>4/4 formal checks verified,<br>process cases BuildFailed (E3)"]
    P3 --> F3["fix E3: unwrap Result before comparing"]
    F3 --> P4["publish-run-4 (11:43:19Z)<br>PARTIALLY_VERIFIED_AND_TESTED,<br>3/3 cases PASSED, committed"]
    P4 --> B1["build-and-run-1 (11:44:06Z)<br>3 run modes; broken-pipe verdict wrong (E4)"]
    B1 --> F4["fix E4: close pipe read end in harness"]
    F4 --> B2["build-and-run-2 (11:44:33Z)<br>3/3 run modes ok"]
    B2 --> I1["checked-in import checks (11:45:07Z, 11:45:14Z)<br>PYTHONPATH miss (E4), then IoError:<br>missing verification/ dir (recorded, uncounted)"]
    I1 --> F5["copy verification/ evidence dir"]
    F5 --> I2["checked-in-import-check-2 (11:45:26Z)<br>import, build, run ok"]
    I2 --> V["verify-checked-in (11:45:38Z)<br>4/4 checks, 3/3 cases"]
    V --> C["squash to build-ok 020161fd,<br>final commit 327cc798 (11:48:35Z)"]
```

## Timings

All durations below are wall-clock; measured rows come from the phase
anchors and git commit dates, approximate rows from executor estimates.
Full per-command data (22 events, verbatim) is in [log.md](log.md).

| Phase | Duration | Basis |
| --- | --- | --- |
| learn | ≈ 348 s | approximate — executor estimate |
| setup | ≈ 322 s | measured (cold server build alone: 117.9 s) |
| author | 148.1 s | approximate — executor estimate |
| verify | ≈ 227 s | measured (includes fix loops) |
| fix | 110.0 s | measured rows recorded retrospectively (60.0 + 30.0 + 20.0 s) |
| build | ≈ 81 s | measured |
| run | 1.1 s | measured |
| verification of the checked-in copy | 3.5 s | measured |
| report | ≈ 188 s | measured from git dates to the final commit |
| **Total** | **≈ 2155 s** | approximate overall session duration; the measured span inside the log (learn anchor → final commit `327cc798`) is 1323 s to its author time, 1355 s to the amended commit, and the phases above sum to ≈ 1318 s — the remainder is session time not covered by the logged events |

A clean end-to-end publish (publish-run-4) costs ≈ 5.7 s of MCP RPC time, as
recorded in the experiment's STATS.md:

| RPC step | Duration |
| --- | --- |
| `create_package` | 0.09 s |
| `import_package` (builtin) | 0.45 s |
| three `apply_change_set` calls | 0.78 s |
| `verify_workspace` | 1.37 s |
| `verify_workspace` with process cases | 1.44 s |
| `commit_workspace` | 1.62 s |

Rebuilding the committed snapshot was recorded as `import_package` 0.25 s
and `build_package` 0.66 s. Proof speed: ≈ 1.4 s per verification pass.

## Error statistics

Five `verify_workspace` runs produced reports (2 rejected, 3 accepted);
commits were attempted 3 times (2 refused, 1 published); native builds
succeeded 3 times after 2 rustc rejections of the same E0308 error.

| Class | Count | Cause and fix (verbatim diagnostics in [log.md](log.md)) |
| --- | --- | --- |
| E1 — contract verifier | 1 | `callee_precondition` unsupported because the caller (`main`) is a native body; commit refused with `VerificationFailed`. Fixed by routing the call through the scalar `mean_of_split`. |
| E2 — types/schema/import | 0 | none observed |
| E3 — build/compiler | 1 | rustc E0308: `Result<i64, LlmlangError>` vs integer, four sites in `main`. Fixed by matching `Ok`/`Err` before comparing. |
| E4 — self-review | 3 | (a) `ValueError: unexpected '{' in field name` — `str.format` on a braced body, fixed with an f-string builder; (b) broken-pipe harness kept the read end open, fixed by closing it before spawn; (c) `ModuleNotFoundError: mcp_client` — missed `PYTHONPATH`, fixed by rerunning with it set. |
| E5 — binary run | 0 | no wrong runtime behavior; the one run anomaly was the E4 harness defect |

One further diagnostic (checked-in import `IoError`, missing `verification/`
evidence directory) is recorded in the log but uncounted in the E1–E5
totals; the experiment's own classification left it ambiguous ("E2/E3-class"
in the log notes, E2 = 0 in the final table).

## Assessment

- **Fail-closed publishing works.** The toolchain refused to publish when a
  `requires` could not be discharged at a call site — a guarantee plain
  Rust-style compilation would silently have dropped. The verifier also
  proved properties no type system or compiler check would: `average` never
  overflows on any input (including pairs whose mathematical sum exceeds
  `I64`), `mean_checked`'s body cannot overflow exactly when `x + y` fits,
  and division failures occur exactly under the declared `error_guard`
  conditions.
- **Diagnostics are precise, remedies are not spelled out.** Both rejections
  were exact and actionable: the unsupported obligation named the caller,
  callee, contract, and reason; rustc pointed at the exact comparisons with
  a suggested fix. But the E1 fix — routing the call through a scalar
  caller — required understanding the proof architecture; the diagnostic
  alone did not suggest it, and that step cost the largest share of the fix
  loop.
- **Verdict (as the experiment recorded it).** Contracts earned their keep
  for arithmetic obligations and as an admission gate for preconditions,
  with fast proofs (≈ 1.4 s per pass) and honest failure behavior. The cost
  is real: three iterations to a publishing package, and a native caller
  cannot carry precondition obligations at all in the current profile.

## Improvements

Fact-backed changes for accuracy or speed, tied to the log:

1. **Discharge preconditions from native callers.** Support proving
   `callee_precondition` obligations for calls from native-bodied callers
   such as `main`, so an artificial scalar wrapper component
   (`mean_of_split`) is not required (E1, publish-run-1).
2. **Clearer remedy in `VerificationFailed`.** The unsupported-obligation
   diagnostic names caller, callee, contract, and reason but no remedy;
   suggesting the scalar-caller route would cut the largest share of the
   fix loop (227 s verify phase vs ≈ 5.7 s clean RPC run).
3. **Close the scalar/native divergence.** The scalar profile accepts
   `small == 8` while the native lowering returns
   `Result<I64, LlmlangError>`; the mismatch surfaced only as rustc E0308,
   not through contracts (four sites in `main`).
4. **Pre-warmed daemon and cargo build cache.** The cold server build alone
   took 117.9 s of the ≈ 322 s setup phase (log row 4); a warm daemon plus
   cached target would remove most of it.
5. **Procedural omission.**
   [draft/examples/README.md](../../examples/README.md)
   was not updated with the 0011 entry (the catalog still ends at 0010) —
   the example-catalog step of the task protocol was missed.
6. **Timing-log hygiene for future experiments.** Record fix rows when they
   happen: the retrospective fix/report rows have near-round durations and
   start times inconsistent with the runs they diagnose (see
   [log.md, Recording notes](log.md#recording-notes)).

## Auxiliary scripts

The experiment used two small Python harnesses, both committed inside the example directory (house style for this repository: authoring/run harnesses live next to the package they publish, cf. `draft/examples/0010-balance-transfer/managed.py`). Both talk to a running `llmlang-server` daemon over MCP Streamable HTTP via the bundled `connect_http` client and print one JSON record per step with elapsed seconds — the raw material for the timing and error statistics above.

| Script | Purpose | Why needed | Where it lives |
| --- | --- | --- | --- |
| `publish.py` | Authors the package end to end: `create_package` → `import_package(builtin)` → three `apply_change_set` batches (contracts + arithmetic helpers; the `mean_of_split` scalar caller; entry contract, `main`, interface, binding) → `verify_workspace` → `verify_workspace` with process cases → `commit_workspace`. Runs verification and commit in a non-failing mode so rejected attempts are captured as data. | The toolchain has no CLI that chains MCP calls within one session or interpolates the returned 64-hex identities between requests; contract-backed `call(...)` pins in source bodies need callee/contract hashes that exist only after the first batch applies, so the hash plumbing between batches has to be scripted. Per-step timing and non-aborting verification runs were protocol requirements, not conveniences. | `draft/examples/0011-contract-experiment/publish.py` |
| `build_and_run.py` | Imports a committed or checked-in package directory (`import_package`), builds the native binary (`build_package`, target `linux-x86_64`), and executes the artifact in three run modes — plain stdout capture, stdout to `/dev/full`, stdout to a closed pipe — asserting exit status and output for each. | Runtime evidence for the three observation modes had to be collected as machine-readable results for the report; the only existing equivalent (`draft/build/server/tests/native_build_e2e.py`) is a 1890-line e2e fixture bound to its own throwaway server and test state, not reusable against a live daemon. | `draft/examples/0011-contract-experiment/build_and_run.py` |

The only other glue is environment, not scripted logic: the server build (`cargo build --locked --manifest-path draft/build/server/Cargo.toml`) and the daemon launch with `BOOGIE`, `Z3`, `RUSTC`, and `DOTNET_ROOT` in its environment; both are documented as shell commands in the example README rather than wrapped in a script.

Both scripts are committed at revision `327cc79836723420e8c7099154cf1c32eeee075d` (branch `issue-contract-experiment`, not yet merged to `main`); a clean-server rerun of the whole experiment — author, verify, commit, build, and all three run modes — is one command per script, exactly as recorded in the example README and `timing_log.jsonl`.

## References

- Experiment package (durable artifacts):
  `README` · `STATS.md` · `timing_log.jsonl` in
  `draft/examples/0011-contract-experiment/` — branch
  `issue-contract-experiment` @
  `327cc79836723420e8c7099154cf1c32eeee075d`. **Pinned:** this package is
  not merged to the main branch at the time of writing and may not be
  merged.
- Squashed build commit `020161fdd93cb11a67f60d9e8ef8f70203d0f739`
  (build-ok) and final commit
  `327cc79836723420e8c7099154cf1c32eeee075d` on branch
  `issue-contract-experiment`.
- Toolchain documentation on the main branch:
  [verify executable contracts](../../docs/server.md) ·
  [bootstrap](../../docs/bootstrap.md) ·
  [contract rules](../../docs/lang.md).
- [task.md](task.md) — the task as given, verbatim. [log.md](log.md) —
  the chronological execution log.
