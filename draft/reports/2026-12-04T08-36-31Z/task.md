# Task — Concurrency-verification server hang: two-iteration investigation

| Field | Value |
| --- | --- |
| Date | 2026-12-03 … 2026-12-04 (investigation); 2026-12-04 (this packaging) |
| Agent | LLMLang assistant_heavy ×2 (iteration 1, iteration 2), packaged by the parent agent |
| Worktrees | `~/wt/LLMLang/issue-fix-concurrency-hang` (both iterations); `~/wt/LLMLang/issue-contract-experiment` (this report) |
| Branch | `issue-fix-concurrency-hang` (investigation); `issue-experiment-reports` (this report, PR #875) |
| Base commit | `4b5cf8f96f9606e4e4f15ea5819915a67c33ddd7` (clean server HEAD both iterations rebuilt from; server binary md5 `bd7b38f8042216aa13678379c37adc53`) |
| Final commit | `6735b14f21e2f6d56322552d12bf7b516ad3b6ae` (the packaging commit that adds this report directory) |
| Related | PR #875 (this reports branch); PR #876 ("Drop superseded package versions from draft/packages" — carries the "Known bug: native concurrency suite hangs" section documenting this defect); PR #877 ("Buffer state.json writes in write_atomic" — the write-side fix, open) |
| Known bug in PR #876 | PR #876 documents the hang as a pre-existing `main` defect: after the `bounded memory model` solver step the server spins inside `check_atomics`, wedging `--suite concurrency`; PR #876 verifies with `--suite packages` to skip it |
| Raw artifacts | trimmed copies in `evidence/`; the volatile raw material itself is documented in report.md → Regeneration |

The investigation came as two sequential delegations to an `assistant_heavy`
agent working in the same worktree. Both task statements are copied verbatim
below, without edits.

## Task statement 1 (iteration 1)

```text
Минимальный repro зависания сервера в concurrency-верификации, поиск корня, фикс, регрессионный тест, отдельный PR. Известные факты: прогон native_build_e2e.py --suite concurrency → check_atomics (import atomic_target) → signature зависания: server уходит в вечный spin 100% CPU, 1 поток, 0 детей; последний timing-шаг {"category":"solver","step":"bounded memory model","status":"passed"}; воспроизводимость 2 из 2. Порядок: сборка; подтверждение repro на чистом main (timeout 900); минимальный repro (сузить до минимальной последовательности MCP-вызовов); корень (читать код пути после bounded memory model; инструментация допустима, в коммит не включать); фикс минимальный корректный; регрессионный тест с внешним таймаутом; верификация (репро, concurrency, packages, полный all); коммиты+PR. Ограничения: системный сервис не трогать, не деплоить, никаких заглушек, СТОП-отчёт если корень не найден.
```

## Task statement 2 (iteration 2)

```text
Итерация 2: strace с самого старта сервера (-f -ttt -e trace=close,write,openat,execve,fork,clone,clone3,unlink,rename); repro под контролируемой нагрузкой (hang требует нагрузки); на живом spin собрать /proc/PID/io дельты, utime/stime, gdb-сэмплы ДО килла; анализ окна: кто закрыл fd 1 (EOF-приоритет), картина write-шторма, попытки spawn'ов, что между последним timing-шагом и spin; ПРОМЕЖУТОЧНЫЙ ДОКЛАД сразу после захвата окна; артефакты ~/tmp/conc-hang-2/; bounded итерация — СТОП если не поймано.
```
