# Task — 001 Safe Average and Checked Division (authoring + verification + native build + measurement experiment)

| Field | Value |
| --- | --- |
| Date | 2026-12-03 |
| Agent | LLMLang repository agent (glm-5.3-flash executor) |
| Worktree | /home/iu.diachenko/wt/LLMLang/issue-safe-average |
| Branch | issue-safe-average |
| Experiment package | draft/examples/0011-safe-average/ (branch issue-safe-average) |
| Final commit | The commit that introduces this report directory (its parent is the build-ok commit f9f63925173b245b03462c4e416b3426c30f2cac; the full hash is `git log -1` on the branch after this commit) |
| Commit(s) under test | base 91632efedf0b6a3a3a311c02ac5f44629605d4b3 (toolchain state for the whole run; rounds 1 and the check-in smoke ran on the identical uncommitted tree at this base); precommit b5695d6dded98e194549a865bdf39347ecbab849 (round 2: import, verify, build, run); build-ok f9f63925173b245b03462c4e416b3426c30f2cac (squash of the precommit, identical tree); final commit (report and statistics only, no package changes). Precommit hash survives in the local reflog after the squash. |

## Verbatim task text

The executing agent received the task in two parts: the orchestrator prompt
below, and the referenced file `agent-test-tasks/001-safe-average.md`
(reproduced verbatim afterwards). Both are copied 1:1 without edits.

### Part 1 — orchestrator prompt (verbatim)

```text
Worktree: /home/iu.diachenko/wt/LLMLang/issue-safe-average

Работай ТОЛЬКО в этом worktree (ветка issue-safe-average). Первой командой покажи pwd и git rev-parse --show-toplevel.

Твоя задача — В ТОЧНОСТИ выполнить задание из файла agent-test-tasks/001-safe-average.md в корне worktree. Прочти его первым и следуй всем его требованиям: программа (дефолтный вариант: average + div_checked + скалярный caller-компонент + main), протокол статистики (timing_log.jsonl, таксономия ошибок E1–E5, честность, фазовые тайминги), deliverables, финальный отчёт, acceptance criteria. Файл задания — первоисточник; этот промпт добавляет только окружение и границы.

## Прочти перед началом (целиком)

agent-test-tasks/001-safe-average.md (задание), AGENTS.md, CONTRIBUTING.md (Project Language), draft/docs/bootstrap.md, draft/docs/server.md, draft/docs/lang.md, draft/docs/native-package-authoring.md, draft/docs/example-publishing.md, draft/docs/toolchain-environment.md, draft/examples/README.md (правила каталога — выполн их, включая запись о новом примере), draft/reports/README.md (конвенция отчётов), draft/build/server/README.md.

## Границы честности измерения

- НЕ открывай каталог первого эксперимента draft/reports/2026-12-03T11-26-00Z/ как источник решений — там лежит чужая реализация этой же задачи; единственное, что тебе нужно от draft/reports/ — формат из draft/reports/README.md. Твои входы: файл задания + документация + примеры (0001/0003/0010).
- Пиши естественно, без намеренных багов; ошибки фиксируй как есть (протокол в файле задания).

## Окружение (специфика этого прогона)

- Бинарник сервера: ~/.local/bin/llmlang-server (уже собран, используй его — НЕ пересобирай без необходимости).
- Запусти СОБСТВЕННЫЙ daemon (не трогай системный сервис llmlang-mcp.service на порту 18766 — он чужой для этой задачи):
  - mkdir -m 700 -p ~/tmp/llmlang-safe-average-state
  - токен: printf '%s' "$(openssl rand -hex 32)" > ~/tmp/llmlang-safe-average-state/token.env-строку не так — сделай файл ~/tmp/llmlang-safe-average-state/token.env содержимым "LLMLANG_MCP_TOKEN=<hex>" (chmod 600, без перевода строки в конце значения), и экспортируй LLMLANG_MCP_TOKEN в окружение daemon'а и клиента.
  - старт: DOTNET_ROOT=$HOME/.dotnet BOOGIE=$HOME/.dotnet/tools/boogie Z3=/usr/bin/z3 RUSTC=$HOME/.cargo/bin/rustc LLMLANG_MCP_TOKEN=<hex> ~/.local/bin/llmlang-server --daemon --listen 127.0.0.1:18767 --state-dir ~/tmp/llmlang-safe-average-state
  - клиент: python3 draft/build/server/mcp_client.py --url http://127.0.0.1:18767/mcp <method> '<params>' (одна инвокация = одна сессия; для цепочек — connect_http, см. draft/docs/toolchain-environment.md).
  - по завершении останови свой daemon (SIGTERM по PID). Системный сервис и каталог ~/tmp/llmlang-daemon НЕ трогай.
- Каждый запуск верификатора/сборки/бинарника логируй в timing_log.jsonl (протокол в файле задания).

## Deliverables (по файлу задания + конвенции репо)

1. Пакет-пример: draft/examples/0011-safe-average/ (номер 0011 — следующий свободный, проверь по draft/examples/README.md; структура по образцу существующих примеров, полный чек-ин артефакт по draft/docs/example-publishing.md, включая verification/ если верификация делала evidence) + запись в каталоге draft/examples/README.md.
2. timing_log.jsonl + STATS.md (английский, таблицы фаз и ошибок) в папке примера.
3. Отчёт по конвенции репо: draft/reports/<UTC-time-YYYY-MM-DDTHH-MM-SSZ>/ с task.md (дословный текст ТВОЕГО задания — этот промпт плюс файл задания, как получил), log.md (хронология с командами/кодами выхода/вербатим-диагностиками + таблица всех событий timing_log.jsonl), report.md (сводка). Обязательное поле "Commit(s) under test" (base-коммит ветки, precommit-хеши раундов verify/build — восстанавливай точно через reflog до сквоша, как требует конвенция).
4. Язык всех текстов — английский.

## Коммиты

- git commit -am precommit перед каждым запуском верификации/сборки/прогона.
- После успешного прогона: сквош precommit-ов в один build-ok, затем финальный коммит с развернутым английским сообщением. НЕ коммить мусор (target/, __pycache__, артефакты daemon state). git status чистый в конце.
- Финальный хеш доложи.
```

