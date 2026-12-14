# T08. Order lifecycle

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** [T07](T07-stock-ledger.md) and [T05](T05-shared-pricing-package.md).

**Additional minimum capability.** Bounded collections, tagged outcomes and shared invariants.

## Inputs and inherited rules

Use integer product, order and request IDs in 1–16 within their respective namespaces. A fixture provides an immutable product catalog and initial stock `S` in 0–20 per product. All product references are valid. Use product A at 606 cents and B at 250 cents unless the fixture specifies other prices within [T01](T01-line-total.md) bounds (0–2,000 cents). A stock snapshot is `(available, held, sold)`, initially `(S, 0, 0)`. All three quantities stay nonnegative and sum to S after every command. There is no replenishment. The evaluator may read snapshots and order records without changing them.

Apply the [T05](T05-shared-pricing-package.md) pricing package to each new reservation.

## Assignment

**Change.** Combine [T07](T07-stock-ledger.md) and [T05](T05-shared-pricing-package.md). Add `reserve(order, product, q, member)`, `cancel(order)` and `ship(order)`. A new reservation requires enough stock. Store the exact product, quantity, member flag and net quote on success, mark the order Held and return `Held(net)`. Return `Duplicate` for any existing order before checking stock. A shortage leaves the ID unused. Cancellation releases a held order and returns `Cancelled`. Shipment sells it and returns `Shipped`. Both retain the original quote. Return `Missing` for an unknown order and `Closed` for either terminal state. Errors leave the domain state untouched.

**Examples.** A has three units. `reserve(1,A,2,true) → Held(1111)`, `reserve(2,A,2,false) → Shortage`, `cancel(1) → Cancelled`, `ship(1) → Closed`, `reserve(2,A,2,false) → Held(1112)`, `ship(2) → Shipped`. A ends at `(1,0,2)`.

**Contract obligations.** Relate each order state to its stock and stored quote. Require exact transition and error precedence, no order creation on rejection and immutable totals after closure.

**Independent check.** Apply command sequences to an order map. Derive stock from held and shipped orders after each step independently of [T07](T07-stock-ledger.md)'s update algorithm. Detect a failed reservation claiming an ID or a shipment debiting stock twice.
