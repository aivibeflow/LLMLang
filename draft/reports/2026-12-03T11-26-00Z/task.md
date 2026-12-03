# Task — 2026-12-03T11-26-00Z (contract experiment)

| Field | Value |
| --- | --- |
| Date | 2026-12-03 |
| Agent | LLM coding agent (executor session); commits authored as Yuri Dyachenko <pub.yurial@gmail.com> |
| Worktree | /home/iu.diachenko/wt/LLMLang/issue-contract-experiment |
| Branch | issue-contract-experiment |
| Experiment package | draft/examples/0011-contract-experiment/ (branch issue-contract-experiment @ 327cc79836723420e8c7099154cf1c32eeee075d) |
| Final commit | 327cc79836723420e8c7099154cf1c32eeee075d |
| Commit(s) under test | base 4b5cf8f96f9606e4e4f15ea5819915a67c33ddd7 — code and toolchain state: nothing outside draft/examples/0011-contract-experiment/ changed during the experiment, draft/build/server unmodified, so every round ran against the base toolchain. Each verify/build round ran on the working tree right after a precommit commit (d498485c, f57677eb, f5d4ffb4, 18fa33d4, d1e88494, b3154fc5), squashed into build-ok 020161fdd93cb11a67f60d9e8ef8f70203d0f739; final 327cc79836723420e8c7099154cf1c32eeee075d. Full hashes and the per-round mapping: log.md |

## Verbatim task text

Everything in the block below is the exact task the executing agent
received, without edits. It is quoted verbatim, including its original
language (Russian); corrections and commentary belong in
[report.md](report.md).

```text
Worktree: /home/iu.diachenko/wt/LLMLang/issue-contract-experiment

Работай ТОЛЬКО в этом worktree. Первой командой покажи pwd и git rev-parse --show-toplevel и убедись, что это указанный worktree (ветка issue-contract-experiment).

Прочти перед началом (целиком): README.md, AGENTS.md, CONTRIBUTING.md (раздел Project Language), draft/docs/bootstrap.md, draft/docs/server.md, draft/docs/lang.md, draft/examples/README.md, draft/examples/0003-calculator/README.md, draft/build/server/README.md. Затем изучи структуру пакета калькулятора (draft/examples/0003-calculator/ — functions.json, contract_rules.json и прочие файлы) как образец.

## Задача

Проведи честный эксперимент: напиши небольшую тестовую программу на LLMLang С ИСПОЛЬЗОВАНИЕМ КОНТРАКТОВ (requires/ensures/error_guard), верифицируй её реальным верификатором из draft/build/server, собери нативный бинарник, прогони. По ходу собери статистику ошибок и таймингов каждого шага.

### Выбор программы

Маленькая, но упражняющая контракты. Кандидаты: безопасное среднее двух I64 без переполнения; clamp(value, lo, hi) с error_guard'ами; median of three. Скалярный профиль верификатора не поддерживает циклы и рекурсию — смотри, что реально верифицируется в калькуляторе (арифметические контракты + error guards), и бери по этому образцу. Если сможешь — добавь process cases или прогон бинарника на нескольких входах. Если какая-то часть (например, main с аргументами) раздувает задачу — минимизируй, главное: контракт + успешная верификация + сборка + прогон.

### Папка

Создай новый пример по образцу существующих: draft/examples/0011-contract-experiment/ (номер проверь по draft/examples/README.md, возьми следующий свободный). Все тексты проекта — на английском (правило Project Language из CONTRIBUTING.md).

### Протокол сбора статистики (строго)

1. Тайминги: веди файл draft/examples/<твоя папка>/timing_log.jsonl — одна JSON-строка на событие: {"step": "...", "phase": "setup|learn|author|verify|fix|build|run|report", "start": <epoch сек с долями>, "end": <...>, "duration_s": <...>, "command": "...", "exit_code": <n>, "outcome": "ok|error", "notes": "..."}. Время бери через date +%s.%N до и после каждой команды. Фиксируй КАЖДЫЙ запуск верификатора, сборки и прогона отдельной строкой.
2. Ошибки: каждую ошибку/диагностику классифицируй и заноси в тот же лог (notes) и в итоговую таблицу:
   - E1: поймана верификатором контрактов (verify_workspace вернул ошибку контракта);
   - E2: поймана типизатором/валидацией схемы/импорта;
   - E3: поймана сборкой/компилятором;
   - E4: замечена тобой самостоятельно ДО запуска инструментов (самопроверка);
   - E5: проявилась при прогоне бинарника.
   Для каждой: дословный текст диагностики, причина, что исправил, время до исправления.
3. ЧЕСТНОСТЬ: НЕ внедряй баги намеренно. Пиши естественно, как написал бы без протокола. Если всё прошло с первого раза — так и запиши, это валидный результат. Ничего не выдумывай и не приукрашивай. Ошибки самопроверки (E4) фиксируй тоже — они входят в счёт «сколько раз ошибся».
4. Счётчик попыток: верификаций/сборок может быть сколько угодно, каждая логируется.

### Тайминги фаз

Зафиксируй отдельно wall-clock для фаз: (1) setup (окружение, зависимости верификатора), (2) learn (чтение документации/примеров), (3) author (написание программы и контрактов), (4) verify (сумма всех прогонов верификатора + циклы исправлений), (5) build, (6) run/tests, (7) report. Итоговая общая длительность.

### Коммиты и порядок работы

- git commit -am precommit перед каждым запуском верификации/сборки/тестов (как требует рабочий регламент).
- Когда всё собирается и верифицируется и прогон успешен: сквош precommit-коммитов в один с сообщением build-ok, затем финальный коммит с развернутым английским сообщением (что за эксперимент, что внутри). НЕ коммить мусор (артефакты сборки, __pycache__, target/).
- timing_log.jsonl и краткий итоговый STATS.md (английский, таблица фаз и ошибок) положи в папку примера и закоммить.

### Формат финального отчёта (верни в ответе)

1. Что за программа: назначение, функции, контракты (дословно сигнатуры и правила), куда положена.
2. Команды тулчейна, которые реально сработали (дословно), и как запускается верификация/сборка/прогон.
3. Таблица фаз и длительностей (setup/learn/author/verify/build/run/report, итого).
4. Статистика ошибок: всего попыток, ошибок по категориям E1–E5, по каждой — кратко причина и фикс, дословные примеры диагностик (1–3 штуки).
5. Оценка полезности контрактов: поймал ли верификатор то, что не поймали бы типы/сборка; помогли ли сообщения диагностики локализовать и исправить; общий вердикт.
6. Хэш финального коммита и чистота git status в worktree.

Границы: не трогай файлы вне папки нового примера; не меняй существующие пакеты/примеры; никаких правок вне worktree.
```
