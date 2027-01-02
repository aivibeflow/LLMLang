# RT-01 T22 asynchronous cancellation

[T22](../../../agent-test-tasks/examples/T22-asynchronous-cancellation.md) separates cancellation delivery, ledger publication and completion of lease cleanup. One async transfer uses the [T21 SQLite ledger](RT-01-T21-NESTED-TRANSACTIONS.md) with a split debit and credit. A precommit request rolls back. A postcommit request keeps the published success. Both routes must release the lease once before recording completion.

The Python fixture runs an actual `asyncio.Task` with an exclusive `asyncio.Lock`. It pauses at an awaiting future after begin, after tentative debit, after tentative credit and journal append, after commit, and just before lease release. At reachable checkpoints a scheduler reads the ledger through a separate SQLite connection and either acknowledges the future or calls `Task.cancel()`. The coroutine catches the cancellation at the suspended checkpoint. It rolls back any still-open transaction, then reaches a separate cleanup checkpoint. Another cancellation there still allows lease release.

```mermaid
flowchart TD
    L["Acquire lease and begin transaction"] --> D["Tentative debit checkpoint"]
    D --> C["Tentative credit and journal checkpoint"]
    C --> P["Commit and expose complete transferred view"]
    L -->|Precommit cancellation| R["Roll back"]
    D -->|Cancellation| R
    C -->|Cancellation| R
    R --> B["Before-release cleanup checkpoint"]
    P --> B
    B --> S["Release once, including after another cancellation"]
    S --> E["Record terminal outcome"]
```

The diagram shows that rollback and publication converge on cleanup with different terminal results. The scheduler reads either the entire old or new view. The old view includes the original balances and empty journal. The new view includes both balance changes and the exact single journal entry. Completion is observed separately from delivery and publication.

## Findings

The independent model computes which checkpoints can be reached, what an outsider can read at each, the required adapter event order and the terminal result. The runner tries all 32 subsets of five request positions for each of four transfers, for 128 runs per variant. Requests at unreachable checkpoints are skipped. The reference produced 184 actual cancellation deliveries and 368 outside reader observations. All states, event sequences and outcomes agree across the 112 cancellations and 16 completions. All runs finish with no open transaction or held lease.

| Variant | Divergent runs out of 128 | Observed distinction |
| --- | ---: | --- |
| Reference | 0 | Exact checkpoints, old/new visibility and terminal order agree. |
| Hide the debit checkpoint | 64 | A required reader observation or cancellation window is absent. |
| Publish the tentative debit | 64 | An outsider sees a partial balance change before credit and the matching journal entry. |
| Emit completion before release | 128 | The completion marker precedes release even though the coroutine later releases the lease. |
| Report committed transfer as cancelled | 8 | The committed view remains correct but the terminal result lies about the successful transfer. |

The first example begins at `(8,0,0)` and moves five credits from A to B. Cancelling after debit leaves the outside view at `(8,0,0)` throughout. Cancelling after commit preserves `(3,5,0)` and one transfer entry. A second request at cleanup changes neither result. The scheduler uses a two-second per-run abort bound to detect a stuck fixture. No timing or latency estimate is taken from it. Arbitrary scheduling, multiple writers, LLMLang native cancellation lowering and production progress proofs remain open. The related [T33 runtime study](RT-01-T33-RUNTIME-CANCELLATION-PROJECTION.md) checks a separate shipped local executor boundary.

## Reproduction

Run the [runner](T22-ASYNC-CANCELLATION-01/run.py) with CPython 3.12.14 and SQLite 3.53.1. The [receipt](T22-ASYNC-CANCELLATION-01/evidence.json) saves the exact source identities, categorical results and first fault witnesses. Each [gzip JSON Lines stream](T22-ASYNC-CANCELLATION-01/generated/) stores initial balances, transfer, requested checkpoints and the actual reader and completion observations.

```sh
fixture=research/language-design/RT-01/T22-ASYNC-CANCELLATION-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The table presents exact counts from a finite controlled schedule. Mermaid source was checked against the actual checkpoint and cleanup paths. Hosted rendering was not tested.
