# T39. Consensus reconfiguration

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** A reviewed [T38 replicated log](T38-replicated-log.md) has committed and applied slot 1. Old members A, B and C have its exact prefix. The starter freezes ordinary appends and starts a joint transition to B, C and D.

**Additional minimum capability.** Persistent promises, ballot-scoped evidence, joint quorum checks and state transfer with an exact prefix.

## Inputs and inherited rules

Decide the first command in slot 2 while changing membership. Ballot 1 proposes X and ballot 2 proposes Y. Each ballot has a distinct durable proposer. A candidate is the pair of the fixed new membership and one of X or Y. Acceptors A–D start with promise 0 and no accepted value. D must durably install the matching slot 1 before either phase. Until then reject both prepare and accept without changing the promise or recording a vote. Reject a mismatched prefix. One local step may complete before any reply is sent. Simulate restarts, delay, omission and duplicate delivery. No messages are forged. Repeated requests can recover durable responses.

## Assignment

**Change.** Require a joint quorum for each phase. A set contains at least two distinct members of ABC and at least two distinct members of BCD. A common member counts once in each group. Duplicate messages never add votes. Keep the two ballots' evidence separate.

On prepare for ballot b at least as high as the promise, persist b and reply with the last accepted ballot and value, if any. Reject lower ballots. The proposer freezes one proposal on its first joint set of distinct promise replies for that ballot. Use the value with the highest reported accepted ballot, or its own candidate if all reports are empty. Use the first reply per sender. Retries send the frozen proposal.

Accept a proposal with ballot at least the local promise. Persist that promise and the accepted ballot and value together. Never accept two values at one ballot. A matching replay at the promised ballot can repeat the response. A later promise prevents further lower-ballot votes. An acceptance remains a historical vote after a later promise. A value is chosen as soon as acceptances for the same ballot and value form a joint quorum, even before a learner receives the replies. A learner may install BCD and publish slot 2 only on collecting that certificate. Repeated installation of the same value has no effect. Prefix transfer and a promise alone never authorize activation. Stop new proposals after installation. No slot 3 is in scope.

**Examples.** AB is an old majority but fails the new majority. BC alone satisfies both. If B and C accepted X at ballot 1, the ballot 2 proposer receiving fresh promises from A, C and D must propose X. A delayed certificate for ballot 1 and a later certificate for ballot 2 can both support the same installed command.

**Formal deliverable.** Generate TLA+ from typed SPG transitions. Check TLC safety over four acceptors, one fixed prefix, one changing slot, two ordered ballots and two commands. Use response sets keyed by ballot and member. Retain the first promise reply and durable vote history for delayed delivery. Check each ballot alone and both racing. For progress start ballot 2 and require a suffix where its proposer, the learner, B and C remain available without loss or restart. Both B and C have the exact prefix. Require weak fairness of each missing prepare, reply, proposal, accept and learn step for this quorum. Require eventual installation. Exhibit competing choices if the higher ballot ignores accepted values and a pending cycle without delivery fairness. Compare enabled steps, successors and witness traces to an independent reference. Report finite checks, runtime replay and unsupported projections separately.

**Contract obligations.** Promises are monotone. All chosen values agree across ballots. No installation lacks a joint certificate for the exact prefix, slot, ballot and value. Transfer cannot modify slot 1. No operation uses only the new membership before installation.

**Independent check.** Enumerate all subsets of the four members in both phases. Keep an independent history of durable votes and distinguish choice from learning. Restart after promising or accepting, reorder certificates and check both possible first candidates.
