# T24. Distributed reservations

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** Independent coordinator and two warehouse participants A and B in a deterministic simulator. Each has a separate durable store with atomic local writes.

**Additional minimum capability.** Persistent state machines, replayable messages, restart and explicit fault boundaries.

## Inputs and inherited rules

Run one reservation with immutable ID 1 and demand 1–5 units at each warehouse. Each starts with 0–5 available units. All quantities are integers. No other writers exist. The simulator selects a prefix of up to 32 actions, then reliably drains pending work within a fixed step budget. An action delivers or drops one pending message, duplicates a previously sent message into the queue, restarts a node from durable state or requests a resend. A restart preserves in-flight messages. The simulator retains message history for duplicate delivery. Resend must allow progress after loss. There is no timeout decision.

## Assignment

**Change.** Persist the request before sending prepare messages. Each warehouse votes once. If it has enough units, record the exact provisional hold and `Yes`. Otherwise keep inventory unchanged and record `No`. Persist each vote and inventory change together. Repeated prepares return the original vote even after settlement.

After both distinct votes, persist `Commit` for two yes votes or `Abort` otherwise before announcing it. Each participant atomically records settlement and converts its hold to a confirmed reservation on commit or releases it on abort. A participant that voted `No` records abort without changing inventory. Repeated decisions repeat the acknowledgment only. Keep retrying missing votes or acknowledgments on resend and during drain. Report `Pending` until the coordinator has durably recorded both distinct settlement acknowledgments, then report the decision permanently.

```mermaid
flowchart TD
    P["Collect two votes"] -->|Both yes| C["Persist commit"]
    P -->|Any no after both votes| A["Persist abort"]
    C --> W["Await two settlement acknowledgments"]
    A --> W
    W -->|Both recorded| F["Expose final result"]
```

The durable decision can precede the client-visible result. Temporary differences between local settlement states are allowed while pending.

**Examples.** With stock `(3,1)` and demand `(2,2)`, A can hold two units while B refuses. Replay A's prepare after abort. A still votes yes and available stock stays `(3,1)`. With stock `(3,2)` and the same demand, restart after A settles but before its acknowledgment arrives. Drain to `Commit`, available `(1,0)` and confirmed `(2,2)`.

**Contract obligations.** Enforce stable votes, a unique durable decision and at most one stock effect per phase per participant. Available, provisional and confirmed quantities stay nonnegative and sum to local initial stock. A final reply requires both matching settlements.

**Independent check.** Inspect the durable records after each action. Compare the drained result to a centralized capacity check. Drop and duplicate each message type, deliver stale prepares and restart between persistence and send. Catch duplicate votes counted as two sites, early replies and stranded holds. Eventual completion is tested only under the stated drain assumption.
