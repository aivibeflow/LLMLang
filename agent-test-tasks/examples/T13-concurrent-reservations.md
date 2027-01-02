# T13. Concurrent reservations

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** [T12](T12-crash-recovery.md).

**Additional minimum capability.** Synchronization and controlled interleaving.

## Inputs and inherited rules

Use integer product, order and request IDs in 1–16 within their respective namespaces. A fixture provides an immutable product catalog and initial stock `S` in 0–20 per product. All product references are valid. Use product A at 606 cents and B at 250 cents unless the fixture specifies other prices within [T01](T01-line-total.md) bounds (0–2,000 cents). A stock snapshot is `(available, held, sold)`, initially `(S, 0, 0)`. All three quantities stay nonnegative and sum to S after every command. There is no replenishment. The evaluator may read snapshots and order records without changing them.

## Assignment

**Change.** Add concurrent clients to [T12](T12-crash-recovery.md). The harness delivers a batch of two or three requests at the same tick with controlled overlaps. Complete the batch before advancing time. Every history must match a serial execution respecting real-time precedence of nonoverlapping operations. All callers must finish within the fixture's declared step bound under its fair schedule. Preserve durable commits and retries.

**Examples.** With one A, two distinct orders and keys racing to reserve one A yield one `Held` and one `Shortage` in either admissible order. Identical concurrent retries with one key yield two identical replies and only one reservation. Different payloads sharing one key yield one original reply and one `Conflict`.

**Contract obligations.** Require one admissible serial history to explain every reply and the durable state together. Check the completion bound separately under the stated scheduling assumptions.

**Independent check.** Enumerate legal serial orders per recorded history and require one order to explain all replies, event history and the complete post-restart state together. Exercise races on the final unit, overlapping baskets and cancellation versus shipment. Detect overselling, duplicate commits for one key and lost completion. These schedules give bounded evidence only.
