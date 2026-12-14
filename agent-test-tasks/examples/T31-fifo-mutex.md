# T31. FIFO mutex

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** An independent shared mutex fixture with a controlled caller for each client and a read-only event recorder.

**Additional minimum capability.** Atomic queue and owner updates, generation-specific ownership, typed protocol contracts and finite temporal verification.

## Inputs and inherited rules

Clients A, B and C each have up to two successful requests. Initially the mutex is free, the queue is empty and each client's request count is zero. Observe the queue, owner token or absence, counts and replies after each atomic operation. Calls may overlap. Each history must agree with one ordering of the calls that respects the order of nonoverlapping calls. Any client can pause between calls.

## Assignment

**Change.** Implement the following operations. Failed calls leave all state unchanged.

- `request(c)` returns `Busy` if c is queued or owns the mutex, then `Exhausted` if c has already made two successful requests. Otherwise increment c's count, append token (c,count) and return that token.
- `claim(c)` returns `Wait` unless the mutex is free and c is at the head. On success remove that token, install it as owner and return it.
- `release(c,token)` accepts only the current owner token presented by its own client. Return `Released` and clear the owner on success, otherwise return `Denied`. A token argument can name any client and either round.

**Examples.** A and B request in that order. B's claim returns `Wait` even before A claims. After A claims and releases (A,1), A's second request goes behind B. A stale release of (A,1) cannot release (A,2).

**Formal deliverable.** Generate a TLA+ model deterministically from the typed SPG contracts. Compare enabled actions and observable successors with an independent reference over all three clients and two rounds. Use TLC to check safety without fairness. Then check that every issued token is eventually claimed and released under weak fairness of each client's successful claim and valid release whenever continuously enabled. Requests are optional. Replay a queue bypass and a counterexample loop after removing release fairness. Save the model, configuration, commands, versions and witnesses. Separate finite results from native traces and source correspondence proofs. Report unsupported steps explicitly.

**Contract obligations.** At most one owner exists. Outstanding tokens appear exactly once in the queue or as owner. Claims preserve request order. No client can act on another client's token or an obsolete generation.

**Independent check.** Reconstruct the FIFO order from accepted requests and recorded releases. Race claims, replay releases across rounds and inspect each visible handoff. Reject a model that admits a later waiter first or an execution that grants the same token twice. Check that the progress counterexample obeys all retained fairness clauses.
