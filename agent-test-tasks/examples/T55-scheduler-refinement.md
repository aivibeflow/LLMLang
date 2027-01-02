# T55. Scheduler refinement

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** Refine the LLMLang 0012 scheduler contract into a concrete executor with split wait registration, execution rights and observable cleanup. A deterministic harness drives two tasks A and B and two claimers U and V.

**Additional minimum capability.** Typed scheduler transitions, execution epochs, controlled races, per-task trace projection and a checked relation between concrete and abstract states.

## Inputs and inherited rules

Admit each task exactly once initially. A ready set contains both tasks. Each task has two successive wait IDs 1 and 2, then returns its own name. Each claim grants a fresh right (task, claim number, worker). Numbers start at 1 per task. Each worker may hold one right at most. Take any ready task on a free worker or return no work if none is ready. A claim removes the entry. A take by a busy worker returns no work and changes nothing, even when a task is ready. A claim request can select any named ready task. Only the exact current right can register a wait, commit it or report completion. Reject invalid rights without state change. Check every task's phase, ready membership, right, registration, pending signal, cancellation, cleanup and visible outcome at each step.

## Assignment

**Change.** Implement the following atomic steps. Keep the concrete registration and wait commit separate, with a harness yield between them.

- A running task registers its next wait while retaining the right. A wake for that registration latches one pending signal. On commit release the right. If signalled, return to ready once, otherwise park. A wake for the parked wait returns the task to ready. Either route consumes the wait. Ignore stale, future and duplicate wakes. The next claim advances to the next wait or to normal completion after wait 2.
- Cancellation of ready or parked work removes its entry or wait and starts cleanup for `Cancelled`. For a task holding a right, record the request only. Its next cooperative disposition, including registration, commit or return, releases the right, discards pending work and starts cancelled cleanup. A return after two waits with no prior cancellation releases the right and starts cleanup for `Completed(name)`. The first cleanup decision wins. Later cancellation and wake attempts have no effect.
- Cleanup finishes once in a separate step. Publish the decided result once in a subsequent step. Until publication a poll returns `Pending`. No cleanup or terminal state can be claimed or requeued.

```mermaid
flowchart TD
    R["Ready"] -->|Claim| H["Running"]
    H -->|Register| W["Right and wait"]
    W -->|Commit with signal| R
    W -->|Commit without signal| P["Parked"]
    P -->|Wake| R
    H -->|Return or observe cancel| C["Cleanup"]
    W -->|Observe cancel| C
    P -->|Cancel| C
    R -->|Cancel| C
    C -->|Finish| F["Cleaned"]
    F -->|Publish| T["Terminal"]
```

A signal before commit changes only the pending bit. Cancellation of a right holder leaves that worker responsible until its next disposition.

**Examples.** U claims A and registers wait 1. Two matching wakes followed by commit produce one entry. V reclaims A, registers wait 2 and parks. A delayed wake for wait 1 has no effect. Cancellation now starts cleanup. Both before and just after cleanup finishes the poll is `Pending`. Publication makes it `Cancelled`.

**Formal deliverable.** Prove the local transitions and their observation-preserving refinement in Lean, kernel-checked against the exact typed SPG bodies and contracts. In TLA+ define both the split protocol and an abstract 0012 task machine with an atomic release of the right and wait disposition. The abstract machine can record the registration and precommit wake privately. Its interface exposes claims, wake effects, releases, cleanup and polls. Map every concrete step to an allowed abstract action or observation-preserving stutter. Include the pending signal and claim epoch in the relation. Check continuations from two states with identical polls, ready sets and ownership but different pending bits. They must have different commit successors. Explain how enabled actions and progress survive hidden steps. In TLC cover both tasks and workers, both wait IDs and claim numbers 1–3, including stale rights. Check safety without fairness. For eventual settlement require weak fairness per task of a successful claim by any free worker, each cooperative disposition, matching wake while parked, cleanup finish and publication. Cancellation is optional. Remove dispatch fairness to exhibit starvation. Independently replay the pinned proofs, model runs, implementation traces and mutants for lost wakes, duplicate claims and early publication. Distinguish unsupported evidence and unfinished correspondence from success.

Provide exact SPG and contract identities, Lean sources and axiom report, TLA+ module and TLC configurations, tool versions, replay commands and checked traces. Record assumptions and the scope of each result separately. A finite TLC result covers only the declared bounds.

**Contract obligations.** Enforce one queue entry or execution right at most per task, exclusive worker ownership, at-most-once wait consumption, one cleanup and a single terminal observation. Preserve action order and valid polling behavior under the refinement map.

**Independent check.** Replay each trace through a separate 0012 monitor. Challenge epoch reuse by the same worker, cancellation between registration and commit, and a progress counterexample with a legal loop. Reject a map that erases a poll, a stale claim or an enabled cleanup obligation.