### Part 2 — agent-test-tasks/001-safe-average.md (verbatim)

```text
# Agent Test Task 001 — Safe Average and Checked Division

**Type:** authoring + verification + native build + measurement experiment.

## Objective

Write a small LLMLang program whose applied purpose is **integer arithmetic that cannot fail silently**: compute the average of two `I64` values without overflow anywhere in the input domain, and provide checked division with explicit `DivisionByZero` and `ArithmeticOverflow` outcomes. Specify the behavior with contracts (`requires` / `ensures` / `error_declaration` / `error_guard`), verify the program with the real verifier from `draft/build/server`, build a native binary, run it, and honestly collect error and timing statistics of your own work. Study the existing toolchain documentation (`draft/docs/`) and the calculator example (`draft/examples/0003-calculator/`) before authoring.

## Program requirements

- **Default program:** `average(a, b: I64) -> I64` proven overflow-free over the full `I64` domain, plus `div_checked(n, d: I64) -> I64` with `ensures result == quotient(n, d)` and error guards for `d == 0` (`DivisionByZero`) and `n == I64::MIN and d == -1` (`ArithmeticOverflow`); `main()` exercises them, including both division error outcomes. A precondition discharged by a dedicated scalar caller component is part of the exercise.
- **Acceptable variants:** `clamp(value, lo, hi)` with error guards or median of three, if they preserve the acceptance criteria — record the substitution in the final report.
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

- The average function is proven overflow-free on the full `I64` domain; division errors fire exactly under their error guards.
- Contract obligations verified by the real verifier; fail-closed rejections (if any) are resolved by restructuring the program or discharging preconditions in a suitable place — **not** by weakening or deleting the contract.
- Process cases (if used) pass; the native binary builds and every run matches the expected behavior.
- The timing log is complete: every verifier/build/run invocation has a measured duration.
- Error counts are reported per category with verbatim diagnostics; no fabricated entries.
- Nothing outside the new example folder is modified.
```
