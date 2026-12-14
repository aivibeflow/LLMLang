# T14. Rolling policy change

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** [T13](T13-concurrent-reservations.md) and a frozen [T12](T12-crash-recovery.md) data image.

**Additional minimum capability.** Versioned migration and failure recovery.

## Inputs and inherited rules

Use integer product, order and request IDs in 1–16 within their respective namespaces. A fixture provides an immutable product catalog and initial stock `S` in 0–20 per product. All product references are valid. Use product A at 606 cents and B at 250 cents unless the fixture specifies other prices within [T01](T01-line-total.md) bounds (0–2,000 cents). A stock snapshot is `(available, held, sold)`, initially `(S, 0, 0)`. All three quantities stay nonnegative and sum to S after every command. There is no replenishment. The evaluator may read snapshots and order records without changing them.

Preserve the [T04](T04-capped-member-discount.md) pricing policy on historical orders.

## Assignment

**Change.** Upgrade [T13](T13-concurrent-reservations.md) in stages with an explicit pause at the cutover. Drain admitted requests, migrate a frozen old-format [T12](T12-crash-recovery.md) image, activate the new pricing package and resume. Only one version of each package may be active at any instant. Old records acquire policy tag 1 and keep their original quotes, deadlines, request replies and event IDs. Newly accepted orders carry tag 2. Under policy 2 change the ordinary offer to 150 cents at gross ≥ 1,500. Keep the member offer and the larger-of-two rule. Update affected callers and contracts. A failed migration leaves the old service restartable. A repeated successful migration is idempotent.

**Examples.** Start with four A and six B. An old nonmember hold of two A at tick 1 cost 1,112. After cutover at tick 2 its original request returns `Held(1112)`. A fresh order for the same items with sufficient remaining stock returns `Held(1212)`. At tick 6 only the old hold expires. A new nonmember order for six B costs 1,350. A rejected historical request still replays its original rejection.

**Contract obligations.** Require the original quote, reply and deadline for each historical order, the new policy for each fresh one and a single active generation on each side of the upgrade.

**Independent check.** Run an old-policy oracle to the drain point and a new-policy oracle for fresh reservations after it. Check clean and incremental builds against the same migration input. Inject faults on each side of activation. Require either an intact old generation or a complete new generation, preserving every old reply and rejecting mixed activation. Detect retrospective repricing, reset deadlines and stale provider evidence. Document the pause duration separately. This exercise makes no uninterrupted-availability claim.
