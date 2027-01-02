# T13 sealed preflight for concurrent reservation policies

- **Registry study** `sealed-assignment-calibration`, criteria c2 and c3
- **Experiment** T13-SEALED-CONTENTION-01
- **Baseline** `ef8dd373c13216569ab910e8aab776897324e63c`
- **Status** Organizer-side concurrency calibration, partial criterion evidence

## Scope

Can each [T13 variant axis](../../../agent-test-tasks/VARIANTS.md) distinguish a real same-tick writer history in competing single-product orders and overlapping multi-product baskets? The [public T13 fixture](RT-01-T13-CONCURRENT-RESERVATIONS.md) covers bounded singleton histories and a nonoverlap control. This experiment uses ten separate held-development cases and retains the [original consistency and completion rules](../../../agent-test-tasks/examples/T13-concurrent-reservations.md). Both product stocks are outside the earlier public grids. The [preregistered protocol](T13-SEALED-CONTENTION-01/protocol.json) fixes the five interventions and the concurrent admission and completion checks.

| Change | Distinguishing observation |
| --- | --- |
| Batch width | A third registered caller receives `BatchFull` before beginning a transaction. The first two writers still actually overlap. |
| Precedence | Higher declared priority wins the controlled turn for the contested stock. Registration-order admission lets the other caller win in the omission control. |
| Shared key rule | Distinct groups can reserve with the same numeric key. An exact replay in the original group returns the first reply without repeating the native operation. Group labels are fixture data and supply no authentication evidence. |
| Capacity limit | The selected group has enough physical stock but cannot hold more than its separate quantity allowance. The cap is evaluated inside the writer transaction. |
| Cancellation priority | The preexisting basket is held through real native operations. Cancellation runs before shipment and the other reservation. The released stock becomes available to that reservation, whereas registration order sells it first in the control. |

## Method

Each admitted writer runs in a separate thread with its own SQLite WAL connection and `synchronous=FULL`. The scheduler announces all invocations before the first admission. The selected writer stages its domain and journal updates and stays open at the test barrier. Other admitted writers try `BEGIN IMMEDIATE` with a zero busy timeout, observe `SQLITE_BUSY`, and re-read authoritative state in their next writer transaction. Two fresh processes read the complete durable snapshot after all writers close. The batches run at one logical tick, within the inherited reservation deadlines. No expiration is due during them.

The [host](T13-SEALED-CONTENTION-01/host.py) owns arbitration, ordered request identity and table updates. The [native adapter](T13-SEALED-CONTENTION-01/native.rs) calls the exact compiled T07 hold, release and sell functions and the verified T05 rebate. The stock precheck covers the whole basket before the first native hold. The independent [oracle](T13-SEALED-CONTENTION-01/oracle.py) projects stock from immutable order records, calculates price independently, enumerates serial histories consistent with observed invocation and reply intervals and adds the selected arbitration constraints. An exact witness must explain every reply, native operation count and the same durable state. Completion is measured separately with the recorded count of writer and admission steps.

```mermaid
sequenceDiagram
    participant A as Selected writer
    participant B as Competing admitted writer
    participant D as SQLite ledger
    A->>D: Begin, read authoritative state and stage
    B->>D: Attempt BEGIN IMMEDIATE while A is staged
    D-->>B: SQLITE_BUSY
    A->>D: Commit order, stock and first outcome
    B->>D: Begin again and read committed state
    B->>D: Commit fresh result or return a saved reply
    Note over A,D: Compare both responses and two fresh restart reads to one serial witness
```

## Results

| Observable | Per reference replay |
| --- | ---: |
| Complete histories with a serial witness | 10/10 |
| Omitted-policy histories refused under the changed rule | 10/10 |
| Returned requests | 26 |
| Actual SQLite busy attempts | 18 |
| Total writer and admission steps | 68 |
| Maximum steps in one history, with a bound of 12 | 9 |
| Fresh process reopens of final SQLite state | 20 |
| Native hold, release and rebate calls inside the batches | 21, 3 and 14 |

All controls have serial witnesses when judged under their own omitted policy. None has a witness under the corresponding changed rule. The two checked runs use paired provider and host optimization settings O0 and O3 with Python hash seeds 37 and 91 and agree on the observations. The [aggregate audit](T13-SEALED-CONTENTION-01/organizer-audit.json) includes the exact inputs and SQLite source ID. Completion evidence covers these scheduled barriers and writer steps. It establishes no wall-time bound, unrestricted fairness, power-loss recovery, or general linearizability result. Native pricing verification applies to the exact rebate dependency, while concurrency and multi-product stock publication are bounded observations on the stock calls and host transaction.

## Custody and criterion disposition

Criteria c2 and c3 have ten prepared and preflighted organizer cases for T13, five under each starter interpretation, with actual native reference and omission observations. Both stay open for separate external review, durable restricted custody and the broader roster. No confirmation or participant admission occurred. The [public ledger](T13-SEALED-CONTENTION-01/private-commitments.json) contains only random identifiers and salted hashes. Private manifests, logs and openings were written with mode `0600` under a temporary mode-`0700` organizer directory, outside both repository and participant workspaces. The executor bounds their storage lifetime.

Use the [runner](T13-SEALED-CONTENTION-01/check.py) and [audit](T13-SEALED-CONTENTION-01/audit.py) with Linux x86-64, SQLite 3.53.1, CPython 3.12.14, Rust 1.85.1, and the prepared Toolchain from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The exact verifier environment includes Boogie 3.5.5, Z3 4.13.3 and .NET 8.0.419. The public audit needs no case openings. A custodian with the original manifest and frozen ledger can rerun in fresh restricted storage.

```sh
study=research/language-design/RT-01/T13-SEALED-CONTENTION-01
python3 -B "$study/audit.py"
PYTHONHASHSEED=37 python3 -B "$study/check.py" --private-root "$ORGANIZER_REPLAY" --server "$LLMLANG_SERVER" --label first
PYTHONHASHSEED=91 python3 -B "$study/check.py" --private-root "$ORGANIZER_REPLAY" --server "$LLMLANG_SERVER" --label second
python3 -B "$study/audit.py" --private-root "$ORGANIZER_REPLAY"
```
