# ADR-065 — Track affine resource authority in contracts

- **Status** — Accepted on 2026-12-08. The general checker is open.
- **Date** — 2026-12-02
- **Scope** — Ownership capabilities, operation outcomes, and verification of resource cleanup
- **Related decisions** — [Structure contracts](026-structure-contracts-and-invariant-verification.md) · [Ownership and memory](052-ownership-and-memory-model.md) · [Structure cleanup](054-structure-operations-and-object-behavior.md#automatic-cleanup) · [Synchronous file I/O](060-stdlib-io-sync-files.md)

## Context

A file descriptor number can be observed, copied, and reused by the kernel. A predicate over the number cannot establish the authority to close that instance of the resource. Operation failures can also produce different ownership outcomes. Some release operations consume the resource on an error, and others return a live owner for recovery. [Cleanup failure and ownership transfer](../../research/language-design/RT-04/RESEARCH-SCENARIO-39-CLEANUP-FAILURE-AND-OWNERSHIP-TRANSFER.md) · [Ownership in matched results](../../research/language-design/RT-04/RESEARCH-SCENARIO-119-OWNED-RESULT-MATCHING.md)

## Decision

A capability is a checker-tracked fact identified by a resource kind and a fresh acquisition identity. The profile relates that identity to the native handle. A structure can hold the authority in its live state. Reading the handle yields ordinary data. Moving the structure transfers the authority and its cleanup obligation. A borrow lends only the operations allowed by the contract, for the borrow lifetime. While a conflicting loan is active, the owner cannot release or replace the resource.

Only an admitted acquisition boundary can issue a fresh capability, on the declared result branch. A contract for an ordinary function can receive existing authority, lend it, transfer it into a result or a structure, or consume it through an admitted release boundary. Construction and writes through aliases must preserve the relationship between the owner, the capability and the native handle. Joining control flow must preserve the ownership disposition of each reachable branch. A path that still owns a live resource must transfer it or discharge it through an applicable release before it exits under a cleanup guarantee.

Declare the disposition per result branch. A consuming outcome carries no live authority. A retaining outcome must return the owner or leave it at an explicitly designated owned location. An unknown outcome quarantines that acquisition identity: no borrow,
use, release, or recovery of ownership is valid before an admitted,
profile-defined reconciliation resolves its disposition. Inspecting
the numeric handle alone does not establish that it still denotes
the same acquisition. A profile without such a protocol cannot offer
an unknown outcome as a usable recovery branch. Implicit cleanup follows the same contract rules and must discharge the authority on the paths where cleanup is guaranteed. A release operation that may require caller recovery needs an explicit result channel for that recovery.

```mermaid
stateDiagram-v2
    [*] --> Live: admitted acquisition succeeds
    Live --> Live: move owner or lend access
    Live --> Empty: admitted release consumes authority
    Live --> Live: release retains authority
    Live --> Reconcile: release reports unknown disposition
    Reconcile --> Live: reconciliation confirms retention
    Reconcile --> Empty: reconciliation confirms consumption
```

The diagram tracks one acquisition identity. The retaining and unknown branches apply only to profiles that declare those outcomes. Linux file descriptor close consumes authority on either returned outcome, so that profile follows the transition to `Empty`.

## Linux application descriptor ownership (D)

On 2026-12-26 at 19:43:49 MSK the owner accepted the ownership model
(D only) in the [review proposal](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/reports/proposal-059-linux-application-roles.md)
at `fd0f47ac90991fc339db5b570c57fe9698af79f7`. This amendment covers
the Linux x86-64 pipe and loopback examples. It adds only three possible
issuers, conditional on independently established successful acquisition.
A failed call issues nothing, even if output bytes changed. An uncertain
or malformed result cannot establish a usable owner.

Each owner denotes one fresh acquisition in one exact descriptor table
and slot instance. A successful pipe2 issues two distinct owners ordered
reader then writer. Socket issues one fresh owner. Accept issues one
new connected owner distinct from the borrowed listener and live client.
It consumes neither. Zero is a possible descriptor. Copying a number,
including a recycled one, grants no authority. Moving the protected
owner carries its identity, restrictions and outstanding cleanup.

Exclude competing close, duplication, replacement, flag changes, I/O and
exec for the protected slot. A loan authorizes one named operation and
must end before conflicting use. Lend the reader to poll or read and the
writer to write. Lend a socket for bind then listen or for connect,
the listener for getsockname or accept, and connected endpoints for
the appropriate transfer. These calls do not consume the owners.
An error invalidating protocol state leaves only cleanup rights. Check
each reachable disposition at joins. No path may recover lost rights.

The selected Linux close consumes exactly once on either ordinary
result. Never retry even on error. Record failure and attempt remaining
cleanup. Unknown disposition quarantines the acquisition without reuse
or inferred release. This profile gives no reconciliation procedure.
D grants no corresponding kernel fact, output or loan over foreign
storage, process transition, dup or dup3 replacement, durability or
progress guarantee. The independent correspondence, memory and process
decisions remain open.

## Implementation boundary and validation

The current `linux_file_descriptor` profile uses protected, move-only structure storage and compiler-checked acquisition and release forms tied to recorded Linux syscalls. On Linux x86-64, the checked acquisition forms cover `openat` and `fcntl(F_DUPFD_CLOEXEC)` on descriptor 0, 1, or 2 with a minimum descriptor of 3. The compiler checks release on the automatic cleanup path, prevents external fabrication and field replacement, and permits reading the numeric handle through a borrow. [Implemented profile](054-structure-operations-and-object-behavior.md#automatic-cleanup) · [Ownership integration tests](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/build/server/tests/resource_ownership_target.py)

The compiler resolves the protected slot and associated cleanup from the exact resource declaration. The declaring package supplies the binding for the target. A caller can retain the nominal declaration and import the selected layout and cleanup requirement. Conflicting local layout metadata is rejected. The [descriptor integration test](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/build/server/tests/unified_descriptor_owner.py) uses a different package, owner, slot, field order and cleanup method. It checks the published selection, fresh import, generated visibility, move-only representation and both optimization levels.

The [affine checker](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/src/server/native_resource/affine.rs) tracks a fresh acquisition independently of its numeric handle. A consuming result discharges its obligation. Retention preserves that same identity at the designated binding. Unknown disposition leaves a quarantined obligation that cannot be moved, borrowed or silently dropped. Linux close has only consuming ordinary results. The [acquisition path checker](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/src/server/native_resource/affine/acquisition.rs) replays admitted loans, transfers and implicit cleanup for both open and standard-stream duplication. Source and lowering checks still establish the reachable paths and exact syscall providers. No new on-disk contract language is implied.

General inference of these effects for arbitrary control flow, alias analysis and a persistent encoding of additional profile contracts remain open. This ADR introduces no persistent schema. Before selecting an encoding, validate that the checker rejects duplicate authority even after handle-number reuse, rejects mutation through aliases that would break authority, closes on errors after acquisition, and distinguishes consuming errors from retaining errors. The verifier must identify the exact admitted native contract assumptions and report unsupported obligations where the model is incomplete.
