# T37. Two-phase commit

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** Reviewed [T24 distributed reservations](T24-distributed-reservations.md) with a coordinator C and two independently durable warehouses A and B. Add cancellation before a decision and recovery of a participant that never saw the prepare.

**Additional minimum capability.** Separate durable transitions, replayable protocol messages, conditional liveness and per-site restart.

## Inputs and inherited rules

Use a single transaction with ID 1. Each warehouse has initial stock 0–5 and demand 1–5. There are no concurrent stock changes. C has durably accepted the request. Each action delivers one message, requests a retry, cancels, restarts one node or stutters. A node may restart immediately after persistence and before any response. Durable changes at one node are atomic. Message delay, loss and replay are arbitrary. A retry regenerates messages from durable state. Retain previously sent messages for delayed or duplicate delivery. There are no timeouts that settle a vote.

## Assignment

**Change.** C retries prepares until it has both distinct votes or a decision. A warehouse with sufficient stock durably votes `Yes` and holds its demand. Otherwise it votes `No` without a hold. Persist the vote and any hold together. C stores each vote once. In the action that records the second distinct vote, decide `Commit` for two yes votes or `Abort` otherwise.

A cancellation delivered at C with no decision atomically decides `Abort` even with no votes. Cancellation returns `Accepted` whenever the resulting decision is abort, including retries. After commit return `TooLate`. Ignore votes delivered after a decision. Send decisions only from the durable record. Retry until both distinct settlement acknowledgments are durable at C.

Settlement converts a hold to confirmed stock on commit or releases it on abort. Abort arriving before prepare records a permanent aborted settlement with no vote. A late prepare there returns `Closed`, which cannot count as a vote. Where a vote already exists, duplicate prepares always repeat that vote without another hold. Repeated decisions repeat the acknowledgment without changing stock. Client status is `Pending` until both acknowledgments arrive, then the permanent decision. The cancellation response is separate from this status.

**Examples.** With stock and demand both (1,1), A prepares before cancellation and B receives abort first. A releases its hold. A delayed prepare at B returns `Closed`. After both acknowledge, the result is `Abort`. If both yes votes reached C before the cancellation, the response is `TooLate` even while settlement is incomplete.

**Formal deliverable.** Generate TLA+ from the typed SPG transitions. Check TLC safety with two sites, one transaction, unit demand, each initial stock in {0,1} and at most one cancellation. Use one sent bit per distinct message, permitting unlimited replay. Retry can set a missing bit and a delayed delivery can read any set bit. Model restarts between local durability and send. Separately require eventual final status on a suffix with all nodes available, no more loss or restarts and weak fairness for each continuously enabled retry and delivery. Exhibit a late hold when the abort marker is omitted and an infinite pending loop without delivery fairness. Compare enabled actions, visible successors and counterexamples to an independent reference. Separate model results from runtime replay and mark unsupported projections explicitly.

**Contract obligations.** One durable decision governs both participants. A yes vote protects its hold until settlement. At each site available, held and confirmed units sum to initial stock. A settled site never reopens. No final reply precedes both matching acknowledgments.

**Independent check.** Explore both orders of the last vote and cancellation, and both orders of abort and prepare at an untouched site. Crash between each durable update and outgoing reply. Inspect status and all local records before and after a reliable drain.
