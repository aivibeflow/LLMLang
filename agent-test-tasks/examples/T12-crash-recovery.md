# T12. Crash recovery

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** [T11](T11-expiring-reservations.md).

**Additional minimum capability.** Durable commit, faults, process restart and replay.

## Inputs and inherited rules

Use integer product, order and request IDs in 1–16 within their respective namespaces. A fixture provides an immutable product catalog and initial stock `S` in 0–20 per product. All product references are valid. Use product A at 606 cents and B at 250 cents unless the fixture specifies other prices within [T01](T01-line-total.md) bounds (0–2,000 cents). A stock snapshot is `(available, held, sold)`, initially `(S, 0, 0)`. All three quantities stay nonnegative and sum to S after every command. There is no replenishment. The evaluator may read snapshots and order records without changing them.

## Assignment

**Change.** Persist [T11](T11-expiring-reservations.md) through a supplied local storage adapter with atomic durable batches and fault injection. Persist the clock, orders, stock, journal and emitted events with ascending sequence numbers starting at 1. One operation commits all of its effects before acknowledging. Restart from the last committed state. Expose read-only event history. Retrying a committed request may repeat its reply, with no duplicate business effects. Event history is the observable delivery boundary.

**Examples.** Crash before committing a tick 4 hold, restart and observe no hold or journal row. Retry at the same tick and observe one hold. In a separate run crash after committing the tick 9 expiry but before acknowledging. Restart and advance again to tick 9. History contains one expiry at sequence 1, stock is restored and no second event appears.

**Contract obligations.** Require every recovered state to correspond to a committed prefix. Acknowledged effects survive restart and each committed event appears exactly once. Check storage assumptions independently.

**Independent check.** Compare recovery at every supplied precommit and postcommit fault point to the corresponding prefix of the [T11](T11-expiring-reservations.md) reference model, including rejected commands. Verify a second restart. Detect an acknowledged missing write or a surviving journal entry with lost stock updates.
