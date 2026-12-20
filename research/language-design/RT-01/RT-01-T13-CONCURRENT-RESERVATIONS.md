# RT-01 — Public T13 reservation histories with overlapping SQLite clients

[T13](../../../agent-test-tasks/examples/T13-concurrent-reservations.md) asks for a serial explanation of simultaneous reservation replies and durable state, with completion checked separately. This singleton-order fixture combines the native [T08 order operations](RT-01-T08-ORDER-COMPOSITION.md) with the [T12 SQLite state layout](RT-01-T12-DURABLE-EXPIRY.md). It supplies controlled public histories for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).

## Scope and method

One product starts with one unit. All commands use tick 4. The saved hold in the cancellation versus shipment control expires at tick 9, so no timer transition is due during the batch. The fixture covers a race for the final unit, identical retries at the same key, conflicting payloads at one key, cancellation versus shipment, and a three-client history that includes another exact retry. It tries every commit order in these small fixtures. A separate nonoverlap control starts the second operation only after the first returns.

```mermaid
sequenceDiagram
    participant A as Selected client
    participant D as SQLite ledger
    participant B as Waiting client
    A->>D: Begin and stage against current rows
    B->>D: Attempt to begin before the first commit
    D-->>B: SQLITE_BUSY
    A->>D: Commit stock, order and first reply together
    B->>D: Begin again from the durable state
    B->>D: Commit a fresh result or return a saved reply
```

The diagram shows the two-client overlap. Each client owns a real SQLite connection in a separate thread. The scheduler holds the chosen transaction at the staged boundary and issues all contender attempts before allowing commit. A contender sees `SQLITE_BUSY` and later re-reads under a fresh writer transaction. The fresh domain action runs through the exact native T08 runner, whose stock and pricing identities match the archived T08 fixture. Reading the database from two fresh processes after the batch checks the complete durable clock, stocks, orders, deadlines, journal and event history.

The independent judge enumerates every order permitted by the actual invocation and return intervals. It accepts a whole-history witness only when the order-map model supplies the observed reply for each named client and yields the exact durable state. Completion is observed separately. The writer-step metric counts staged transactions, busy attempts and commits, under the fixed scheduler. That metric concerns a bounded schedule, without a throughput or arbitrary fairness claim.

## Findings

All 15 positive histories per optimization admit an exact legal serial order. Fourteen include writer overlap and one is the nonoverlap control. Both O0 and O3 produce identical receipts, including 26 busy attempts per build. Every positive client returns. The three-client histories finish in nine writer steps, the two-client overlapping histories in five, and the nonoverlap control in four. The order chosen by the real-time precedence check for the nonoverlap control is the only admissible witness there.

| Seeded control | Observation | Independent disposition |
| --- | --- | --- |
| Publish using the stale initial read | Both racing orders can receive `Held` for one unit of stock. | The replies and durable state together have no serial witness. |
| Ignore the existing key and run an exact retry | The second submission can return `Duplicate` instead of the original `Held` reply. | The exact reply history has no serial witness. |
| Drop one response after committing | The durable state and visible reply fit a serial history with a pending response. | The separate completion check fails. |

The normal race shows one `Held` and one `Shortage`, with the winner selected by the controlled order. Identical submissions return the same stored reply. Distinct payloads sharing one key return an original reply and a `Conflict`. At the cancellation or shipment boundary, one closes the order and the other sees `Closed`. These results are for singleton reservations using the scripted same-tick schedule. Overlapping baskets, physical process crashes during a concurrent batch, arbitration among uncontrolled writers and general scheduling guarantees remain open. No live or sealed agent cases were collected.

## Reproduction

Use Linux x86-64, CPython 3.12.14, SQLite 3.53.1, Rust 1.85.1, the locked Toolchain at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Boogie 3.5.5, Z3 4.13.3-1 and .NET 8.0.419. The [runner](T13-CONCURRENT-RESERVATIONS-01/run.py) and [receipt](T13-CONCURRENT-RESERVATIONS-01/evidence.json) retain every request, scheduler event, reply, exact native dependency, source identity and durable-state witness. Hash seeds 37 and 91 reproduce the same receipt. The diagram was checked against the scheduled overlap. Hosted rendering was not exercised.

```sh
fixture=research/language-design/RT-01/T13-CONCURRENT-RESERVATIONS-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > "$out"
cmp "$fixture/evidence.json" "$out"
```
