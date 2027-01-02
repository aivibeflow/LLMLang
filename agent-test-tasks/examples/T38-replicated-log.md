# T38. Replicated log

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** A fixed leader A, followers B and C, and a deterministic harness that records replication requests, acknowledgments, commitment and application as separate events.

**Additional minimum capability.** Persistent ordered sequences, cumulative acknowledgments, quorum counting and a checked abstraction of network replay.

## Inputs and inherited rules

All three logs, the applied journal and the leader's acknowledgment records start empty. The applied balance, commit index and applied index start at zero. There is no election or concurrent writer. The leader accepts at most two distinct client keys X and Y, each carrying an amount 1 or 2. Indices start at 1. Each step is an atomic local action. The harness delays, loses or repeats messages and restarts nodes without erasing durable state. A delivery must refer to a message previously sent. Retry regenerates missing requests and replies. The client can observe leader status and the applied balance after every step.

## Assignment

**Change.** Append a new key once at A. A repeated key with different amount returns `Conflict`. A matching retry returns its current status and creates no new entry. Replicate each entry separately with the index and exact predecessor identity, using a fixed empty prefix at zero. The first sends of both entries may be in flight before either reply arrives. A follower appends only the next entry after its matching prefix. On a gap return `Gap(next)` with no positive acknowledgment. For an identical existing entry repeat an acknowledgment of the follower's **current durable prefix**. Reject any conflicting entry without truncation. An acknowledgment carries sender, index and exact prefix identity and may be sent only after durability.

A counts its own durable prefix once. On receipt of a matching follower acknowledgment, atomically persist that site's maximum acknowledged index and advance the commit index to the largest prefix supported by a majority of distinct recorded sites. A counts a remote prefix only through the matching acknowledgment persisted at A. A durable follower append without that delivery cannot advance commitment. Ignore invalid acknowledgments. Retry from the first unacknowledged entry for each follower. A only applies the next committed entry in order. Persist its key, credit and resulting balance together with the applied index. A client sees `Pending(index)` until application and then `Credited(index,balanceAtApplication)` permanently. Followers never credit the balance.

**Examples.** Append X for 2 then Y for 1. B sees entry 2 first and returns `Gap(1)`. B then appends 1 and 2. Its acknowledgment for 2 suffices to commit both entries at A. Before application both remain pending. Applying twice in order returns balances 2 and 3. Retrying X returns the original balance 2.

**Formal deliverable.** Generate TLA+ from the typed SPG log, acknowledgment and apply transitions. Run TLC with three sites, each order of the two keys, unit amounts and prefixes 0–2. Model delayed delivery by selecting any leader entry or any previously acknowledged exact prefix of a follower. Include the step between follower persistence and acknowledgment. Lost messages and restarts with no visible effect may stutter. Check safety without fairness. After both requests are durable at A, require eventual application if eventually A and B remain available with no further loss or restarts on that path and missing replication, acknowledgment and apply actions for that pair are individually weakly fair. C may be absent. Show an uncommitted credit when application uses the log length and a pending cycle without acknowledgment fairness. Compare enabled actions and observable successors with an independent reference. Separate runtime replay from the finite checks and report unsupported projections explicitly.

**Contract obligations.** Each follower log is an exact prefix of A. Durable acknowledgments never regress. The commit index equals the largest prefix supported by the recorded quorum at A. The applied index never exceeds that commitment, which never exceeds the majority durable length. Each key changes the balance once, in log order.

**Independent check.** Reconstruct each acknowledged prefix from the sender's history. Compare the visible journal with a sequential fold after each apply action. Try gaps, delayed shorter acknowledgments and restarts on both sides of quorum formation. Inject malformed records at the validation boundary separately from ordinary network histories.
