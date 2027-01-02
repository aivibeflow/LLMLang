# T10. Atomic multi-item holds

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** [T09](T09-idempotent-commands.md).

**Additional minimum capability.** Bounded iteration and atomic state publication.

## Inputs and inherited rules

Use integer product, order and request IDs in 1–16 within their respective namespaces. A fixture provides an immutable product catalog and initial stock `S` in 0–20 per product. All product references are valid. Use product A at 606 cents and B at 250 cents unless the fixture specifies other prices within [T01](T01-line-total.md) bounds (0–2,000 cents). A stock snapshot is `(available, held, sold)`, initially `(S, 0, 0)`. All three quantities stay nonnegative and sum to S after every command. There is no replenishment. The evaluator may read snapshots and order records without changing them.

The [T04](T04-capped-member-discount.md) policy applies the larger of the ordinary and member rebates to the order gross.

## Assignment

**Change.** Extend reservation to an ordered list of 1–4 product and quantity pairs with total quantity at most 20. The legacy single-item form denotes the corresponding singleton list. For retry equality use that normalized input list, preserving order and repeated entries. For stock aggregate quantities by product. The entire order succeeds or the entire order fails with `Shortage`. Apply [T04](T04-capped-member-discount.md)'s rebate once to the sum of line gross amounts. Cancel and ship all quantities together. Keep the existing request and order checks.

**Examples.** With two A and two B, `[(A,1),(B,3)]` fails without changing either product. A fresh request for `[(A,1),(A,2)]` also fails. A member ordering `[(A,1),(B,2)]` receives `Held(1006)` on gross 1,106. Stock becomes A `(1,1,0)` and B `(0,2,0)`.

**Contract obligations.** Distinguish ordered request identity from aggregated stock demand. Require exact basket pricing and atomic changes across every affected product. Preserve untouched products.

**Independent check.** Derive aggregate demand and total price from the original lines. Permuting lines with fresh keys on identical initial states preserves net price and stock. Under the same key a changed list conflicts. Detect partial debits, independent checks of repeated lines and per-line rebates.
