# T07. Stock ledger

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** Inventory starter.

**Additional minimum capability.** Records, mutation and observation of state.

## Inputs and inherited rules

Use integer product, order and request IDs in 1–16 within their respective namespaces. A fixture provides an immutable product catalog and initial stock `S` in 0–20 per product. All product references are valid. Use product A at 606 cents and B at 250 cents unless the fixture specifies other prices within [T01](T01-line-total.md) bounds (0–2,000 cents). A stock snapshot is `(available, held, sold)`, initially `(S, 0, 0)`. All three quantities stay nonnegative and sum to S after every command. There is no replenishment. The evaluator may read snapshots and order records without changing them.

## Assignment

**Change.** For a single product with integer quantities `q` in 1–20, implement `hold(q)`, `release(q)`, `sell(q)`. Transfer q units respectively from available to held, held to available, or held to sold. Return `OK` on success or `Shortage` when the source has fewer than q units. A shortage changes nothing. No order identities are needed yet.

**Examples.** With S = 3, `hold(2)` succeeds and `hold(2)` again fails, leaving `(1,2,0)`. Then `sell(1)` and `release(1)` succeed, giving `(2,0,1)`.

**Contract obligations.** Require the exact source and destination deltas, no other changes, nonnegative stock and conservation on every exit. Failure preserves the entire snapshot.

**Independent check.** Generate every reachable stock triple for S in 0–20 via valid prefixes. Compare all next operations and quantities using a conservation model. Detect a failed transfer that debits its source and a sale that makes sold units available again.
