# T53. Hierarchical quota transfers

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** A broker owns a root R with child groups A and B. Two concurrent jobs may transfer their unspent work between groups while reporting usage or cancelling.

**Additional minimum capability.** Atomic multi-node transitions, one-time request handling, immutable accounting history and proof of a shared-ancestor update.

## Inputs and inherited rules

Each node has a fixed integer work cap from 1 to 5. Initially open jobs X and Y each have a group and 1–3 reserved units. No work has been spent. Use only initial states satisfying every cap. At each group the charge equals local permanent spending plus the remaining reservations of open jobs currently there. R sums both groups. Counters start at those values.

Give each job three fixed command slots, one `move` to the other group, one `use(k)` with k in 1–3 and one `close` with outcome `Done` or `Cancelled`. Fix all six payloads and distinct IDs before the run. First issue of each command is optional and may occur in any order. Allow indefinite pauses and any number of retries after first issue. Only the progress check imposes fairness on each first close. A replay returns the stored reply for that command, including an error. Observe counters, jobs and receipts after every atomic step.

## Assignment

**Change.** On a new command check for a closed job first and report `Closed`. For an open job apply the following rules.

- `use(k)` returns `Excess` if k exceeds the remaining amount. Otherwise convert k reserved units to permanent spending at the current group and R. Return `Used`. The job stays open even at zero.
- `move` returns `Denied` if the destination would exceed its cap. Otherwise move only the remaining reservation and return `Moved`. A zero reservation can move. R's totals stay unchanged.
- `close` releases the remaining reservation and records the outcome. Return `Released` for either outcome. Prior spending stays where it occurred.

Store each first reply atomically with the decision. Failed commands change only the receipt set. Progress concerns settlement, not successful relocation.

**Examples.** For caps (R,A,B) = (4,3,2), X at A with 3 and Y at B with 1, X uses 2 at A and moves 1 to B. Closing X as cancelled leaves two spent at A and one reserved at B. Replaying X's use cannot charge B.

**Formal deliverable.** In Lean, kernel-check the exact typed SPG transition bodies and contracts for path deltas, zero reservations, error priority and replay. Run TLC on a TLA+ model of the six command IDs, their replies and all orders, including replays. Check all valid initial placements and amounts for caps (4,3,2) and (5,3,3), all k and both outcomes. Check safety without fairness. Under weak fairness of each job's first close, both jobs must eventually close even when other commands are never issued. Drop one close fairness assumption to exhibit nonsettlement. Relate each Lean-checked update to one atomic model step, including the unchanged root on a move. Independently replay the proof and model evidence and a mutant that relocates past spending. Mark unsupported or missing links incomplete.

Provide exact SPG and contract identities, Lean sources and axiom report, TLA+ module and TLC configurations, tool versions, replay commands and checked traces. Record assumptions and the scope of each result separately. A finite TLC result covers only the declared bounds.

**Contract obligations.** Reconstruct each node from live reservations and spend events at their original groups. Preserve both per-group caps and additivity at R. Never refund consumed work or double-charge a shared ancestor.

**Independent check.** Use an append-only event ledger. Check both serial orders for competing admissions to the last unit and a close racing a move. Compare every receipt and every group, even when root totals match.
