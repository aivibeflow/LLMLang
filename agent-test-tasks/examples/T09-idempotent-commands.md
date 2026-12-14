# T09. Idempotent commands

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** [T08](T08-order-lifecycle.md) with faulty retry handling.

**Additional minimum capability.** Stable keys, payload comparison and stored replies.

## Inputs and inherited rules

Use integer product, order and request IDs in 1–16 within their respective namespaces. A fixture provides an immutable product catalog and initial stock `S` in 0–20 per product. All product references are valid. Use product A at 606 cents and B at 250 cents unless the fixture specifies other prices within [T01](T01-line-total.md) bounds (0–2,000 cents). A stock snapshot is `(available, held, sold)`, initially `(S, 0, 0)`. All three quantities stay nonnegative and sum to S after every command. There is no replenishment. The evaluator may read snapshots and order records without changing them.

## Assignment

**Change.** The starter wraps [T08](T08-order-lifecycle.md) with `submit(key, command)` but remembers only successes. Repair it. The first submission stores the complete command and its reply, including failures. Repeating the same key and payload returns the original reply regardless of subsequent state. A different payload at the same key returns `Conflict` without replacing the original record or executing the new command. Distinct keys run ordinary [T08](T08-order-lifecycle.md) checks. A failed command changes only its journal entry.

**Examples.** For one-unit nonmember reservations with one A in stock, key 1 reserves order 1. Key 2 attempts order 2 and gets `Shortage`. Key 3 cancels order 1. Replaying key 2 still returns `Shortage`. Fresh key 4 for that same order 2 request succeeds. Key 1 with a different member flag returns `Conflict`. Replaying original key 1 still returns the first successful reply and leaves order 1 cancelled.

**Contract obligations.** Relate each key to its first payload and complete outcome. Replays and conflicts preserve the journal and domain state. New failures are recorded without changing the order or stock.

**Independent check.** Replay all prefixes of this trace with duplicates inserted before and after the stock change. Detect a failure recorded as a success, an overwritten key and a retry that reevaluates present availability.
