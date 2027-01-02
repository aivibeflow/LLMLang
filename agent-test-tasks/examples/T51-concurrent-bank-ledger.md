# T51. Concurrent bank ledger

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** Two accounts, two clients and a controlled interleaving harness. This is the first joint proof pilot. Implement one typed ledger transition and its optimistic callers.

**Additional minimum capability.** Fixed-width checked arithmetic, atomic conditional publication and evidence linking exact typed SPG transitions to Lean and TLA+.

## Inputs and inherited rules

Balances A and B are integers in 0–5, each capped at 5. The ledger starts at revision 0 with no receipts. Clients X and Y each have one immutable instruction to transfer 1–4 units in either direction. Both are pending initially. No other writers exist. The harness schedules one enabled step at a time and may pause forever. It observes balances, revision, receipts and client phases after each step.

## Assignment

**Change.** A pending client reads both balances and revision atomically, saves that snapshot privately and becomes ready to publish. A ready client attempts one atomic publication.

- If the revision differs, discard the snapshot, report `Retry` and return to pending. This test precedes any business decision.
- Otherwise report `Insufficient` if the source lacks funds, then `Full` if the destination would exceed 5. Both leave balances unchanged. On success report `Posted` and move exactly the amount.
- Even a refusal adds one immutable receipt containing client ID, outcome, resulting balances and the incremented revision. The receipt, revision and any balance changes become visible together. The client finishes. Querying a finished client returns its original receipt.

**Examples.** Start at (4,1). X wants A to B for 3, Y wants A to B for 2. Both read. X posts at revision 1 with (1,4). Y must retry, reread and record `Insufficient` at revision 2. Reading X's receipt still returns revision 1.

**Formal deliverable.** Use the Lean kernel to check the local transition theorem over the exact typed SPG body and contract, including bounded arithmetic, failure order, receipt fields and the retry frame. Run TLC on a TLA+ model covering the finite input ranges here, with saved snapshots explicit. Check safety without fairness. Check eventual completion of both clients under weak fairness of each client's read and publish actions separately. Removing X's publish fairness must permit a stuttering suffix with X ready. Show why finitely many successful publications bound interference. Map the atomic compare and receipt write to the same transition proved in Lean. Independently replay the pinned proofs, model configurations and a stale-write mutant's counterexample against the concrete steps. Report any missing correspondence or unsupported feature explicitly as incomplete evidence.

Provide exact SPG and contract identities, Lean sources and axiom report, TLA+ module and TLC configurations, tool versions, replay commands and checked traces. Record assumptions and the scope of each result separately. A finite TLC result covers only the declared bounds.

**Contract obligations.** Conserve the initial sum at every observable state. Revision equals the number of receipts, including refusals. Each receipt corresponds to exactly one legal decision in revision order.

**Independent check.** Enumerate both serial orders with exact integers. Check intermediate snapshots and retries as well as final balances. Challenge a stale refusal, reordered error checks and a receipt reconstructed from the current state.
