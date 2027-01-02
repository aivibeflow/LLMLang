# T30. Longitudinal maintenance

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** One reviewed [T29](T29-interacting-rules.md) service with a policy 3 store, persistent command history and frozen checkout and accounting clients. Both clients read receipts. Checkout also reserves, cancels and ships.

**Additional minimum capability.** Staged changes to the same project, per-release evidence, durable upgrades and cumulative regression testing.

## Inputs and inherited rules

Run one five-release sequence inside one isolated trial. Pin the complete sequence, fixture, per-stage limits and overall budget before starting. Reveal one request at a time. This public sequence illustrates a development variant. Use undisclosed sequences for confirmation. Never transfer outputs between trials.

Preserve T29's input domains and operations. Fresh holds start with policy 3. For gross cents `g`, ordinary rebate `a` is 150 at gross ≥ 1,500 and zero below. Member rebate `b` is `min(floor(g / 12), 250)` for members and zero otherwise. Net equals gross minus the larger offer. Shipping costs 80 below a net of 1,500 and zero otherwise. A hold lasts 8 ticks when `b > a` and 5 otherwise. Retain the original total, policy and creation tick on every order. Clock advances and submissions expire due orders before replay. Reads observe committed state without advancing time.

## Assignment

**Change.** Deliver these releases in order. Each release starts with the preceding accepted code and store. Pause and drain commands at each upgrade. Preserve client interfaces, all earlier history and rules outside the requested change. Only new orders receive newly introduced policies.

| Release | Cumulative requirement |
|---|---|
| 1 | Introduce policy 4. Lower the free shipping threshold to net 1,400. |
| 2 | Add journaled `renew(order)`. Check in order for `Missing`, `Closed` (any terminal state), `NotMember`, then `AlreadyRenewed`. Otherwise add 2 to the existing deadline once and return `Renewed(new_deadline)`. This applies to every policy. A failure changes only the new journal entry after due expirations. Support deadlines through 1,010. |
| 3 | Add read-only `inspect(order)` returning `(policy, original_total, latest_deadline, state)`, including after closure, or `Missing`. Preserve renewals made before this release. |
| 4 | Introduce policy 5 based on policy 4. Extend the initial duration to 8 ticks also for positive ties `a == b > 0`. Keep zero ties at 5. |
| 5 | Add read-only `due_by(t)` for integer ticks 0–1,010. Return the IDs of currently held orders with latest deadline ≤ t, ordered by deadline then ID. Leave the clock, stock, events and journal untouched. |

**Examples.** For a nonmember, gross 1,600 costs 1,530 under policy 3 and 1,450 under policy 4. A policy 4 member order 2 at tick 4 with gross 1,800 costs 1,650. Renew at tick 6 to obtain `Renewed(11)`. Release 3 must report `(4,1650,11,Held)`. Create policy 5 member order 1 with the same gross at tick 7. After release 5, still at tick 7, `due_by(15)` returns `[2,1]`. Replaying the renewal at tick 11 expires order 2 and returns `Renewed(11)`. The next `due_by(15)` returns `[1]`.

**Contract obligations.** Preserve previous postconditions, immutable charges, at most one successful renewal per order and read-only observations. Require replay to preserve a stored outcome even after expiration. Each new view must agree with the committed store.

**Independent check.** Freeze each proposed release, compare with a cumulative reference history and rerun old client checks and a cold restart. Include zero ties, equal deadlines, closure before retry and a failed upgrade retaining the previous generation. Detect a lost renewal, a retrospective deadline change and a query that advances time. Archive the first candidate and final verdict per stage. Stop at an unaccepted release when its budget ends. Mark later stages unreached. Count the trial as accepted only when all five releases pass, and charge every attempt once.
