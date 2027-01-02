# T17. Discount allocation

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** [T16](T16-partial-refunds.md) with its single-line refund path.

**Additional minimum capability.** Bounded collections, deterministic ordering, exact remainders and per-line state invariants.

## Inputs and inherited rules

The original 1–4 basket positions are numbered from 1, including repeated products. Each line has positive quantity, at most 20 units in total, and a unit price of 0–2,000 cents. Write `gᵢ` for each line gross, `G` for their sum and `D` for the [T15](T15-promotion-combinations.md) winning discount. The allocation helper must also accept any integer `D` satisfying `0 ≤ D ≤ G`, including a full discount.

## Assignment

**Change.** Freeze each line's discount and paid amount at shipment. When `G = 0`, assign all zeros. Otherwise give line `i` the integer part of `D × gᵢ / G`. Assign the remaining cents, one per line, in descending order of the fractional remainder. Break ties by ascending original position. The paid amount equals line gross minus assigned discount.

Add `refund_line(order, position, q)` for positions 1–4 and quantities 1–20. Include the operation and position in the retry payload. Keep the journal, `Missing` and `NotShipped` checks from T16. Reject a nonexistent position with `NoLine` before checking `Excess`. Apply T16's cumulative refund formula using only that line's frozen paid amount and quantity. Legacy single-line refunds share those counters. Legacy requests on multi-line orders still return `MultiLine`.

**Examples.** Three separate lines of 400 cents each with a 100-cent discount receive discounts `[34, 33, 33]` and paid amounts `[366, 367, 367]`. Returning the second line credits 367. Gross amounts `[606, 500]` with the same discount receive `[55, 45]`.

**Contract obligations.** Require exact remainder ordering, line discounts between zero and their respective gross amounts, their sum equal to D and total credits at full return equal to `G − D`. Preserve untouched lines during a return.

**Independent check.** Enumerate all floor-or-ceiling allocations of small baskets using rational arithmetic. Select the sum-preserving vector with minimum total absolute rounding error, preferring the lexicographically greatest discount vector on ties. Compare each line and every refund prefix. Detect aggregation by product, reversed ties and a leaked cent despite a correct order total.
