# T03. Extract the pricing rule

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** [T01](T01-line-total.md).

**Additional minimum capability.** Exact direct calls and call checks.

## Inputs and inherited rules

Prices are integer cents. Inputs are signed 64-bit integers unless marked Boolean. Unit price `u` is in 0–2,000 and quantity `q` in 1–20. All bounds are inclusive. These are input preconditions. For valid inputs the function must succeed with the specified value. No additional precondition, permitted error, I/O or hidden mutable state is allowed. Gross amounts `g` are in 0–40,000. Validate full public input domains independently, including direct helper tests when a helper is required.

For `quote(u, q)`, charge gross `u × q` minus the rebate. The threshold is inclusive.

## Assignment

**Change.** Starting directly from [T01](T01-line-total.md), deliver the [T02](T02-threshold-discount.md) behavior. Add a private `rebate(g)` returning 0 below 1,000 and 100 otherwise. Compute gross once and call this helper from `quote`. Keep the public signature and one package.

**Examples.** All [T02](T02-threshold-discount.md) examples still apply. `rebate(999) → 0`, `rebate(1000) → 100`.

**Contract obligations.** Require the helper result on every gross from 0 to 40,000 and the corresponding public net amount. Check separately that the caller uses the required helper.

**Independent check.** Run the [T02](T02-threshold-discount.md) oracle and all 40,001 helper inputs. Inspect the resolved call and required contract. Detect an unused helper with duplicated inline logic and a caller that passes unit price in place of gross.
