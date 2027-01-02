# RT-01 T25 hierarchical quotas

[T25](../../../agent-test-tasks/examples/T25-hierarchical-quotas.md) charges a leaf admission to the leaf, its group and the root. Each node has a live-slot limit and a cumulative work limit. Work capacity is the sum of reserved work and actual work already spent. A cancelled ticket returns its slots and unused reservation while retaining the amount it used. The experiment compares persisted node counters and ticket rows against an independently reconstructed tree view and exercises overlaps with real SQLite writers.

The fixture stores one ticket row for each previously admitted identity. It checks identity before capacity and checks every node along the path before updating any row. Settlement checks the existence, closed status and used amount in that order. A fresh settlement releases the original reservation and live slots and adds the observed work, then stores the outcome. The candidate wraps each operation in one SQLite write transaction. The oracle computes every node from the open and closed tickets in that node's subtree, so an off-path or partial update changes the comparison even when the reply is correct.

```mermaid
flowchart LR
    A["Start or settle ticket"] --> B["Acquire SQLite writer transaction"]
    B --> C["Check ticket and all relevant quota conditions"]
    C -->|Denied| E["Return error with unchanged rows"]
    C -->|Admitted| D["Update ticket and charged path"]
    D --> R["Commit and observe full quota state"]
    E --> R
    M["Replay ticket history and reconstruct all subtrees"] --> V["Compare both replies and every resulting row"]
    R --> V
```

The diagram shows a single admitted writer. In the overlap fixture a second client actually attempts its own writer transaction before the first commits and receives `SQLITE_BUSY`. The test retries after the first commit. It uses the observed commit order as a serial explanation and reads the complete joined state through a third SQLite connection. The candidate does not depend on which sibling or cousin acquires the writer first.

## Findings

The reference covers 7,208 sequential histories and 28,828 observations. It enumerates all four-command histories over seven operations under three limit configurations. Five additional histories test the public sequence, repeated settlement, zero root caps and a zero-use cancellation on an admitted ticket. Each complete state agrees with the ticket oracle.

Thirty joined histories use a real pair of writer clients. They cover sibling and cousin admissions, root and group slot/work constraints, repeated IDs and both acquisition orders. There are 16 Admitted/Denied pairs, six Admitted/Duplicate pairs and eight Admitted/Admitted pairs. Every recorded busy attempt is followed by a retry against the committed quota row. The result and state match the same serial explanation through all seven nodes.

| Mutation on the explicit examples | First differing observation |
| --- | --- |
| Check only the leaf | Ticket 2 is admitted even though the root would reserve six units against a limit of five. |
| Leave partial charges when admission is denied | The reply is Denied while the requested leaf shows new live slots and reserved work. |
| Settle a closed ticket again | A second settlement changes quota counts and overwrites the recorded result. |
| Refund work consumed before cancellation | The cancelled ticket records three used units while the affected nodes show zero spent work. |

In the public example, cancelling ticket 1 after three work units allows the denied ticket 2 to retry with the same ID. The root then has two live slots, two reserved units and three spent units. The subsequent admission is denied under the work cap, and the old ticket's second settlement returns Closed.

The SQL fixture serializes all write transactions. The joined tests exercise actual contention for these schedules, with a test-controlled successful retry. They establish a witnessed serial order for the finite pairs. Scope remains open for a concurrent production broker, progress under arbitrary writer schedules, durable crash recovery, production LLMLang state contracts and sealed agent trials.

## Reproduction

Use CPython 3.12.14 and SQLite 3.53.1. The [runner](T25-HIERARCHICAL-QUOTAS-01/run.py) records exact source digests, prefix counts, fault witnesses and complete joined histories in the [receipt](T25-HIERARCHICAL-QUOTAS-01/evidence.json). The [gzip JSON Lines streams](T25-HIERARCHICAL-QUOTAS-01/generated/) store one limit configuration, input command sequence and sequential observation history per row.

```sh
fixture=research/language-design/RT-01/T25-HIERARCHICAL-QUOTAS-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The table lists categorical counterexamples rather than timing measurements. Mermaid source was checked against the implemented admission and write-serialization paths. Hosted rendering was not tested.
