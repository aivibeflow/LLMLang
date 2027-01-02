# T28. Historical migration

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** A frozen [T14](T14-rolling-policy-change.md) store with mixed pricing policies, a pinned catalog and a durable generation switch.

**Additional minimum capability.** Validation across schemas, deterministic conversion, interruption testing and restart from either generation.

## Inputs and inherited rules

Store A contains 0–16 orders keyed by unique IDs in 1–16. Each stores the original ordered basket of 1–4 lines, positive quantities summing to at most 20, Boolean membership, policy tag and charged net cents. Immutable unit prices are in 0–2,000 cents. Gross is the sum of line amounts. Preserve the order state, deadlines, stock, logical clock, request journal including failures, and numbered event history.

| Policy | Ordinary rebate, zero below threshold | Member rebate, zero for nonmembers |
|---|---|---|
| 1 | 100 at gross ≥ 1,000 | `min(floor(gross / 12), 250)` |
| 2 | 150 at gross ≥ 1,500 | `min(floor(gross / 12), 250)` |

The net equals gross minus the larger rebate. Fault fixtures may replace tags with unknown values or alter stored net amounts. Other source fields are valid.

## Assignment

**Change.** With writes paused, migrate to store B. Replace each net with the pair `(gross, applied_rebate)`, keeping the tag and all other data. Validate against that order's original policy. On any unknown tag or mismatched net, return `Invalid(order_id)` for the lowest offending ID and leave A active. Otherwise publish one complete B generation and return `Ready`. Retrying on the committed B generation returns `Ready` without rewriting it. Resume policy 2 for new orders. Keep the public net and retry interfaces unchanged.

**Examples.** For a nonmember ordering two units at 606, policy 1 converts 1,112 to `(1212,100)` and policy 2 converts 1,212 to `(1212,0)`. For a member both convert 1,111 to `(1212,101)`. Retain each distinct tag even where the pair is identical. If order 9 has an unknown tag and order 2 a wrong net, return `Invalid(2)`.

**Contract obligations.** Require the same order keys, policy tags and observable historical answers, exact decomposition by policy, preservation of unrelated records and failure without partial publication.

**Independent check.** Decode B through a separate reader and reconstruct A's observations. Compare stored replies including expired reservations and rejected requests. Permute source rows, corrupt multiple rows, interrupt each staging write and both sides of the switch, then restart twice. Detect selection of today's policy for all rows, loss of a tag, or journal reconstruction from current state. Record fault observations separately from proof coverage.
