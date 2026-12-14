# T15. Promotion combinations

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** [T10](T10-atomic-multi-item-holds.md).

**Additional minimum capability.** Tagged choices, exact integer arithmetic and contracts for a result with an amount and a reason.

## Inputs and inherited rules

Keep the ordered basket of 1–4 lines, positive quantities totaling at most 20 and integer unit prices of 0–2,000 cents. Gross `g` is the sum of line amounts. Keep the [T04](T04-capped-member-discount.md) base rebate, the larger of 100 cents for `g ≥ 1000` (otherwise zero) and `min(floor(g / 12), 250)` for members (otherwise zero).

## Assignment

**Change.** Add `choose(g, member, bonus, exclusive)` for every integer gross in 0–40,000 and all Boolean flag combinations. Select the greatest eligible discount, breaking ties by the first row below. Return the winning tag and discount in cents.

| Tag | Eligible when | Discount |
|---|---|---|
| Exclusive | `exclusive` and `g ≥ 1200` | 180 |
| Bonus | `bonus` and `g ≥ 600` | Base rebate plus 75 |
| Base | Always | Base rebate |

Use the winner once per reservation. Store its tag and discount with the order and return `Held(g − discount)`. The two promotion flags default to false. Include both normalized flags in retry equality, even if they do not affect the price. Preserve stock, rejection and replay rules.

**Examples.** With all three flags true, gross 1,200 selects Exclusive for 180. Gross 1,260 also selects Exclusive for 180 by tie priority. Gross 1,272 selects Bonus for 181. A member at gross 3,000 with only the exclusive promotion enabled keeps Base for 250.

**Contract obligations.** Require the exact tag and amount, eligibility, dominance over every other eligible option and priority on equality. Require the stored decision and the reply to agree.

**Independent check.** Enumerate all 320,008 direct calls against a decision table. Exercise reservations with repeated lines and changed retry flags. Reject a stacked exclusive offer, an unconditional preference for Exclusive and a wrong tag at a tied price.
