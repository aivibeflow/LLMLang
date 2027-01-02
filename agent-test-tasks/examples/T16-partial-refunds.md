# T16. Partial refunds

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** [T15](T15-promotion-combinations.md) with a frozen payment record for every shipped order.

**Additional minimum capability.** Exact integer division and transition contracts relating a journal entry to cumulative quantities and amounts.

## Inputs and inherited rules

Each order has 1–4 lines. For a single line the shipment records its original quantity `Q` in 1–20 and the actual amount paid `P` in 0–40,000 cents after promotions. These values never change. Order IDs and request keys are in 1–16. Initialize refunded quantity and paid refunds to zero. This exercise credits the customer without restocking products.

## Assignment

**Change.** Add `refund(order, q)` with `q` in 1–20 to the [T09](T09-idempotent-commands.md) command journal. Replay the original response for an identical key and payload. A different payload under that key yields `Conflict`. For a fresh key, reject in order with `Missing` for an unknown order, `NotShipped` for any status except Shipped, `MultiLine` for multiple lines and `Excess` if the request exceeds the remaining quantity. Record every fresh reply, including failures.

For cumulative refunded quantity `r`, define `F(r) = floor(P × r / Q)`. Return `Refunded(F(r + q) − F(r))` and advance both counters atomically, including when the credit is zero. Keep the original shipment, promotion decision and stock unchanged.

**Examples.** A nonmember buys three units at 400 cents each without coupons, paying 1,100 cents. Three one-unit returns with fresh keys credit 366, 367 and 367 cents. Replaying the first key after the second return still gives 366 and leaves two returned units. A fresh request for two more at that point returns `Excess`.

**Contract obligations.** After every reply, require `0 ≤ r ≤ Q` and total credits equal to `F(r)`. A rejected or repeated command must leave all refund counters unchanged.

**Independent check.** Compare all ordered partitions of small quantities with exact rational entitlements, including zero-price orders. Interleave retries, conflicts and excessive requests. Detect per-call rounding, recomputing discounts on the remaining units and a replay that credits twice.
