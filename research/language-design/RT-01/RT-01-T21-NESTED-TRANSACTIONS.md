# RT-01 T21 nested transactions

[T21](../../../agent-test-tasks/examples/T21-nested-transactions.md) gives one transaction owner up to three nested frames. Each successful transfer updates balances and appends the command to the tentative journal. An outside reader sees the balances and journal from the last outer commit. This experiment checks both views at every prefix, including unfinished transactions, through real SQLite connections.

The owner uses a named SQLite savepoint at each level. Releasing a child retains its changes inside the parent, while releasing the outermost savepoint commits its balances and journal together. Rolling back to the latest savepoint restores both tables, and releasing that emptied savepoint removes the frame. The implementation checks depth, transaction presence and available credits before changing state. The independent oracle stores journal prefix lengths at each begin and recomputes both visible balance vectors by replay from the original balances. It maintains the published journal separately.

```mermaid
flowchart LR
    S["Owner and outsider start at committed balances and journal"] --> B["Begin saves the owner view"]
    B --> T["Owner applies tentative transfer"]
    T --> C["Release child and retain changes in the parent"]
    T --> R["Roll back the latest saved owner view"]
    C --> O["Release outer frame to publish both tables"]
    R --> V["Read owner and outside views after the command"]
    O --> V
```

The diagram shows the paths that change visibility. Only release of the outer frame publishes. The outside reader uses a distinct connection to the same WAL-mode database and opens a fresh read for each sequential observation. The evidence covers that observation model and one owner.

## Findings

The reference checks every length-five sequence over six commands from each of four initial balance vectors. The commands include begin, commit, rollback and three representative transfers, and every prefix of each sequence is observed. Five additional histories exercise nested and sibling frames, failures between valid transfers and a 30-command run. The total is 31,109 histories and 155,582 observations. Actual counts match the independent oracle for every view, owner depth and reply.

| Response | Observations |
| --- | ---: |
| OK | 44,775 |
| DepthLimit | 85 |
| Insufficient | 8,422 |
| NoTransaction | 102,300 |

For the first public example, child commit leaves the owner with `(3,2,3)` and two transfers. The outside connection still sees `(8,0,0)` and an empty journal. Outer rollback restores the initial view. In the second example, child rollback and outer commit publish `(3,5,0)` with a one-entry journal. A failed inner transfer leaves the sibling history usable, and an unfinished prefix retains its distinct owner and committed views while recorded.

Each of the five explicit histories also runs under three seeded faults up to its first divergence. A top-level commit at a child boundary diverges on four of the five histories. Rolling back the parent savepoint instead of the current child diverges on four. Re-appending a removed journal transfer after balance rollback diverges on all five. The receipt identifies the first mismatch in each case, along with the actual and expected owner and outside views.

This is a local SQLite savepoint experiment. The checked projection relates both tables and visibility to a bounded sequential journal model. Multi-owner contention, durable power-loss recovery, a production LLMLang transaction contract, native LLMLang lowering and sealed agent evaluation remain open.

## Reproduction

Run the [runner](T21-NESTED-TRANSACTIONS-01/run.py) with CPython 3.12.14 and SQLite 3.53.1. Its [receipt](T21-NESTED-TRANSACTIONS-01/evidence.json) preserves input identities, exact distributions, original examples and fault witnesses. Each [gzip JSON Lines result stream](T21-NESTED-TRANSACTIONS-01/generated/) stores an initial balance vector, the complete command input and the actual observations up to completion or the first detected fault.

```sh
fixture=research/language-design/RT-01/T21-NESTED-TRANSACTIONS-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The table reports categorical counts with a finite denominator. The diagram was checked against the savepoint commands and the oracle. Hosted rendering was not tested.
