# Agent Test Task 001 — Contract Experiment

**Type:** authoring + verification + native build + measurement experiment.
**Reference run:** validated end to end on 2026-12-03; see `draft/reports/2026-12-03T11-26-00Z/report.md` for a completed instance of this task.

## Objective

Write a small LLMLang program that uses contracts (`requires` / `ensures` / `error_declaration` / `error_guard`), verify it with the real verifier from `draft/build/server`, build a native binary, and run it. While doing so, honestly collect error and timing statistics of your own work. Study the existing toolchain documentation (`draft/docs/`) and the calculator example (`draft/examples/0003-calculator/`) before authoring.

## Program requirements

- Small, but exercising contracts. Good candidates: overflow-free average of two `I64` values; `clamp(value, lo, hi)` with error guards; median of three.
- The scalar verifier profile does not support loops or recursion — model the program on what the calculator example actually verifies (arithmetic contracts plus error guards).
- Minimum deliverable: a function with a formal contract, successful verification of its contract obligations, a native build, and an execution run. If feasible, add process cases or several runs of the binary with different inputs; if they bloat the task, minimize — the core is contract + verification + build + run.

## Statistics protocol (strict)

1. **Timing log.** Maintain `timing_log.jsonl` inside the example folder — one JSON object per event:
   `{"step": "...", "phase": "setup|learn|author|verify|fix|build|run|report", "start": <epoch seconds>, "end": <...>, "duration_s": <...>, "command": "...", "exit_code": <n>, "outcome": "ok|error", "notes": "..."}`.
   Measure time with `date +%s.%N` before and after every command. Log **every** verifier, build, and binary-run invocation as a separate row.
2. **Error taxonomy.** Classify every error or diagnostic you encounter:
   - **E1** — caught by the contract verifier (`verify_workspace`/`commit_workspace` returns a contract error);
   - **E2** — caught by the type checker / schema validation / import;
   - **E3** — caught by the build / compiler;
   - **E4** — noticed by you before running any tool (self-review);
   - **E5** — surfaced when running the binary.
   For each error record: the verbatim diagnostic text, the cause, what you changed, and the time to fix. E4 errors count toward the total mistake tally.
3. **Honesty.** Do not inject bugs deliberately. Write naturally, as you would without this protocol. If everything passes on the first attempt, record exactly that — it is a valid result. Never fabricate or embellish numbers.
4. **Attempt counter.** There is no limit on verifier/build attempts; every attempt is logged.

## Phase timings

Record wall-clock durations for the phases: (1) setup (environment, verifier dependencies), (2) learn (reading documentation and examples), (3) author (writing the program and contracts), (4) verify (all verifier runs plus fix loops), (5) build, (6) run/tests, (7) report. Also record the total duration.

## Deliverables

- A new example package under `draft/examples/<next-free-number>-<slug>/`, following the existing example structure and the rules in `draft/examples/README.md` (all repository texts in English).
- `timing_log.jsonl` and a concise `STATS.md` (phase table, error table) inside the example folder.

## Final report format

1. The program: purpose, functions, contracts (verbatim signatures and rules), where it lives.
2. The toolchain commands that actually worked (verbatim), and how verification / build / run are reproduced.
3. Phase table with durations (setup, learn, author, verify, build, run, report, total).
4. Error statistics: total attempts, errors per category E1–E5, per error a brief cause and fix, plus 1–3 verbatim diagnostic samples.
5. Assessment of contract usefulness: did the verifier catch anything the type checker / compiler would not; did the diagnostic messages help localize and fix the problem; overall verdict.
6. State of the deliverables (commit hashes if applicable, clean working tree).

## Acceptance criteria

- Contract obligations verified by the real verifier; fail-closed rejections (if any) are resolved by restructuring the program or discharging preconditions in a suitable place — **not** by weakening or deleting the contract.
- Process cases (if used) pass; the native binary builds and every run matches the expected behavior.
- The timing log is complete: every verifier/build/run invocation has a measured duration.
- Error counts are reported per category with verbatim diagnostics; no fabricated entries.
- Nothing outside the new example folder is modified.
