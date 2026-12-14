# T34. Readers–writer lock

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** An independent shared lock fixture with a controllable dispatcher and an observer of admissions, grants and releases.

**Additional minimum capability.** Ordered requests, concurrent reader ownership, exclusive writers and per-request progress checks.

## Inputs and inherited rules

Readers A and B and writers X and Y can each request the lock once. Their roles are fixed. The queue and holder set start empty. Each client is idle, queued, holding or finished. Observe all client states, queue order and holders after every operation. Calls may overlap. Require an atomic history that respects nonoverlapping calls.

## Assignment

**Change.** An idle client's `request(c)` appends c to the queue and returns `Queued`. A repeat from any other state returns `Used`. A queued client's `grant(c)` removes c and installs it as a holder on success, returning `Granted`. All unsuccessful grants return `Wait`. Apply these rules.

- A queued reader may enter if no writer holds the lock and no writer stands ahead of that reader. Readers in this leading group may enter in either order, even while another reader holds the lock.
- A writer may enter only at the queue head and only with no holders.
- `release(c)` by a holder ends its participation and returns `Released`. Everyone else gets `Denied`. Failed calls preserve the full state. Releasing a holder does not implicitly grant a waiter.

**Examples.** A, X, B and Y queue in that order. A enters. B must wait even while A holds a read grant. After A leaves, X alone can enter. When X leaves, B is ahead of Y. In a separate run with queue A, B, X, B may enter before A and both readers may hold the lock together.

**Formal deliverable.** Generate TLA+ from typed SPG contracts. Compare enabled grants and all successors with an independent four-client reference. Use TLC to check safety without fairness, then eventual acquisition and release of each queued request under weak fairness of each client's enabled grant and release. Requests are optional. Save traces for a reader bypassing a queued writer, a writer entering with one reader still active and a stalled writer when its grant fairness is removed. Save configuration, model, commands and versions. Separate native comparisons, source correspondence and unsupported steps from finite results.

**Contract obligations.** A writer holds alone. A later reader never passes an earlier waiting writer. Earlier readers retain their eligibility when a writer arrives. Queue and holders are disjoint and every grant belongs to a unique request.

**Independent check.** Enumerate legal admission orders and compare both permitted and forbidden grants. A lock serializing all readers fails even if it enforces exclusion. Challenge a reader grant racing a writer request, reversed reader release order, repeated release and simultaneous writer grants. Replay the nonsettling loop under the exact weakened fairness assumptions.
