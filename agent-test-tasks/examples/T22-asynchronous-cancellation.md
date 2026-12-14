# T22. Asynchronous cancellation

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** Reviewed [T21 ledger](T21-nested-transactions.md) with a scheduler, a split transfer adapter and an exclusive writer lease.

**Additional minimum capability.** Controlled cancellation delivery, explicit cleanup and observable task completion.

## Inputs and inherited rules

Run one asynchronous transfer from a clean ledger with no open transaction. A, B and C each hold 0–20 integer credits. Source and destination differ. The amount is 1–20 and covered by the source. Preserve T21's ordinary commands. The supplied adapter exposes tentative debit, tentative credit with journal append, atomic outer commit and lease release as distinct steps.

## Assignment

**Change.** Acquire one lease and open one transaction. Allow an external reader at every scheduler checkpoint. The scheduler delivers zero or one request at each reached checkpoint in the table and one optional request immediately before lease release, including on the rollback path. Respond to the first precommit request by rolling back before releasing the lease. Once published, keep the successful result. Further requests during cleanup must allow it to finish. Return only after releasing the lease exactly once.

| Delivery checkpoint | Required terminal outcome | Committed view at completion |
|---|---|---|
| After begin, after debit, or after credit before commit | `Cancelled` | Original balances and empty journal |
| First request after commit, or no request | `Completed(OK)` | One transfer and one matching entry |

**Examples.** From `(8,0,0)`, move 5 from A to B. Cancellation after the debit leaves the reader at `(8,0,0)` throughout. Cancellation just after commit leaves `(3,5,0)` with one journal entry. A second request before release changes neither outcome.

**Contract obligations.** Require the complete old view before publication and the complete new view afterwards. Every exit restores depth zero and leaves no outstanding lease. The task's cancellation request and final outcome are separate observations.

**Independent check.** Have the scheduler issue every subset of checkpoint requests, including a request during rollback cleanup. Verify the ordered adapter calls and reads, terminal result and lease counters within a fixed step bound. Reject hidden checkpoints, leaked tentative debits, early completion or successful commits reported as cancelled. Record progress under this scheduler separately from state proofs.
