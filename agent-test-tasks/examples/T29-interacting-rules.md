# T29. Interacting rules

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** A [T14](T14-rolling-policy-change.md) service with separate pricing, reservation, expiration and receipt modules. This branch uses its original storage schema.

**Additional minimum capability.** Contracts across package boundaries and state transitions, persistent order snapshots and deterministic time.

## Inputs and inherited rules

Use product, order and request IDs in 1–16, integer unit prices of 0–2,000 cents and initial stock of 0–20 per product. A basket has 1–4 ordered lines with positive quantities totaling at most 20. Membership is Boolean. Gross `g` is the sum of line amounts. Commands use nondecreasing ticks from 0 to 1,000. Preserve [basket atomicity](T10-atomic-multi-item-holds.md), [request replay](T09-idempotent-commands.md), [expiration before replay](T11-expiring-reservations.md) and durable publication. Use sequential histories for this change.

## Assignment

**Change.** Introduce policy 3 for fresh reservations only. Keep all earlier orders, deadlines and recorded replies unchanged. Apply these rules once per basket.

| Step | Required result |
|---|---|
| Offers | Ordinary `a = 150` when `g >= 1500`, else 0. Member `b = min(floor(g / 12), 250)` for members, else 0. |
| Merchandise | Net `n = g - max(a, b)`. A tie goes to the ordinary offer. |
| Shipping | Fee is 80 cents when `n < 1500`, otherwise zero. This also applies at zero gross. |
| Reservation | Return `Held(n + fee)`. Deadline is the creation tick plus 8 when `b > a`, otherwise plus 5. Support deadlines through 1,008. |
| Receipt | For any recorded order return its original total including shipping, even after closure. Earlier policies have zero shipping fee. Unknown IDs return `Missing`. |

A new key for an existing order returns `Duplicate` before stock checks. A shortage reserves nothing. Neither failure creates an order. Retry lookup precedes both checks. A replay returns the original reply and never changes the deadline. Shipping a held order and cancelling it preserve the recorded total.

**Examples.** A nonmember pays 1,579 on gross 1,649 and 1,500 on gross 1,650. At tick 4, a member with gross 1,800 pays 1,650 and expires at 9. Gross 1,812 yields 1,661 and expires at 12. Replaying the first request as the first operation at tick 9 returns `Held(1650)` while expiring that order and releasing its stock once.

**Contract obligations.** Tie the total and deadline to the same original offer inputs. Require conservation of stock, expiration before request lookup and immutable receipt values across all terminal states.

**Independent check.** Evaluate both membership values across the gross domain in the pricing module. Compare the service against a separate transition table around the fee threshold, tie, cap and deadlines. Replay earlier policies. Detect a fee based on gross, an extended deadline on ties, an early return before expiration or a receipt recalculated after upgrade.
