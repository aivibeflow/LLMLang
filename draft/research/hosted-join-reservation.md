# Deferred cancellation of a hosted join reservation

**Status** — Non-normative design for the [libc cancellation follow-up](../../plan-libc.md#follow-up-compatibility-work).
Baseline `9bbd6a809cb6a029b7f008c8d509a33b270ed525`. The existing fixture
runs the generated join with host cancellation disabled. This proposal covers
only a deferred-cancelable host C caller of a future Linux x86-64 hosted boundary.

## Constraints

POSIX.1-2024 makes `pthread_join` a cancellation point. A canceled join
leaves its target joinable. A successful join returns zero and makes the target
result available. If the waited-for event becomes ready before a suspended
caller's cancellation request is acted on, POSIX leaves the choice between
cancellation and normal resumption with the request pending to the host.
The join rationale distinguishes cancellation at this call from successful
return. Later cancellation of the joiner cannot undo a successful join.
[POSIX.1-2024 pthread_join](https://pubs.opengroup.org/onlinepubs/9799919799/functions/pthread_join.html) ·
[POSIX.1-2024 §2.9.5.2](https://pubs.opengroup.org/onlinepubs/9799919799/functions/V2_chap02.html#tag_16_09_05_02)

ADR-052 ties acquire publication to observing terminal completion.
ADR-053 preserves POSIX semantics at the C join surface and separates readiness
from result-taking authority. ADR-065 requires one acquisition identity with
a disposition on each boundary outcome. The current registry removes the entry
before blocking. Then `wait_claimed` moves its sole `HostedThread` into Rust's
consuming join. Cancellation would require both a host owner that can be returned
and a way for the cancellation unwind to stay in host code.
[ADR-052](../adr/052-ownership-and-memory-model.md) ·
[ADR-053](../adr/053-threads-coroutines-and-local-storage.md) ·
[ADR-065](../adr/065-affine-resource-contracts.md) ·
[Registry](../src/server/native_pthread.rs) · [Host wait](../src/server/native_host_thread.rs)

## Candidate rule

Reserve under the existing registry mutex after checking caller authority and
self-join. Bind the reservation to the original token, acquisition, and a fresh
attempt identity. Keep the sole owner in the reserved record. Only the matching
attempt authorizes the host wait. Refuse competitors before host join and release
the mutex before waiting.

| Evidence for the attempt | Owner and output |
| --- | --- |
| Cancellation at the audited host wait, with its pre-consumption guarantee | Restore the same owner at the same token before outer C cleanup can observe the registry. Leave the caller's output untouched. |
| Host join returns zero | The host has consumed the target. Commit the exact reservation once and publish the scratch result if output was supplied. An outstanding request stays pending until a later eligible point. |
| Target readiness races cancellation | Follow the outcome the host actually reports. Request acknowledgment, readiness, and the joiner's eventual `PTHREAD_CANCELED` status carry insufficient evidence to choose a disposition. |
| Host effect cannot be established | Quarantine the acquisition with no usable join, detach, retry, or release authority. Only a provider with an explicit reconciliation contract could resolve it. This internal fault state blocks admission of the provider to a POSIX profile. |

```mermaid
stateDiagram-v2
    Registered --> Reserved: claim exact token and attempt
    Reserved --> Registered: audited cancellation before host consumption
    Reserved --> Consumed: host returns zero and commit publishes result
    Reserved --> Quarantined: provider cannot establish disposition
```

Settlement checks the exact attempt and updates the registry under the mutex.
A duplicate or stale settlement has no effect, including cleanup from a
rolled-back attempt after a second reservation. Treat other host errors as
retaining only where the pinned provider proves that the target was untouched.

For discussion, use a C entry stub with a call chain eligible for host unwind.
While cancellation is disabled, reserve and install a C cleanup handler. With
deferred cancellation enabled, use the audited host join as the sole cancellation
point, with private scratch output. The cleanup handler restores the exact
reservation while cancellation is disabled by POSIX. After a successful host
return, disable cancellation with no intervening cancellation point, then commit
and publish before restoring the original state and returning. This requires
a host owner interface with explicit retaining and consuming outcomes. A raw ID
from the current consuming Rust handle cannot supply these guarantees. Every
cancelable call chain must keep generated frames outside the host unwind.
[POSIX.1-2024 §2.9.5.3](https://pubs.opengroup.org/onlinepubs/9799919799/functions/V2_chap02.html#tag_16_09_05_03)

## Deterministic acceptance design

- **Cancellation before consumption.** Hold the target behind a condition
  predicate controlled by the test. Observe the exact reservation through a
  private hook, then cancel and join the waiter before releasing the target.
  Require one rollback, one outer cleanup, and untouched output. Release the
  target and require another authorized joiner to take its result via the
  original token after one target cleanup. Verify token exhaustion.
- **Success before delivery.** Release the target. Hold the waiter at a test gate
  after host success and after disabling cancellation, before publishing. Queue
  cancellation and release the gate. Require one commit, visible result and
  target cleanup, and refusal of another join before it reaches the host.
  An explicit C checkpoint after the join can cancel the waiter. Record the
  successful commit independently of `PTHREAD_CANCELED`.
- **Unknown and stale controls.** Inject an unknown disposition in the private
  registry model. Require the acquisition to stay accounted for and unavailable.
  After a separate retaining outcome and a second reservation, replay the first
  attempt's rollback and commit separately. Both must preserve the current
  reservation and its output. Use exact attempt identities and barriers, then
  run future native positive and negative cases with independent C at `O0`
  and `O3`.

Ratification is needed for the cancelable host-only entry, the pinned owning
wait and its unwind boundary, and the protected commit interval. The host
chooses the readiness race winner under this proposal. Identity checks, unique
claim and publication order apply existing ADR rules. The proposed path and
its acceptance cases remain unimplemented.
