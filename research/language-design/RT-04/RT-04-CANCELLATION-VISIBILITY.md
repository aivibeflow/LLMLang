# RT-04 cancellation between two related writes

- **Scope** — [PLAN §1.4.1](../../../PLAN.md#141-type-effect-ownership-and-capability-alternatives-rt-04), RT-03/04 ordered effects and failure atomicity.
- **Baseline** — `9176a0144c43833b77511af6c1c71bdcea6d6797`.
- **Outcome** — A transaction hides intermediate balances from the checked reader. Compensation restores the final balance but exposes the intermediate debit. Controls also show cancellation without restoration.
- **Decision status** — The protocol and provider are research fixtures. [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md) and [ADR-070](../../../draft/adr/070-scheduling-effect-contracts.md) remain scoped decisions.

## Problem and protocol

Can a cancelled transfer assert that outside readers never saw a half update when the runtime undoes the debit after cancellation? The existing [four-profile workload](../RT-03/RT-03-FOUR-RESOURCE-PROFILES-2026-11-25.md) injects cancellation among atomic owner commands. The [ordered rollback fixture](../../compiler-and-translation/RT-13/RT-13-ORDERED-ROLLBACK-CROSS-BACKEND-2026-11-25.md) compares final state, reported errors and ordered effects across hosted templates. This study places a separate native reader between the sub-operations, and distinguishes invisibility, restoration and successful commit. The hypothesis for failure atomicity is that a valid cancellation leaves neither intermediate visibility nor final drift in the declared observer model.

The fixed [typed protocol](CANCELLATION-VISIBILITY-01/protocol.json) admits two nonnegative balances, a positive requested amount and supplied Booleans for a grant and a cancellation. The test rejects an unknown source command or changed order at parse time. The writer either denies or reports insufficient balance before effects, or performs a debit, checks for cancellation, and conditionally credits the receiver. The first external probe occurs before debit, the second between debit and the cancellation check, the third before settlement, and the fourth after settlement. Inside the fixture, the ordered trace also records debit size, cancellation response and any credit, commit or rollback. The reader retrieves both account balances in a single native SQL statement. Each case creates its own SQLite database and writer and reader connections.

```mermaid
sequenceDiagram
    participant W as Writer
    participant D as SQLite WAL database
    participant R as Separate reader
    W->>D: Apply debit
    R->>D: Observe both balances before cancel check
    D-->>R: Old pair in transaction, debited pair with autocommit
    W->>W: Check cancellation
    alt cancel
        W->>D: Roll back or compensate debit
    else continue
        W->>D: Credit and commit
    end
    R->>D: Observe both balances after settlement
```

The transaction spans both writes. The compensation alternative autocommits each write and restores the debit independently after cancellation. A control uses the same sequence but skips compensation. This compares one concrete provider for modeled alternatives. It does not adopt transactions as the meaning of all LLMLang cancellation.

## Observations

The exact Cartesian product uses sender balances 0, 1 and 3, receiver balances 0 and 2, amounts 1 and 2, both cancellation settings and both grant settings. It yields 48 cases per mode and 144 overall. Runtime checks compare each native trace and all four reader snapshots with a separate algebraic oracle. The oracle derives initial, debited and transferred tuples directly rather than interpreting the protocol or invoking its database operations.

| Mode | Cases | Early visibility before settlement | Cancelled cases | Failed restoration on cancellation |
| --- | ---: | ---: | ---: | ---: |
| One transaction | 48 | 0 | 6 | 0 |
| Autocommit plus compensation | 48 | 12 | 6 | 0 |
| Omit compensation control | 48 | 12 | 6 | 6 |

All 144 outcomes agreed with the oracle. In six of the 12 early exposures in each autocommit mode, cancellation had been requested. A final-state observer would accept the compensated cases even though the reader saw an inconsistent intermediate pair. A receiver-side probe and early visibility comparison are stronger discriminators than a return value or final-state check. These finite counts are fully listed in the [raw receipt](CANCELLATION-VISIBILITY-01/evidence.json); a plot would duplicate the small exact table.

Use separate contract conditions for rollback and isolation where the environment can observe effects. A transaction is a supported candidate under these SQLite WAL assumptions. An effect handler must expose the same ordered observations if it claims this interpretation. A pure description should declare what the adapter realizes, while a multi-actor protocol must additionally establish what intermediate peers can see and when they can act. A real distributed provider or irrecoverable external write may only implement a compensation guarantee. In this experiment the grant is a trusted input and fixed for the duration, so issuer authentication and mid-operation revocation need separate evidence. The [source grant](RT-04-SOURCE-OWNERSHIP-AND-GRANT-BOUNDARIES-2026-11-25.md) and [native grant revocation](RT-04-CONCURRENT-GRANT-REVOCATION-2026-11-25.md) studies address different inputs and do not automatically strengthen these results.

## Reproduce and review

Use CPython 3.12.14 and SQLite source `2026-05-05 10:34:17 c88b22011a54b4f6fbd149e9f8e4de77658ce58143a1af0e3785e4e6475127e9`. The tested host reports Linux 6.18.64 x86-64. No random input is used. The receipt includes exact SHA-256 hashes of protocol and runner plus first-class observer values for every case.

```sh
fixture=research/language-design/RT-04/CANCELLATION-VISIBILITY-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" | cmp "$fixture/evidence.json" -
```

Q1 and Q2 pass for the declared source and runtime. Q3 passes as a finite native observation. Q4 passes for the independent state and trace comparison and two alternative policies that fail the strong visibility or restoration claims. Q5 passes with a scoped recommendation. This uses separately interleaved SQLite connections in one process. Isolation with concurrent or stale readers, durability after power loss, rollback failure and a real source-language cancellation handler remain unmeasured. Mermaid syntax was inspected in source form.
