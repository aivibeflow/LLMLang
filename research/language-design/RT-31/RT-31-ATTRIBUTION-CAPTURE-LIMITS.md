# RT-31 — Capture limits and retention for MCP failure attribution

PLAN §7.9 asks whether privacy-preserving MCP records can still distinguish model, task-context, Toolchain and environment failures. Two bounded studies provide the inputs. The [private recorder](RT-31-PRIVATE-RECORDING-2026-11-25.md) tests SQLite WAL, scopes and payload projection. The [attribution model](RT-31-MCP-ATTEMPT-ATTRIBUTION-2026-11-25.md) tests arrival order and validates evidence against an exact attempt and check roster. Both archived ledgers were reproduced byte for byte. This third experiment compares row limits and retention with structured attribution metadata. It uses an independent, in-memory SQLite fixture scoped to one trusted attempt, with no live traffic.

A **slot** identifies an expected check or the terminal marker in the trusted roster. At entry, a record must match the session, turn, attempt, snapshot, Toolchain build, event ID and expected producer. The fixture stores a closed integer code for the role and verdict. The redacted variant can add one of two allowlisted diagnostic codes. Arbitrary diagnostic strings are discarded before SQL. The plain prefix policy retains the first eligible reports up to the cap. The guarded policy additionally retains one omission marker per affected slot, with the same expiry as the reports. The guard preserves unknown when a missing or conflicting report could change the observed scope.

```mermaid
flowchart LR
    E["Synthetic event"] --> V["Check exact binding and producer"]
    V --> C["Project to slot and verdict"]
    C --> B["Apply capture cap"]
    B --> R["Store eligible report"]
    B --> M["Record omitted slot"]
    R --> T["Read unexpired rows"]
    M --> T
    T --> A["Known causes, unknown slots and terminal state"]
```

The traversal through omitted slots applies only to the guarded policy. The report and marker expire together. The fixture trusts the collector to declare truncation accurately. It has no evidence about reports that never arrive before the collector's boundary.

## Results

The independent oracle derives causes from all 16 seeded fault masks and nine expected delivery variants. Forward and reverse arrival order give 288 histories per setting. With three caps, two policies, two capture modes and five observation ticks, the replay makes 17,280 comparisons. Counts below are at tick zero for either capture mode. A cause is unsupported when the retained view identifies a fault that the complete-evidence oracle leaves unknown or classifies as passing.

| Reports allowed per attempt | Exact full-verdict matches per 288, prefix / guarded | Unsupported causes, prefix / guarded | Unknown slots, prefix / guarded |
| --- | --- | --- | --- |
| 2 | 0 / 0 | 8 / 0 | 704 / 736 |
| 4 | 64 / 64 | 8 / 0 | 192 / 224 |
| 6 | 288 / 288 | 0 / 0 | 64 / 64 |

For example, reverse delivery can place a conflicting Toolchain report first. The ordinary prefix can preserve its failure verdict while discarding the corresponding pass. Reporting the slot as unknown avoids that unsupported attribution. All histories fit within six reports after the identity check. The guarded policy never identifies an unsupported cause within the matrix, and still misses some known causes at the two lower caps. An absent terminal marker is preserved independently of the four diagnostic slots.

Metadata-only capture achieves the same cause attribution while the reports are visible, with zero diagnostic codes stored. The redacted mode contributes diagnostic detail from the closed vocabulary. No marker appears in the SQL data dump across all fixtures. At tick 10 the redacted view has expired, while metadata-only survives through tick 19. Both return four unknown slots and an unsealed attempt at tick 20. These ticks are study parameters. They carry no production retention recommendation in units of elapsed time.

For this roster, retain the bounded structured metadata and explicit omission state before considering diagnostic text. Production use would need authenticated producers, a rule binding omissions and expiry to each attempt, access controls and testing with actual protocols and clocks. The original private recorder's permissions and disk checks apply to that prototype. This in-memory fixture checks projected content and attribution; it provides no new evidence about disk remanence, backups or actual model error rates.

## Reproduction

Run with CPython 3.12.14 and SQLite 3.53.1. The [runner](ATTRIBUTION-CAPTURE-LIMITS-01/run.py) records the SHA-256 of both inputs and writes a [ledger](ATTRIBUTION-CAPTURE-LIMITS-01/evidence.json) with all denominators and one prefix-policy witness. Hash seeds 7 and 37 give byte-identical output.

```sh
fixture=research/language-design/RT-31/ATTRIBUTION-CAPTURE-LIMITS-01
PYTHONHASHSEED=7 python3 -B "$fixture/run.py" > capture-limits.json
cmp "$fixture/evidence.json" capture-limits.json
```

The diagram was checked against the filtering, persistence and read stages. GitHub rendering remains unverified.
