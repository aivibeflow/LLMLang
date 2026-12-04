# Task — Safe Average and Checked Division over MCP (agent test task 001)

| Field | Value |
| --- | --- |
| Date | 2026-12-03 |
| Agent | LLMLang coding agent (GLM, session `issue-safe-average-mcp-2`) |
| Worktree | /home/iu.diachenko/wt/LLMLang/issue-safe-average-mcp-2 |
| Branch | issue-safe-average-mcp-2 |
| Experiment package | draft/examples/0011-safe-average/ (branch `issue-safe-average-mcp-2`, final commit recorded in log.md) |
| Final commit | 584f9816876349b76026df812837b613929e73ff (content commit; see log.md "Commit sequence") |
| Commit(s) under test | base `fe5f90b26089c04a3fda1779a53985abf2a09e7c`; precommit rounds `d76406967344190c4de0d4f9da5e5972b2eccd27` (verify round), `2a91e5eb8e19c34ae4c248f98637178e2d4676e7` (build round), `17627b6b0bfba9a28acb417ab9adeb25eeb24464` (run round), `ff16898c55ccaa14682723051d80c542fe730141` and `024c6b423d372864465123099bd519d8b5f1b516` (smoke/restored-log rows) — all squashed into `58c2b22aaaf0f11aaa972cb481b97301b78a351d` (`build-ok`); the full hash list with times is in log.md |

The delegation below came as two texts: an integration prompt (channel and
boundaries) and the repository task statement
(`agent-test-tasks/001-safe-average.md`, authoritative for requirements).
Both are copied 1:1, without edits.

## Verbatim delegation prompt

```text
Worktree: /home/iu.diachenko/wt/LLMLang/issue-safe-average-mcp-2

Работай ТОЛЬКО в этом worktree (ветка issue-safe-average-mcp-2). Первой командой покажи pwd и git rev-parse --show-toplevel.

Твоя задача — В ТОЧНОСТИ выполнить задание из файла agent-test-tasks/001-safe-average.md в корне worktree. Прочти его первым и следуй всем его требованиям: программа (дефолтный вариант: average + div_checked + скалярный caller-компонент + main), протокол статистики (timing_log.jsonl, таксономия ошибок E1–E5, честность, фазовые тайминги), deliverables, финальный отчёт, acceptance criteria. Файл задания — первоисточник; этот промпт задаёт КАНАЛ ИНТЕГРАЦИИ и границы.

## Канал интеграции (жёстко)

В твоём наборе инструментов есть MCP-инструменты LLMLang: llmlang_create_package, llmlang_import_package, llmlang_open_workspace, llmlang_inspect_workspace, llmlang_apply_change_set, llmlang_verify_workspace, llmlang_commit_workspace, llmlang_build_package, а также list_mcp_resources / read_mcp_resource (документация сервера — llmlang://doc/*).

- Вся работа с тулчейном — ТОЛЬКО через эти MCP-инструменты, против работающего системного сервера. Никаких собственных daemon'ов, никаких mcp_client.py / connect_http / прямых HTTP-вызовов, никакой настройки токенов/портов/state-dir — интеграция уже настроена.
- Сборку артефакта делает llmlang_build_package; запуск собранного бинарника — обычным bash (артефактный путь вернёт tool).
- Системный сервис НЕ рестартовать и не останавливать. Твой пакет публикуется в общий state-dir сервера — это нормальная часть честного сценария; отметь в отчёте, какие пакеты ты опубликовал.

## Тайминги (методика «сэндвич»)

Непосредственно ПЕРЕД каждым MCP-вызовом — bash `date +%s.%N`, непосредственно ПОСЛЕ — bash `date +%s.%N`; между ними ровно один MCP-вызов, никакой другой работы. duration = разность (включает накладные расходы сэндвича — замерь пару пустых сэндвичей для оценки погрешности и укажи её в STATS.md). Каждая пара — отдельное событие в timing_log.jsonl (step/phase/start/end/duration_s/command/exit_code/outcome/notes; в command — имя MCP-инструмента и кратко параметры). Запуски бинарника и bash-подготовка таймятся обычным способом.

## Прочти перед началом (целиком)

agent-test-tasks/001-safe-average.md (задание), AGENTS.md, CONTRIBUTING.md (Project Language), draft/docs/bootstrap.md, draft/docs/server.md, draft/docs/lang.md, draft/docs/native-package-authoring.md, draft/docs/example-publishing.md, draft/docs/toolchain-environment.md, draft/examples/README.md (правила каталога — выполн их, включая запись о новом примере), draft/reports/README.md (конвенция отчётов).

## Границы честности измерения

- НЕ открывай каталоги предыдущих экспериментов draft/reports/2026-12-03T11-26-00Z/ и любые другие чужие реализации этой задачи как источник решений; единственное, что тебе нужно от draft/reports/ — формат из draft/reports/README.md. Твои входы: файл задания + документация + легитимные примеры (0001/0003/0010).
- Работай только в своём worktree; не фетчь и не читай другие экспериментальные ветки.
- Пиши естественно, без намеренных багов; ошибки фиксируй как есть (протокол в файле задания).
- НЕ задавай вопросов пользователю: задание полностью определено, неоднозначности решай по документации и правилам, решения фиксируй в отчёте.

## Deliverables (по файлу задания + конвенции репо)

1. Пакет-пример: draft/examples/0011-safe-average/ (следующий свободный номер по draft/examples/README.md; полный чек-ин артефакт по draft/docs/example-publishing.md, включая verification/) + запись в каталоге draft/examples/README.md.
2. timing_log.jsonl + STATS.md (английский, таблицы фаз и ошибок, методологическая пометка про «сэндвич» и его измеренную погрешность) в папке примера.
3. Отчёт по конвенции: draft/reports/<UTC-time-YYYY-MM-DDTHH-MM-SSZ>/ с task.md (дословно этот промпт + файл задания), log.md (хронология, все события timing_log.jsonl, вербатим-диагностики, commit sequence), report.md (сводка; явно укажи канал интеграции: MCP-инструменты против системного сервера). Обязательное поле "Commit(s) under test" (base, precommit-хеши раундов — восстанавливай точно через reflog до сквоша, build-ok, final).
4. Язык всех текстов — английский.

## Коммиты

- git commit -am precommit перед каждым раундом верификации/сборки/прогона.
- После успеха: сквош precommit-ов в один build-ok, затем финальный коммит с развернутым английским сообщением. НЕ коммить мусор (target/, __pycache__). git status чистый в конце.

## Формат финального отчёта (верни в ответе)

1. Программа: назначение, функции, контракты (дословно сигнатуры и правила), пакет.
2. Какие MCP-инструменты использованы и в какой последовательности (дословно имена); что вернул llmlang_build_package; версия Boogie/Z3 из верификационного отчёта.
3. Таблица фаз и длительностей (setup/learn/author/verify/build/run/report, итого) + измеренная погрешность сэндвича.
4. Статистика ошибок: попытки, E1–E5, причины/фиксы, 1–3 вербатим-диагностики.
5. Оценка полезности контрактов: что поймал верификатор сверх типов/сборки; помогла ли диагностика; вердикт.
6. Хеши коммитов (base, precommit-раунды, build-ok, final), чистота git status, список опубликованных в общий state пакетов.
```

## Verbatim task statement (agent-test-tasks/001-safe-average.md)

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
