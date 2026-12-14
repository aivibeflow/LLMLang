# T02. Threshold discount

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** [T01](T01-line-total.md).

**Additional minimum capability.** Conditional execution and comparisons.

## Inputs and inherited rules

Prices are integer cents. Inputs are signed 64-bit integers unless marked Boolean. Unit price `u` is in 0–2,000 and quantity `q` in 1–20. All bounds are inclusive. These are input preconditions. For valid inputs the function must succeed with the specified value. No additional precondition, permitted error, I/O or hidden mutable state is allowed. Gross amounts `g` are in 0–40,000. Validate full public input domains independently, including direct helper tests when a helper is required.

Use the public signature `quote(u, q)` and gross amount `g = u × q`.

## Assignment

**Change.** Update only `quote`. Subtract 100 cents when gross is at least 1,000 cents. Keep the rule inline.

**Examples.** `quote(333, 3) → 999`, `quote(250, 4) → 900`, `quote(1001, 1) → 901`.

**Contract obligations.** Require a single 100-cent reduction exactly when the whole gross reaches 1,000 cents. Preserve the complete T01 domain.

**Independent check.** Compare all [T01](T01-line-total.md) pairs against a two-row decision table. Catch a strict comparison at the threshold and a discount applied per unit.
