# RT-01 — T51 publication with overlapping SQLite writers

The [T51 assignment](../../../agent-test-tasks/examples/T51-concurrent-bank-ledger.md) requires atomic conditional publication of balances, revision and the immutable receipt. The [joint ledger study](RT-01-T51-JOINT-LEDGER.md) checks every finite TLC edge using an independently restored predecessor and the exact verified native LLMLang decision. It also observes a WAL reader during one commit. This follow-up asks whether the same publication observations hold when separate writer connections attempt to transact with the same saved revision and the second write attempt overlaps the first. It uses the same SQLite schema, independent model and native decision subject.

## Controlled histories

The fixture opens two write connections and a separate reader on one WAL database. At the beginning of each history both clients read revision zero in separate transactions. The harness chooses which writer acquires the lock first. That writer stages its balances and receipt before the contender's `BEGIN IMMEDIATE`. The contender receives `SQLITE_BUSY` with a zero busy timeout. This database return is distinct from the protocol's `Retry` after the first transaction commits and the contender compares its saved revision. A fresh snapshot then allows the second decision to publish.

```mermaid
sequenceDiagram
    participant A as First writer
    participant D as SQLite ledger
    participant B as Second writer
    participant R as WAL observer
    A->>D: Read revision 0
    B->>D: Read revision 0
    R->>D: Hold read snapshot at revision 0
    A->>D: Begin writer and stage revision 1 plus receipt
    B->>D: Attempt to begin writer
    D-->>B: SQLITE_BUSY
    A->>D: Commit revision 1 and receipt
    R->>D: Same snapshot still reads revision 0
    B->>D: Compare saved revision with current
    D-->>B: Retry without a receipt
    B->>D: Read revision 1 and begin fresh writer
    B->>D: Commit revision 2 and second receipt
```

The diagram describes the intentionally ordered overlap. The observer refreshes after the first commit, then reads the same committed first receipt while the second transaction is staged. Upon the final commit it observes the complete two-receipt prefix. This is a database transaction interleaving, with a single harness thread controlling the connection calls. The experiment avoids scheduling heuristics or wall-clock comparisons. An independent serial oracle computes the logical path for each input and both winner orders. It checks the first staged observation, the refusal frame, the final balances and the exact durable history after each publication. Unlike the earlier edge runner, the SQL transaction adapter in this fixture reads live database state for the comparison and does not accept an expected predecessor as an input.

## Results

The full finite grid contains 36 starting balance pairs, eight signed commands per client and two writer orders. All 4,608 histories produce the prescribed two receipts in serial order. Each history observes exactly one busy writer attempt, one stale retry without a receipt and an unchanged earlier reader snapshot. The two final receipts include refusal outcomes, which consume revisions just as successful transfers do.

| First receipt | Second posted | Second insufficient | Second full |
| --- | ---: | ---: | ---: |
| Posted | 784 | 704 | 240 |
| Insufficient | 704 | 1,120 | 96 |
| Full | 240 | 96 | 624 |

A stale-write control disables the saved-revision comparison. Starting from (0, 1), Y posts from B to A. X then uses its old snapshot to publish an invalid insufficient-funds receipt and restores the stale balance pair (0, 1). The sum remains one. The independent reference requires X to retry while preserving (1, 0), revision one and Y's receipt. This exposes a violation purely through the publication boundary even though the native decision and conservation check still pass on the stale input.

This replay qualifies the chosen SQLite lock and visibility mechanism under the specified schedules. It leaves arbitrary contention, waiting lock behavior, fairness of busy handling, crash durability, all implementation-level interleavings and a general SPG-to-Lean source theorem open. Client progress in the checked histories follows the scripted retry. The formal fairness and transition results remain those of the separate finite model. No new deployment or architecture decision follows from the study.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use CPython 3.12.14, SQLite 3.53.1 and the locked server with Rust 1.85.1, Boogie 3.5.5 and Z3 4.13.3-1 from the [joint ledger reference](RT-01-T51-JOINT-LEDGER.md#scope-and-reproduction). The new build's inspected native subject, content hashes, contracts and verification records agree with that reference. The experiment records semantic observations independently of the fresh ELF bytes. The [receipt](T51-OVERLAPPING-WRITERS-01/evidence.json) pins the exact source files and aggregate outcomes. The [compressed observation grid](T51-OVERLAPPING-WRITERS-01/observations.json.gz) contains initial balances, both signed instructions, the winning client and the ordered receipt pair for every history. Its two seed runs agree byte for byte. The sequence diagram was checked against the observed stages. Hosted rendering was not exercised.

```sh
p=research/language-design/RT-01/T51-OVERLAPPING-WRITERS-01
PYTHONHASHSEED=37 python3 -B "$p/run.py" "$LLMLANG_SERVER" \
  --observations /tmp/t51-overlap.json.gz > /tmp/t51-overlap.json
cmp "$p/evidence.json" /tmp/t51-overlap.json
cmp "$p/observations.json.gz" /tmp/t51-overlap.json.gz
```
