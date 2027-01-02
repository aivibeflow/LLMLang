# T11. Expiring reservations

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** [T10](T10-atomic-multi-item-holds.md).

**Additional minimum capability.** Ordered traversal and deterministic event output.

## Inputs and inherited rules

Use integer product, order and request IDs in 1–16 within their respective namespaces. A fixture provides an immutable product catalog and initial stock `S` in 0–20 per product. All product references are valid. Use product A at 606 cents and B at 250 cents unless the fixture specifies other prices within [T01](T01-line-total.md) bounds (0–2,000 cents). A stock snapshot is `(available, held, sold)`, initially `(S, 0, 0)`. All three quantities stay nonnegative and sum to S after every command. There is no replenishment. The evaluator may read snapshots and order records without changing them.

## Assignment

**Change.** Introduce a nondecreasing logical tick t in 0–1,000 on each submission and a separate `advance(t)` operation. At the start of either operation expire all Held orders with deadline at or before t, release their stock, mark them Expired and emit `Expired(order)` once per order in ascending order ID. Do this before retry lookup, even if the request then returns a stored reply or `Conflict`. The no-mutation rule on a conflict applies to the submitted command after expiration. A successful new hold at t gets deadline t + 5. Store deadlines up to 1,005 even if they fall outside the input horizon. Treat Expired as terminal. Keep arrival time outside the retry payload. Replaying a reply never extends the original deadline. Process equal-tick operations in input order.

**Examples.** Hold orders 2 and 1 at tick 4 with one A each. At tick 8 both remain held. A fresh ship of order 2 at tick 9 emits `[Expired(1), Expired(2)]` then returns `Closed`. Repeating a reservation key at tick 9 returns its old reply with no new event. Both units remain available.

**Contract obligations.** Require expiration before replay. With one unit held at tick 4, let the first operation at tick 9 replay that reservation. Return the original reply, emit exactly one expiry, close the order as Expired and restore the unit.

**Independent check.** Compare ordered event lists, replies and states at deadline − 1, deadline and deadline + 1 in separate runs. Catch strict expiry, unordered notifications and resurrection through a replay. Use no wall clock.
