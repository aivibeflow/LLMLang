# Task queue with cancellation

**Task ID:** `0012`  
**Title:** Coordinate task dispatch, cancellation, and settlement  
**Difficulty:** Advanced  
**Status:** Proposed task; no solution or proof claimed  
**Prerequisites:** Scoped tasks, synchronization, and state and function contracts  
**Related tasks:** [0011 — Atomic publication](0011-atomic-publication.md)

> This file specifies the problem. The [implementation plan](../plan-tla.md)
> describes one candidate verification route, not a requirement on the task API.

## 1. Purpose

Exercise a protocol whose safety depends on several operations and whose
progress depends on explicit scheduling and environment assumptions.

## 2. Problem Statement

Build a queue that accepts tasks, hands each execution interval to at most
one worker, and supports cancellation before or during execution. Allow
clients to observe a final result only after required cleanup. Preserve
these guarantees when dispatch, cancellation, wakeup, and completion race.

## 3. Behavior and Interface

### Inputs

A test harness supplies a finite script of operations and delivery events
on logical task identities: admit, take ready work, request cancellation,
commit a wait, deliver a wake for a wait identity, and report normal or
cancelled completion. An acquired execution right lets its holder report
the next disposition. A wait identity distinguishes a current wait from
an earlier wait on the same task.

### Outputs

The harness records admissions, successful claims and releases, cleanup
completion, and terminal observations. A terminal observation is either
`Completed(result)` or `Cancelled`. The harness can query readiness
without taking ownership of the result. No particular CLI or log encoding
is required.

### Errors and Edge Cases

Taking from an empty queue returns no work. Reject an unknown task or
invalid execution right without changing observable state. A duplicate
cancellation request has no additional effect; a stale wake is ignored.
A request that arrives after settlement does not change the result.
Cancellation is cooperative: requesting it does not itself settle a
running task. When completion races with cancellation, the result must
match one legal order allowed at the operation boundary, never both.

## 4. Requirements

- **R-0012-01:** A task can hold at most one queue entry or one execution
  right at a time, never both. A new claim requires a ready task.
- **R-0012-02:** A task reaches at most one terminal outcome. Required
  cleanup completes before that outcome becomes visible. A terminal task
  cannot be claimed or made ready again.
- **R-0012-03:** A wake for the active wait that races with the commit to
  waiting is not lost and does not create two queue entries. A duplicate
  signal for the same registration coalesces; a stale wake does not resume a
  newer wait.
- **R-0012-04:** Under declared progress assumptions, every admitted task
  in the scenario eventually becomes terminal. The test must distinguish
  that property from an unconditional promise that arbitrary task bodies,
  external events, or cleanup finish.
- **R-0012-05:** Lost wakeups, extra claims, and double settlement must be
  detectable by negative controls. Check the reported failing traces
  against the protocol before attributing them to a code defect.

## 5. Constraints and Non-Goals

### Constraints

Start with at least two task identities, two competing claimers driven
by a controlled harness, and a finite number of wait identities.
Claimers may be harness actors if the initial executor has one real
worker. Check safety without fairness assumptions; state the fairness,
task cooperation, event delivery, and cleanup assumptions used for
progress. Keep test order deterministic and avoid wall-clock sleeps.

### Non-Goals

No preemptive cancellation, latency guarantee, arbitrary external I/O,
or claim about an unbounded queue or every implementation architecture
is required. A finite state model is not a proof of the native code by
itself.

## 6. Acceptance Criteria

- [ ] Controlled scripts and a finite model check exclude outcomes forbidden
  by R-0012-01 through R-0012-03.
- [ ] The finite progress property holds under the declared assumptions,
  and a disabled-progress control produces a checked counterexample
  (R-0012-04).
- [ ] Deliberately broken variants give the expected counterexamples,
  and the source-to-model mapping identifies which concrete operations
  each reported step represents (R-0012-05).

## 7. Test Scenarios

| Test ID | Scenario | Input / Action | Expected result | Requirements |
| --- | --- | --- | --- | --- |
| T-0012-01 | Competing claims | Admit A, then race two take operations | One successful claim of A; no duplicate ready entry | R-0012-01 |
| T-0012-02 | Cancellation and completion | Request cancellation before or during a claim; race it with completion; then request it again | One legal terminal outcome after cleanup; no revival or change on retry | R-0012-01, R-0012-02 |
| T-0012-03 | Wake before park | Deliver the active wake twice before the wait commits; deliver an old wake after rearming | No lost wake or duplicate claim; old wake cannot resume the new wait | R-0012-01, R-0012-03 |
| T-0012-04 | Progress control | Use finite cooperative work and eventually delivered readiness; compare with dispatch progress disabled | Fair run satisfies eventual settlement; disabled-progress model exposes a nonsettling trace | R-0012-04 |
| T-0012-05 | Fault controls | Remove a guard protecting ownership, pending wake, or terminal publication in separate model variants | The matching safety property fails with a validated trace | R-0012-05 |

## 8. Concepts Exercised

Structure invariants, cross-object domain invariants, operation contracts,
linearization boundaries where an operation becomes observable, and
finite checking of safety and progress.

## 9. Completion Definition

Provide a candidate package under `draft/examples/0012-scheduler-cancellation/`
with a controlled native harness, the exact contracts and their requirement
links, reproducible model-checking inputs and counterexamples, and evidence
relating the model transitions to the implementation. Report missing
evidence and scope limits explicitly.

## 10. Implementation Notes

The [scheduler plan](../plan-threads.md#t08-implement-the-common-scheduler-and-local-executor)
owns the runtime protocol. The [TLA+ plan](../plan-tla.md) owns the
candidate verification pipeline and its acceptance gates.
