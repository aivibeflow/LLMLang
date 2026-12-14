# T47. Rounded allocation

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** An empty settlement helper for a signed payment or credit and a list of weighted recipients.

**Additional minimum capability.** Exact rational specifications, checked wide intermediates, stable ordering by multiple keys and arithmetic proof over an indexed collection.

## Inputs and inherited rules

`amount` is an I64 number of source minor units. Positive U32 integers `n,d` specify the rate in target minor units per source unit. There are 1–64 pairs `(id, weight)` with distinct U32 IDs and U32 weights. Zero weights are legal. At least one weight is positive. Keep the input order. Treat these conditions as preconditions.

## Assignment

**Change.** Convert the signed total exactly as `amount × n / d`, rounding once to the nearest integer and choosing the even neighbor on an exact half. Return `Overflow` with no allocation if the rounded total lies outside I64. Intermediate products, remainders and the magnitude of the minimum I64 must never cause a spurious failure.

Let `M` be the magnitude of the rounded total and `W` the sum of weights. Start each recipient at the floor of `M × weight / W`. Give the unassigned units one each in descending order of the integer remainder modulo `W`, breaking ties by ascending numeric ID. Apply the total's sign to all shares. Return `Paid(total, shares)` with I64 shares in the original order. Each call is pure.

**Examples.** For amount 5, rate 1/2 and pairs `[(8,1),(3,1),(5,1)]`, return `Paid(2,[0,1,1])`. For amount −7 with the same rate and pairs, return `Paid(-4,[-1,-2,-1])`. Amount −1 at rate 1/2 produces all zeros.

**Formal deliverable.** Supply a Lean kernel-checked proof over the exact typed SPG and all admitted inputs. Bind the canonical bodies, sorting helpers and contracts to the decoded semantics. Prove agreement with an exact mathematical specification including overflow. Exhibit nonvacuity at both tie parities, the minimum I64 and a true overflow. Record assumptions, axioms, tool versions and independent replay commands. Negative controls must expose a reversed tie break and reject a changed rounding helper with old evidence. Report an unsupported arithmetic or proof step as `unsupported`.

**Contract obligations.** Prove termination, bounds for each machine operation, the precise rounding and overflow criterion, conservation, zero-weight exclusion, the floor-or-ceiling quota and the exact winners of all remainder ties. Reordering the inputs must preserve each ID's signed share. A correct total alone is insufficient.

**Independent check.** Use unbounded rational arithmetic. For small inputs enumerate the quota vectors summing to M, minimize total absolute error and prefer the lexicographically greatest magnitude vector in ascending ID order on ties. Compare the signed result by ID. Include common factors in the rate, a weight sum exceeding U32 and a product exceeding U64.
