# T23. Out-of-order events

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** Independent event consumer with two order streams and an append-only observation log.

**Additional minimum capability.** Bounded keyed storage, sequence comparisons and ordered output across calls.

## Inputs and inherited rules

Submit 1–32 calls to `deliver(order,seq,delta)` in arrival order. Orders A and B have independent sequence numbers 1–8. Each signed inventory correction is an integer from −10 through 10. Totals start at zero and may be negative. Both streams start with no accepted events and expect sequence 1. Gaps may remain at the end of the run.

## Assignment

**Change.** Remember the first payload for each (order, sequence) until the run ends. Return `Duplicate` for an identical repeat or `Conflict` for a different delta at that key, whether pending or applied. Neither reply changes anything.

For a new event store the payload and consume the longest consecutive prefix now available from this order's next expected sequence. Apply deltas one at a time in sequence order. Append `(order,seq,running_total)` for each applied entry to the shared log in that call. Return `Applied(k)` for k positive applications or `Buffered` for none. Expose both totals, next expected numbers (9 when complete), pending entries and the log after every call.

**Examples.** Deliver `(A,2,5)`, `(B,1,4)`, `(A,2,6)`, `(A,1,-2)`, then `(A,2,5)`. Replies are `Buffered`, `Applied(1)`, `Conflict`, `Applied(2)`, `Duplicate`. The log is `[(B,1,4),(A,1,-2),(A,2,3)]`.

**Contract obligations.** Require each stream's total to equal the sum of its maximal gap-free prefix of first payloads. Preserve earlier log entries and the other stream. Require exact ordered suffixes, including zero deltas.

**Independent check.** Recompute the prefix from the arrival history after every call and compare its newly reachable entries to the appended log. Permute short streams with gaps, repeated payloads and conflicts. Catch a global sequence cursor, overwritten pending data or one final total copied into every entry of a drained batch.
