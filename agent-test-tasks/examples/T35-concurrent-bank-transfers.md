# T35. Concurrent bank transfers

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** An independent in-memory bank with two controlled workers, a shared request registry and an append-only settlement journal.

**Additional minimum capability.** Atomic updates over multiple records, idempotent replies, concurrent history comparison and finite temporal verification.

## Inputs and inherited rules

Accounts A, B and C start with 0–2 integer credits each and three credits in total. Later balances may reach three. A transfer has ID 1, 2 or 3, distinct source and destination and amount 1 or 2. Either worker X or Y may issue either operation. The registry and journal start empty. Observe all balances, request records and journal entries together at every operation boundary. Overlapping calls must admit one atomic order respecting nonoverlapping calls.

## Assignment

**Change.** Implement two operations with the following observable behavior.

- `submit(id,source,destination,amount)` binds an unused ID to this payload and returns `Pending`. It does not reserve funds. An identical retry returns the recorded status. A different payload for a bound ID returns `Conflict` without altering anything.
- `settle(id)` returns `Missing` for an unused ID. For a pending ID decide against the current balances at settlement. If covered, debit and credit the exact amount and record `Paid`. Otherwise keep balances unchanged and record `Declined`. Publish the balances, final status and one journal entry (ID, payload, outcome) atomically. Return that outcome on this and every later settlement of this ID. Neither retries nor conflicts append entries.

**Examples.** At (2,1,0) submit A to B for 2 with ID 1 and A to C for 1 with ID 2. If 1 settles first, 2 declines and balances become (0,3,0). If 2 settles first, 1 declines and balances become (1,1,1). A later credit to A cannot reopen a decline.

**Formal deliverable.** Generate TLA+ from the typed SPG contracts. Check all allowed initial triples, three IDs, twelve payloads per ID and both workers in TLC. Compare enabled operations and observable successors to an independent serial reference. Check safety without fairness. Require eventual settlement of each submitted ID under weak fairness of its successful settlement by either worker, including a decline. Submissions are optional. Replay a double debit, a split publication and a pending loop after removing fairness for one ID. Save model, configuration, commands, versions and witnesses. Separate native traces and source correspondence evidence from the finite results. Report unsupported steps explicitly.

**Contract obligations.** Every balance is nonnegative, the sum is three and each settled ID has exactly one matching immutable entry. Replaying the journal from the initial balances must explain every decision and the entire current balance vector. No observer sees an intermediate debit.

**Independent check.** Reconstruct legal serial histories from invocations and replies. Require one history to explain snapshots, journal order and all responses together. Race opposing transfers, conflicting submissions, concurrent settlement of one ID and two withdrawals competing for the last credit. Test whether a hidden intermediate state is observable even when final balances match.
