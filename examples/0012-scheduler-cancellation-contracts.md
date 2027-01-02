# Task queue with cancellation — synchronous contracts for example 0012

This proposed [TLA-01 specification](../plan-tla.md#tla-01-specify-boundaries-and-contracts)
maps the [queue requirements and scenarios](0012-scheduler-cancellation.md)
to observable changes in a scheduler. It uses the published decisions at
[revision eb3ab3c](https://github.com/aivibeflow/LLMLang/tree/eb3ab3caa3cc455c80ce2263afb010176f1537b3).
The names below describe abstract state. This document specifies obligations only. It introduces no language syntax
and reports no implementation, model checking result or proof.

A worker that receives a wake while it still owns a task must be able to
finish its interval without losing the wake. The queue cannot offer the
task to another worker until the first worker gives up its right. The same
constraint applies when the work left to do is cleanup.

## Requirement-to-rule map

| Requirement | Local task invariant | Scheduler domain invariant | Transition or evidence obligation | Temporal claim |
| --- | --- | --- | --- | --- |
| R-0012-01 | Exactly one dispatch state per admitted task | One entry for a runnable task, one live right for a running task, neither otherwise | Admit once. Claim exchanges the entry for a fresh right. Release consumes that right once. | Safety at every observation, independent of scheduling |
| R-0012-02 | One exit choice, immutable once made. Terminal implies cleanup complete. | A terminal task has no entry, right or registration. Its completion is ready. | Request records intent. Exit selects the outcome. Settle publishes it once after cleanup. | Safety even if cleanup never finishes |
| R-0012-03 | At most one active wait. A pending wake belongs to that wait alone. | A registration identifies its task and wait generation. Only a parked task can be queued directly by a wake. | Arm before release. A matching wake either sets pending or retires the parked wait and queues once. | No lost notification at park. Event delivery needs a separate assumption. |
| R-0012-04 | Body and cleanup are distinct phases | Each eligible task needs its own dispatch opportunity | Account for each wait, resumption and outstanding cleanup obligation | Each admitted task eventually settles under the assumptions below |
| R-0012-05 | Preserve wait, interval and outcome identities in observations | Relate every claim and release to its queue change and holder | Challenge ownership, wake retention and settlement separately. Validate the first forbidden step against the rules below. | Check finite safety violations separately from a nonsettling cycle |

## Task state and scheduler domain

Follow [ADR-053 on execution rights and terminal publication](../draft/adr/053-threads-coroutines-and-local-storage.md#wakeup-cancellation-and-terminal-publication).
Keep the task identity and owning scope stable from admission through
settlement. Reuse of storage must never make an old right or wait valid
again. Distinguish the phase (body or cleanup) from the dispatch state.

| Dispatch state | Ready queue entries | Live worker rights | Wait registration |
| --- | --- | --- | --- |
| Runnable | One | None | None |
| Running | None | One for the current holder and interval | None, or one armed wait with a pending bit |
| Waiting | None | None | One committed wait with no pending wake |
| Terminal | None | None | None |

These counts apply in both phases before terminal publication. The scheduler
retains responsibility for a waiting task even though no worker may execute
it. Every entry, right and registration must point back to an admitted task
in the matching state. A worker may exercise a right only during its own
interval. A new claim of the same task by the same worker still needs a
new interval identity.

The cancellation request can only become set. A body has no selected
outcome. Cleanup retains exactly one private choice of `Completed(result)`
or `Cancelled`. The terminal observation records that choice even if the unique result is later taken.
No observer can obtain it during cleanup. Observing terminal readiness
acquires the publication without taking the result or granting a right
to execute the task. Queue eligibility and completion readiness are distinct.

## Synchronous operations and observation points

Each row gives one logical instant between invocation and response. A
concurrent observer must see a legal order of these changes that preserves
the order of nonoverlapping calls. A wait spans several operations. No
operation here holds a synchronous call open across suspension.

| Operation and guard | Change visible at the observation point |
| --- | --- |
| Admit a fresh task into its scope | Publish the task in the body phase and its sole runnable entry together. Start with no request, wait, right or result. Reject repeat admission of that identity. |
| Claim ready work | At selection, remove one eligible entry and install the running right for the claimant together. Resume the recorded phase. An empty queue returns no work at the empty observation. |
| Request cancellation of a live task | Record the first request. For a cancellable armed wait set pending. For a cancellable committed wait retire it and queue the task once. Otherwise preserve the current dispatch state. Repeated requests and requests after settlement have no effect. |
| Arm a wait with the current running right and no active wait | Install fresh interest identified by task and generation while retaining the right. Recheck the condition and applicable cancellation under the registration protocol. If already actionable, set pending so the park decision cannot sleep. |
| Wake a known task with a wait identity | Compare against the active generation at delivery. For an armed match set pending, coalescing repeats. For a waiting match retire the registration and enqueue once. Ignore a retired or mismatched identity. |
| Commit park with the current right and matching armed wait | At release, test pending and recheck readiness and applicable cancellation. If any requires attention, retire the wait and become runnable once. Otherwise commit the registration and become waiting. Both paths consume the right in the same change. |
| Leave the body with the current right | At normal return or a taken cancellation exit, retire any body wait, select the corresponding private outcome and enter cleanup. Retain the right for cleanup until release or settlement. Never dispatch the body again. |
| Complete required cleanup | With the cleanup right and no active wait, record completion once, only after all required actions and tracked invocations have settled. Keep the outcome private. Cleanup may use the same arm, park, wake and claim rules before completion. |
| Settle with the current cleanup right, no active wait and cleanup complete | Consume the right, enter terminal state and publish the selected outcome and completion readiness together. No subsequent operation can publish a second outcome, even an equal one. |

If the holder continues without parking, it must retire the matching
armed interest when it handles the condition or abandons that wait. It
keeps its right and clears that generation’s pending bit. Retiring a wait
does not consume a result. A new wait must register and recheck afresh.

Only the current holder can report an interval disposition or finish
cleanup. A cooperative yield with no armed wait replaces the right with one
runnable entry in the same phase. After cleanup completes only settlement may end that interval. Reject
unknown task references other than
fresh admission, invalid rights, incorrect phases and invalid park attempts
without changing observable state. A stale wake for a known task is a
successful no-op. Preserve all unrelated task records, wait identities,
rights, outcomes and the relative order of unrelated queue entries.
These rules impose no first-in-first-out selection policy.

### Races at the boundaries

- **Two claims.** The first exchange removes the opportunity. The second
  claimant may get another task or no work. A later claim of the first
  task requires an intervening release that made it runnable again.
- **Wake and park.** If delivery wins, the running holder keeps its right
  and the pending bit prevents sleep. If park wins, delivery finds the
  committed registration. Both orders leave one opportunity to recheck.
  A notification alone gives no result. If the condition is still false,
  arm a fresh generation and recheck before sleeping. An old signal cannot
  satisfy this new wait.
- **Cancellation and return.** A request before claim leaves the task
  available for cooperative handling. A running task can return normally
  after a request if it has taken no cancellation exit. Once it takes that
  exit only cancelled settlement is legal. A later request during cleanup
  cannot replace the choice or interrupt mandatory settlement.
- **Cancellation and wake.** At a cancellable wait, observed waiter
  cancellation takes precedence over simultaneous readiness. The resumed
  caller observes wait cancellation without cancelling the awaited task.
  A wake and a request cannot create two entries. Mandatory cleanup waits
  still need their actual completion condition.

## Progress requires per-task assumptions

For each admitted task separately, require eventual dispatch whenever it
remains runnable, including during cleanup. Every dispatched interval must
advance to a disposition in finite work. Require a finite amount of remaining
body work across intervals, including cooperative handling at the declared
checkpoints. Exclude endless yielding or repeated rearming without progress.
For each blocking wait, assume eventual applicable cancellation or a
condition that becomes observable with its matching delivery and recheck.
For mandatory waits require actual completion. Require finite cleanup and
eventual settlement of every dependency it awaits, followed by publication.

Under these assumptions the intended claim is eventual terminal observation
availability for every admitted task. Both ordinary and cancelled executions
must remain possible. Global activity alone can leave one runnable task
unselected forever. No safety rule relies on fairness, and no latency bound
or language-wide fairness follows.

## Scenario and negative-control obligations

Use the example's finite scripts with at least two task identities, two
competing claimers and enough generations to deliver an old wake after
rearming. Order steps by controlled events rather than elapsed time.

| Scenario | Required observation for later validation |
| --- | --- |
| T-0012-01 | Race both claimers for one entry. Observe exactly one successful exchange for that opportunity and unchanged unrelated ownership. |
| T-0012-02 | Request before claim, during execution and after settlement. Include both a normal return after request and a taken cancellation exit. Observe cleanup before the sole publication and no revival on retry. |
| T-0012-03 | Deliver twice before park, then reverse the park and delivery order. After rearming deliver a stale signal. Check one resumption opportunity for the matching wake and none for the stale one. |
| T-0012-04 | Compare eventual settlement with a run that removes per-task dispatch progress. Keep a task runnable while other steps or idle observations repeat. Exhibit a repeatable nonterminal cycle with the other assumptions intact. |
| T-0012-05 | Separately retain an entry across claim, discard a pending wake at park, and allow a second terminal publication. Require a second live right or illegal entry, an unwarranted sleep, and a second publication respectively. |

For each failing trace reconstruct the initial state, task and scope,
claimant and interval, wait generation, request, cleanup and publication
events. Replay the prefix against the guards and compare the before and
after observations at the first violation. Count publication events even
if the final stored value is unchanged. For progress validate the loop
and identify the missing assumption. A timeout alone establishes neither
a cycle nor a code defect.

## What the contracts can establish

[ADR-054](../draft/adr/054-structure-operations-and-object-behavior.md#invariants-operation-effects-and-publication)
supplies the synchronous structure and domain boundaries. Local field
constraints belong to the task. Queue membership, ownership and registration
consistency require a domain covering all affected objects. Operation
contracts relate the old and published states and preserve unrelated
objects. Restore applicable invariants before any earlier exposure and on
error returns. A private sequence of field writes alone cannot establish
indivisible publication to competing workers.

A concrete implementation must justify synchronization, including release
publication and acquire handoff under [ADR-052](../draft/adr/052-ownership-and-memory-model.md).
A task predicate alone cannot express scheduler-wide uniqueness, a history
of repeated equal publications, or eventual dispatch. A concrete binding
still needs a representation for identities, event observations and the
mapping from implementation steps to these boundaries. No coroutine
extension to structure contracts is assumed.

[ADR-018](../draft/adr/018-formal-verification-backends.md) and
[ADR-082](../draft/adr/018-formal-verification-backends.md#native-verification-ir-and-condition-generation) leave temporal
checking as a separate candidate route. The finite model, controls, trace
validation and native correspondence remain later obligations under the
[verification plan](../plan-tla.md). This specification leaves the example's
implementation and proof acceptance criteria open.
