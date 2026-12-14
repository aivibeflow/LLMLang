# T40. Distributed order service

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** Reviewed lease, two-phase settlement, replicated journal and membership adapters from T36–T39. Integrate their public interfaces for one checkout. Each component already has its own simulator. Preserve the component boundaries.

**Additional minimum capability.** Composed state machines, replicated idempotency records, durable handoff, external effect receipts and validation of a finite abstraction against component traces.

## Inputs and inherited rules

One order key K requests quantity q in 1–2 and unit price p in 1–3. Initial stock is 0–3 and wallet funds are 0–6, all integers. The journal starts empty. Stock and wallet have separate durable stores. The journal adapter exposes an ordered sequence of applied commands. A submitted command may be delayed or lost before application. Apply each committed command in order. Never act on a tentative entry. Membership change from ABC to BCD can freeze journal application once at any boundary. Keep the applied prefix and resume it only after the supplied joint certificate check succeeds. Discarding tentative work cannot undo an applied command.

Workers A and B have durable fencing tokens issued by a shared authority as in T36. For this integration there is at most one takeover, from token 1 held by A to token 2 held by B. The harness delivers a takeover as an atomic change of the active token at the authority. Only the shipping adapter checks this token on each delivery. Settlement uses the durable decision, independent of the worker. Delay, replay or lose messages and restart nodes between any two local actions. There is no global atomic write across stores.

## Assignment

**Change.** The first applied `Submit(K,q,p)` fixes the payload. A different payload returns `Conflict` without changes. Matching retries return current status. Before acceptance, status and cancellation return `Missing`. After acceptance the status is `Pending` until the terminal record is applied.

Each participant prepares once, holding q units or q times p credits when available and voting yes, otherwise voting no. Retry missing prepares. Record votes by site in the journal. Applying the second distinct vote atomically records `Commit` for two yes votes or `Abort` otherwise. Applying cancellation before a decision records abort, even without votes. Cancellation returns `Accepted` for abort and `TooLate` for commit. Ignore late votes. On delivery of the recorded decision each site settles once, consuming its hold on commit or restoring it on abort. Abort before prepare closes that site permanently. Retry settlement until both distinct acknowledgments are applied to the journal.

On abort, apply a terminal `Cancelled` record after both acknowledgments. Never issue a shipment. On commit, only after both acknowledgments, issue a shipment request for K and q. The shipping adapter atomically checks the active worker token, records one dispatch keyed by K and returns its receipt. A stale delivery returns `Fenced` even after dispatch. A matching current-token retry returns the original receipt across takeover. The current worker retries until a matching receipt is applied to the journal. That application records `Fulfilled(q,q*p)`. A delayed genuine receipt remains valid after takeover. Terminal records never change.

```mermaid
flowchart TD
    O["Accepted payload"] --> V["Collect votes"]
    V -->|Cancel or failed vote pair| A["Abort"]
    V -->|Both yes| C["Commit"]
    A --> R["Both release acknowledgments"]
    R --> X["Cancelled"]
    C --> S["Both consumption acknowledgments"]
    S --> D["Fenced dispatch"]
    D -->|Receipt applied| F["Fulfilled"]
    D -->|Lost reply or takeover| D
```

The journal orders cancellation against the last vote. External dispatch can be durable while the order still reports pending.

**Examples.** With stock 2, funds 5 and payload (2,3), the wallet refuses. Drain to `Cancelled` with balances (2,5). With funds 6, lose the first dispatch reply and replace the worker. Its successor obtains the original receipt. Drain to `Fulfilled(2,6)`, balances (0,0) and one dispatch.

**Formal deliverable.** Generate TLA+ from the typed SPG contracts. Model each adapter by its observable actions and justify the mapping of its concrete traces. Run TLC with one key, q and p fixed at 1, initial stock and funds independently 0 or 1, one optional cancellation, one optional freeze and resume, and one optional takeover. Use durable phase flags and pending message kinds with replay. Keep vote, settlement, acknowledgment, dispatch and receipt delivery separate. Check safety under arbitrary delay. For progress require a suffix with active stable membership, no message loss or restarts, all participants available and a live stable owner. Under weak fairness for each required local action, retry, delivery and journal application per site, require eventual terminal status after acceptance. Exhibit a double shipment with worker-scoped deduplication and a pending loop without receipt fairness. Compare enabled actions and observable successors to an independent reference. Report TLC bounds, unsupported projections, runtime replay and any unverified abstraction assumptions separately.

**Contract obligations.** Hold and consume resources at most once per site. An aborted order eventually restores both balances under the stated assumptions. Shipment requires both committed settlements. Fulfillment implies exact debits and one matching receipt. Reconfiguration and retry preserve the applied prefix and all terminal effects.

**Independent check.** Reconstruct the journal order from applied commands, then reconcile both ledgers and the independent dispatch log after each action. Vary payloads, stale tokens, partial acknowledgments, cancellation order and receipt loss around membership transfer. Run the full adapters as well as the abstract model.
