# T04. Capped member discount

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** [T03](T03-extract-the-pricing-rule.md).

**Additional minimum capability.** Boolean parameters, integer quotient and caller updates.

## Inputs and inherited rules

Prices are integer cents. Inputs are signed 64-bit integers unless marked Boolean. Unit price `u` is in 0–2,000 and quantity `q` in 1–20. All bounds are inclusive. These are input preconditions. For valid inputs the function must succeed with the specified value. No additional precondition, permitted error, I/O or hidden mutable state is allowed. Gross amounts `g` are in 0–40,000. Validate full public input domains independently, including direct helper tests when a helper is required.

The ordinary rebate is 100 cents for gross amounts of at least 1,000 cents and zero otherwise.

## Assignment

**Change.** Keep the [T03](T03-extract-the-pricing-rule.md) two-function structure. Append a Boolean `member` argument to both functions. All customers qualify for the [T02](T02-threshold-discount.md) offer. Members also qualify for `min(floor(g / 12), 250)` cents. Award the larger discount once. Return gross minus that amount from `quote`.

**Examples.** For members, gross 999 gives 916 net, 1,000 gives 900, 1,200 gives 1,100, 1,212 gives 1,111 and 3,012 gives 2,762. For a nonmember, gross 3,012 gives 2,912. Use `(1506, 2)` for that gross.

**Contract obligations.** Require both results over their full declared domains. A bound on the discount alone permits an incorrect cap. See the [exhaustive helper control](../T04-MUTATIONS.md).

**Independent check.** Enumerate both membership values over all public and helper inputs. Test the tie, the first winning member offer, and both sides of the cap. Catch stacked discounts, rounding to nearest and loss of the nonmember threshold.
