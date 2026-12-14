# T25. Hierarchical quotas

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** Independent resource broker with a frozen tree. Root R owns groups A and B, each with two leaves (A1, A2, B1, B2).

**Additional minimum capability.** Atomic admission across overlapping paths, typed resource counts and one-time settlement.

## Inputs and inherited rules

Every node has independent integer limits in 0–20 for live slots and cumulative work units. Usage starts at zero. Requests at a leaf charge each node from the leaf through R once. Run 1–32 calls using ticket IDs 1–8. The scheduler may overlap a pair of admission calls, joining both before the next operation. Observe all tickets and node counts after each sequential call or joined pair.

## Assignment

**Change.** Implement two operations with the following checks in order. Errors leave all state unchanged.

- `start(id,leaf,slots,budget)` requests 1–5 slots and 1–5 work units. Return `Duplicate` for any previously admitted ID. Return `Denied` if any path node would exceed either limit after admission. Otherwise add live slots and reserve the full work budget atomically at every path node. Return `Admitted`. Denied IDs remain reusable.
- `settle(id,used,outcome)` reports 0–5 work units and either `Done` or `Cancelled`. Return `Missing` for an unknown ticket, `Closed` for a settled one, then `Excess` if used exceeds the reservation. Otherwise release all slots and the full reservation, charge exactly used units permanently and store the outcome with used work. Return `Settled` even for cancellation.

**Examples.** Set all caps to 20 except R's two caps of 5. Start ticket 1 on A1 with `(2,4)`. Ticket 2 on B1 requesting `(2,2)` is denied. Cancel ticket 1 with three units used. Retry ticket 2 successfully. R now has two live slots, two reserved units and three spent. Any new start is denied. A repeated settlement of ticket 1 returns `Closed`.

**Contract obligations.** At every node, live slots equal the sum of slots for open tickets in its subtree, including the node itself. Reserved work comes only from open tickets and spent work only from settled tickets. Require live ≤ slot limit and reserved + spent ≤ work limit. Preserve nodes off the charged path.

**Independent check.** Reconstruct each subtree from the ticket history. For overlapping starts require one serial order explaining both replies and all state. Race siblings for the last unit at a group and cousins for the last unit at R. Detect missing ancestor checks, partial reservations on denial, duplicate settlement and refund of work consumed before cancellation.
