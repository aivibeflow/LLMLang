# T12 sealed preflight for durable recovery changes

- **Registry study** `sealed-assignment-calibration`, criteria c2 and c3
- **Experiment** T12-SEALED-RECOVERY-01
- **Baseline** `526c21d5f04f326be34cda3009377d90fd5528e0`
- **Status** Organizer-side crash-recovery calibration, partial criterion evidence

## Scope and variants

Can each of the five [T12 variant axes](../../../agent-test-tasks/VARIANTS.md) be distinguished after a real process exit across the commit boundary? The [public T12 study](RT-01-T12-DURABLE-EXPIRY.md) checks an SQLite adapter by staging exact archived T11 observations. This experiment instead computes transitions from the current database inside the crashing worker and invokes the compiled T08 domain at that point. Its two-stock fixtures use initial quantities outside both earlier public bounds, and its [registered protocol](T12-SEALED-RECOVERY-01/protocol.json) retains one before-commit and one after-commit history for each rule. The [T12 brief](../../../agent-test-tasks/examples/T12-crash-recovery.md) supplies the unchanged batch and recovery rules.

| Change | Distinguishing recovery observation |
| --- | --- |
| Acknowledgment | A retry returns the first committed receipt containing the original commit index and event cursor, even after an unrelated expiry advances both. The control derives the receipt from the current commit. |
| Durable event numbering | The configured sequence origin is used for a contiguous global event history, with a rollback consuming no durable number. The control uses the original default origin. |
| Checkpoint interval | Store an application checkpoint only at the selected interval, reconstruct the state by applying the later committed deltas, and compare with the materialized SQL rows. The control keeps only the initial checkpoint. |
| Journal recovery | Rebuild the lookup index from all committed first-decision records. The latest-delta-only control misses a known key and refuses safely before dispatch, with the materialized journal preserved. |
| Replay boundary | An older-tick exact request can read the saved reply and an older-tick changed payload returns conflict. A new key at that older tick is refused. None of these read-only outcomes rewinds time or writes an event. |

An application checkpoint is a serialized domain snapshot in a regular transaction. It is separate from SQLite's WAL checkpoint operation. The sequenced event history is the observation endpoint. No subscriber acknowledgements are modeled.

## Method

An initial process creates the schema and a genesis checkpoint. Normal worker processes hold one order in each product and advance to a tick before expiry. The next process opens an immediate SQLite transaction, reconstructs the latest committed state, and calls the native T08 domain to release due stock. It also tries one fresh shipment of an order that just expired and receives `Closed`. It writes the clock, product state, order records, first request outcomes, expiry events and reconstruction delta within that single transaction. In the acknowledgment cells the second order expires in the following operation, so the subsequent read can distinguish both the original commit index and cursor from their current values.

The [actual worker](T12-SEALED-RECOVERY-01/worker.py) uses SQLite WAL with `synchronous=FULL` and calls `os._exit` at the selected boundary. The harness collects normal acknowledgement output separately from a private debug trace of calls attempted inside each worker. Fresh processes reopen the file twice after the crash and twice after retry. The [independent model](T12-SEALED-RECOVERY-01/oracle.py) derives the order map and stock from committed prefixes, computes expected effect order, and separately reconstructs the expected checkpoint, sequence and journal metadata.

```mermaid
flowchart LR
    P["Reconstruct committed snapshot and first-decision lookup"] --> N["Compute actual native expiry and request effects"]
    N --> S["Stage stock, orders, journal, event sequence and recovery delta"]
    S --> X["Exit before COMMIT"]
    S --> C["SQLite COMMIT"]
    C --> Y["Exit after COMMIT before ACK"]
    C --> A["Normal durable acknowledgement"]
    X --> R["Reopen twice and compare with independent prefix"]
    Y --> R
    A --> R
    R --> T["Retry from reopened state and test the changed recovery rule"]
```

## Results

| Observation | Per reference replay |
| --- | ---: |
| Real before-commit exits and real after-commit exits | 5 each |
| Crash workers emitting a normal acknowledgement | 0/10 |
| Independent reopens after crash or retry | 40 |
| Final durable expiry entries | 20 |
| Native domain calls attempted during crashing processes | 28 |
| Native domain calls on retry | 14 |
| Changed rules distinguished from their controls | 10/10 |

The reference matched every independent prefix, retry and follow-up. A before-commit attempt ran native computations in worker memory and rolled back all SQL effects. Its retry ran those computations again and created the only committed expiries. An after-commit attempt retained the complete request batch and emitted no acknowledgement. Its retry returned the committed request result with zero native domain calls and no extra event numbers. Thus two physical worker attempts can compute the same effects while only one batch publishes the durable business result.

The [aggregate audit](T12-SEALED-RECOVERY-01/organizer-audit.json) preserves scope and counts. The two checked executions changed the native optimization from O0 to O3 and Python hash seed from 37 to 91. Their underlying observations match. Source verification establishes exact pinned T05 checkout dependencies. The stock and order transfers execute through the linked T08 fixture, while the durable transaction, checkpoint fold and recovery logic are host Python and SQLite. No power-loss, concurrent-writer, filesystem-wide, or verified persistence conclusion follows from these process-exit tests.

## Completion and custody

Criteria c2 and c3 have ten held T12 development cases with actual durable fault boundaries, ordinary native calls, independent prefix checks and a distinguishing wrong-policy control for each case. They remain open for the wider roster, separate external review, durable restricted storage and any authorized trial. The [commitment ledger](T12-SEALED-RECOVERY-01/private-commitments.json) exposes only random identifiers and salted commitments. Private inputs, openings and exact observations stay in a mode-`0700` organizer directory outside both the checkout and participant trees, with private files at mode `0600`. The temporary executor bounds their lifetime.

The [runner](T12-SEALED-RECOVERY-01/check.py) uses the pinned historical Toolchain from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, CPython 3.12.14, SQLite 3.53.1, Rust 1.85.1 and the Boogie/Z3/.NET developer environment on Linux x86-64. The public audit checks structural and ancestry evidence. An authorized custodian needs the original manifest and frozen commitments to replay the private path in a fresh restricted directory.

```sh
study=research/language-design/RT-01/T12-SEALED-RECOVERY-01
python3 -B "$study/audit.py"
PYTHONHASHSEED=37 python3 -B "$study/check.py" --private-root "$ORGANIZER_REPLAY" --server "$LLMLANG_SERVER" --label first
PYTHONHASHSEED=91 python3 -B "$study/check.py" --private-root "$ORGANIZER_REPLAY" --server "$LLMLANG_SERVER" --label second
python3 -B "$study/audit.py" --private-root "$ORGANIZER_REPLAY"
```
