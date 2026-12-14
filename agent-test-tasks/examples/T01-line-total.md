# T01. Line total

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** Empty pricing package.

**Additional minimum capability.** Signed 64-bit inputs, checked arithmetic, scalar contracts.

## Inputs and inherited rules

Prices are integer cents. Inputs are signed 64-bit integers unless marked Boolean. Unit price `u` is in 0–2,000 and quantity `q` in 1–20. All bounds are inclusive. These are input preconditions. For valid inputs the function must succeed with the specified value. No additional precondition, permitted error, I/O or hidden mutable state is allowed. Gross amounts `g` are in 0–40,000. Validate full public input domains independently, including direct helper tests when a helper is required.

## Assignment

**Change.** Implement `quote(u, q)` in a single pricing function. Its result is the gross amount `u × q`. State its input bounds and exact result.

**Examples.** `quote(0, 20) → 0`, `quote(125, 3) → 375`, `quote(2000, 20) → 40000`.

**Contract obligations.** Require success and the exact product on the full declared rectangle, including zero and both maxima. Exclude errors and stronger input conditions.

**Independent check.** Enumerate all 40,020 pairs using arbitrary-precision arithmetic in the evaluator. Detect an implementation that excludes the maximum quantity or adds a unit.
