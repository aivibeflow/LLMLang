# T33. Scheduler with cancellation

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** An independent controlled queue and two competing claimers, adapting the example `0012 — Task queue with cancellation`.

**Additional minimum capability.** Generation-specific waits, cooperative cancellation, observable cleanup, typed SPG projection, TLC and concrete execution evidence.

## Inputs and inherited rules

Tasks A and B start absent. Workers X and Y each hold at most one execution right. The ready queue starts empty. A task may wait once in its body (generation 1) and once during cleanup (generation 2). Each wait ends in at most one requeue, so a task needs at most three claims. Outside a wait or after a resume, each phase can only start its unused wait or advance toward settlement. Record task, phase, generation, right and visible effects at each operation. Overlapping calls must admit an atomic order respecting nonoverlapping calls. Use logical events without sleeps.

## Assignment

**Change.** Implement the operations below. All worker steps on a task require its live right. Reject invalid rights, operations on absent tasks other than admission, duplicate admissions and invalid phase changes with `Invalid` and no state change. Terminal results are immutable.

| Operation | Observable transition |
|---|---|
| Admit a task | Append the task once to the FIFO in the body phase. |
| Claim on an idle worker | Return `Empty` if no work exists. Otherwise remove the head, create a right (task, claim number, worker) and resume its phase. A body claimed with cancellation requested skips directly to cleanup with outcome `Cancelled`. |
| Cancel | Record a request. A parked body becomes runnable once and retires its wait. A running body retains its right. Repeated requests, requests in cleanup and requests after settlement have no further effect. |
| Arm a wait | Register the phase's unused generation before parking. Reject a new body wait after cancellation. A worker with an armed wait must next commit that park. |
| Wake(task,generation,ready) | Recheck readiness. Ignore false readiness and stale generations. A matching true signal before park sets one pending wake. After park it retires the wait and enqueues the task once. Duplicates coalesce. |
| Commit park | Surrender the right. With a pending wake or a cancelled body, retire the wait and requeue once. Otherwise enter waiting. A cancellation request never satisfies a cleanup wait. |
| Return or take cancellation exit | A running unarmed body can return `Completed(7)` even after a request, or take the cancellation exit only after a request. Freeze the chosen outcome and start cleanup under the same right. |
| Finish cleanup, then settle | Finishing unarmed cleanup marks it complete once. The only remaining worker step is settlement. Settlement releases the right and publishes the frozen outcome exactly once. |

Attempting a claim while already holding a right returns `Invalid`. A read-only poll returns `Pending` for every admitted task until settlement. It then returns the published result. No task can hold a queue entry and a right together. A wake or claim in cleanup must never re-enter the body.

**Examples.** Cancel A before its first claim. On claim, perform cleanup, then publish `Cancelled`. In another run, X claims A, arms generation 1 and receives two matching ready wakes before committing park. Exactly one claim becomes possible. A cancellation request after this second claim may race a normal return. If the body takes the cancellation exit and cleanup parks on generation 2, another request and a delayed generation 1 wake leave it parked. Only a matching ready wake resumes cleanup.

**Formal deliverable.** Map each requirement to local, queue-wide, transition or temporal obligations. Supply the following evidence for the two tasks, two workers and two wait generations per task.

1. Check a finite TLA+ reference model with TLC. Check safety without fairness. For eventual settlement require weak fairness of dispatch of each continuously claimable task by an idle worker, of a valid next worker step for each held task, and of a matching ready delivery for each parked generation. Work and cleanup are bounded by the operations above. Allow stuttering. Show both normal and cancelled completions and replay a nonsettling cycle after dropping dispatch fairness.
2. Generate the same transition system deterministically from typed SPG contracts. Declare environment steps, fairness and temporal claims separately. Compare initial states, enabled actions, successor observations and traces with the reference. Reject unsupported effects. Challenge the projection with a changed guard or omitted wake. Save independent counterexamples for double claim, lost wake, early publication and duplicate settlement.
3. Check concrete operation bodies and map the native queue, rights, waits and publications to the model. Compare controlled traces. Justify hidden steps, including why they cannot mask a violation or prevent progress. Distinguish finite-model results, trace agreement, conditional claims and proved correspondence. Report missing capabilities as `unsupported`.
4. Replay from a fresh checkout. Bind evidence to SPG, model, translator, checker, commands, configuration, target, runtime contracts and checked witnesses. Change a wait policy or fairness assumption and recheck affected results. Where supported, change a transitive runtime implementation under an unchanged direct version. Recheck concrete proofs even if the same model remains applicable.

**Contract obligations.** Preserve unrelated tasks and unique ownership. Track the request separately from its exit and the frozen outcome separately from publication. Account for each generation's pending wake and retirement. Every terminal publication follows one completed cleanup.

**Independent check.** Enumerate transitions against a separately reviewed reference and replay failing prefixes or cycles including fairness checks. Race claims and cancellation, signal between arm and park, park cleanup and send an obsolete wake. Check native traces at each visible handoff and reject a result published while cleanup waits. Reject stale evidence after a relevant change. A successful TLC run alone cannot satisfy a required source claim.
