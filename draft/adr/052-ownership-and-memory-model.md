# ADR-052 — Define ownership and the shared-memory model

- **Status** — Accepted
- **Accepted** — 2026-12-08
- **Date** — 2026-11-30
- **Scope** — Ownership, borrowing, thread transfer, shared mutation, atomic memory ordering, and compiler and verifier obligations
- **Related decisions** — [Native ABI](019-bidirectional-native-library-abi.md) · [Language versions](038-composite-language-version.md) · [Unified compilation and verification](037-scalar-contract-language.md#unified-compilation-and-verification) · [Primitive contracts](040-native-primitive-contracts.md) · [Threads and coroutines](053-threads-coroutines-and-local-storage.md)
- **Design sources** — [RT-04 ownership alternatives](../../research/language-design/RT-04/RT-04-TYPE-EFFECT-OWNERSHIP-AND-CAPABILITY-ALTERNATIVES.md) · [Concurrent mutable state](../../research/language-design/RT-04/RESEARCH-SCENARIO-61-CONCURRENT-MUTABLE-STATE-AND-MEMORY-MODEL.md) · [RT-13 lowering obligations](../../research/compiler-and-translation/RT-13/RESEARCH-SCENARIO-116-ATOMIC-BACKEND-LOWERING-OBLIGATIONS.md) · [Rust atomic module](https://doc.rust-lang.org/stable/std/sync/atomic/) · [C++20 reference text N4861](https://timsong-cpp.github.io/cppwp/n4861/atomics.order)

## Context

Threads and migrating coroutines need observable rules for memory access and publication. Safe LLMLang code should have Rust-style ownership and data-race freedom while still supporting shared-memory runtimes, foreign interfaces, and explicit weak atomics. A scheduler can interleave safe tasks at suspension points. Memory safety does not imply deterministic results, freedom from deadlocks, or application-level invariants.

The repository experiments separate global interleavings from per-object coherence. An acquire that sees a particular number can observe a different write from the intended release. The release relay and fence studies supply bounded witnesses for these distinctions. The backend study identifies separate target-width and optimization obligations. These studies validate discriminators rather than a complete memory model or a port of Rust's unsafe aliasing rules. [Store buffering](../../research/language-design/RT-04/RESEARCH-SCENARIO-113-STORE-BUFFERING-MEMORY-ORDERS.md) · [Release sequences](../../research/language-design/RT-04/RESEARCH-SCENARIO-114-RELEASE-SEQUENCES-AND-ACQUIRE-RELAY.md) · [Fences and SC](../../research/language-design/RT-04/RESEARCH-SCENARIO-115-FENCES-AND-SEQUENTIAL-CONSISTENCY.md) · [Coherence](../../research/language-design/RT-04/RESEARCH-SCENARIO-117-ATOMIC-WRITE-READ-COHERENCE.md) · [Execution witnesses](../../research/language-design/RT-04/RESEARCH-SCENARIO-118-ATOMIC-EXECUTION-RELATIONS.md) · [RMW and fences](../../research/language-design/RT-04/RT-04-RMW-RELEASE-SEQUENCES-AND-FENCES-2026-11-24.md) · [Target evidence](../../research/compiler-and-translation/RT-13/RT-13-ATOMIC-BYTE-WORD-LOWERING-2026-11-24.md)

## Decision

### Values, ownership, and access

- An owned value has one owner. A move transfers it and leaves the source unavailable until it is initialized again. A type explicitly eligible for copying may duplicate a value. Dropping a live owner, including on an ordinary error or cancellation exit, destroys it once. Explicit process abort falls outside the cleanup guarantee.
- A shared borrow permits reads and shared reborrows for its lifetime. An exclusive borrow permits reads and writes and excludes conflicting access to the same place while active. Reborrowing temporarily restricts use of the parent borrow. The checker may accept disjoint projections when it can establish disjointness. Shared borrows permit mutation of explicitly marked interior-mutable storage under that storage's permissions.
- The compiler tracks initialization, moves, destruction, and borrow lifetimes on all supported control-flow paths. Lifetimes may end at the last use when no destructor or retained reference extends them. A borrow cannot outlive the allocation, the permissions of its owner, or the borrowed lifetime of an enclosing scope. Ownership of a pointer value alone grants no access to its pointee.
- A raw pointer may describe a null, unaligned, expired, or otherwise invalid address. Dereference requires unsafe code and proof of provenance, lifetime, bounds, initialization where required, alignment, and access permissions for the actual operation. Pointer arithmetic or address equality supplies none of those facts. Foreign calls must declare ownership, valid ranges, aliasing, mutation, synchronization and any retention. An unsafe block records responsibility for these conditions. Violating them is undefined behavior.
- Interior-mutability primitives expose a cell whose contents can change behind a shared reference. An unsynchronized cell is confined unless the caller obtains exclusive access, for example by moving its owner. Shared mutation across threads uses a synchronized abstraction or atomics. Reference counting keeps an allocation alive and grants no independent right to mutate its contents. Volatile access is an external-observation operation and supplies no synchronization.

The first safe checking contract is defined by LLMLang. Use conservative alias and provenance assumptions for optimizer lowering when a stronger rule has no source justification. Compatibility with Rust implementation-specific unsafe pointer and reference rules is outside this decision.

### Linux x86-64 synchronous pipe2 and poll frames

On 2026-12-26 at 20:11:22 MSK the owner accepted only the following
kernel memory axioms for the 0006 profile. Record these premises as
`ASSUMED`. Require the caller to establish live, stable, initialized,
properly aligned, nonwrapping storage with allocation provenance,
sufficient extent and exclusive access for the complete operation.
It must establish descriptor applicability and the named borrow under
[ADR-065](065-affine-resource-contracts.md).

* For pipe2 the kernel may write only the passed contiguous pair of
  two I32 fields, eight bytes aligned to four. On success it supplies
  the ordered reader and writer outputs under D. A pointer loan for
  just the first element is insufficient. On errno discard all output
  meaning, including a partial copy. No resulting number may be closed.
* For poll the kernel reads the passed initialized pollfd of eight
  bytes aligned to four. The fd, events and revents fields start at
  offsets 0, 4 and 6 respectively. The kernel may write only revents,
  bytes [6,8). On errno discard output meaning.

Keep the exclusive loan through all internal restarts. Only the final
synchronous return releases it. Forbid a later explicit restart_syscall
using released storage. The caller must exclude such paths, including
through other code. Infer no preservation on error, offset isolation,
future readiness, successful read, progress or termination. This adds
no other memory or process permissions. Individual raw correspondence
remains subject to [ADR-059](059-linux-syscall-result-domains.md).

### Synchronous Linux read loans

For the synchronous Linux read of ADR-059, reborrow only the live
initialized exclusive suffix. Prove provenance, stable allocation and
extent, disjoint receiver, result and error storage, descriptor
applicability and exclusion of conflicting access through observation.
The parent access stays suspended during the call. The assumed kernel
release on normal return ends foreign access before matching the owned
outcome. End the call borrow on every returning branch before retry,
propagation or completion. This grants no access through arbitrary C
pointers, ownership transfer, descriptor acquisition or asynchronous loan.

For a **closed verified process** only, the absence of unverified
external agents sharing or mutating its file descriptor table or changing
relevant mode flags is an explicit **ASSUMED environment premise**.
The verifier must independently check the selected process entry and all
reachable code, including startup, cleanup, callbacks, other tasks and
foreign boundaries. Establish owned acquisition provenance, applicability,
exclusive stable storage and absence of conflicting internal operations
or escaping aliases from acquisition through disposal, including metadata,
failure paths and retry gaps. Record the premise with the exact selected
graph and execution context. Reject an unresolved context, an unchecked
shared table or a changed dependency without fresh checks. A library
binding or lexical borrow alone cannot establish this process scope.

### Transfer, sharing, pinning, and suspension

Use two compiler-recognized type properties. Syntax for declaring general user constraints is governed by the language's type-system work.

| Property | Meaning and derivation |
| --- | --- |
| `Send` | Ownership of the value may move to another OS thread, where it can be used and destroyed. A shared borrow is transferable if its referent is `Sync`, and an exclusive borrow is transferable if its referent is `Send`, subject to their lifetimes. |
| `Sync` | A shared borrow of the value may be used on multiple OS threads under its declared operations. In particular, a synchronized wrapper may expose `Sync` for a payload that is `Send` if it provides exclusive synchronized access and never exposes an unrestricted shared payload reference. |

Derive these properties structurally for ordinary aggregates and captures. Thread tokens, TLS borrows, thread-affine resources, and raw pointers do not acquire either property by structural inference. A trusted unsafe declaration on an abstraction may justify transfer or sharing by proving its invariants, including drop and foreign behavior. An unchecked assertion in application code cannot turn an invalid reference into a valid one.

Unscoped thread transfer requires owned captures or references that outlive the thread independently. A structured scope may borrow parent values if all children settle before the borrow ends. Task migration checks the queued initial state, the live state and pending destructor obligations at each possible park, and anything carried by an unpublished result. Moving a task's scheduling ownership need not move its storage. A pinned allocation keeps its address, for example when a frame contains references to its own fields. Pinning and thread affinity are separate properties. A borrow may cross a suspension when its lifetime and permissions remain valid during the pause. A thread-local borrow may cross a pause on its owner only when its API promises validity across that pause. TLS/FLS accessors can enforce a shorter lifetime.

### Executions and data races

An execution records accesses, allocation lifetimes, synchronization operations, and source-observable boundary events. The unit of conflict is overlapping storage. Reads do not conflict with reads. A write, initialization, destruction, reuse, or lifetime-ending operation conflicts with overlapping access as applicable. For two distinct conflicting accesses, a data race exists if at least one is non-atomic and neither happens before the other. Data races are undefined behavior. Data-race freedom also requires ordinary lifetime and aliasing rules. A compiler may reject a program conservatively if the safe subset cannot establish them.

Atomic objects are independently initialized, naturally aligned, typed locations. Concurrent overlapping atomic views of different widths or distinct atomic object identities are invalid. Exclusive ordinary access to the underlying bytes is available only through an explicit exclusive phase with no live competing access, as with initializing before publication or reclaiming after `WaitFor(<future>)` observes the worker's completion. Atomic views can be created over foreign storage only under an explicitly supported same-object, same-width, alignment, lifetime, and cross-language synchronization contract. Byte overlap, bit padding, or a stable address alone establishes no such contract.

Derive `happens-before` (`hb`) as the transitive closure of `sequenced-before` (`sb`), including logical execution order through a task's suspension and resumption, and `synchronizes-with` (`sw`). Establish initialization before use through these relations. Reject cyclic `hb`. A non-atomic read of a live location with no race obtains the last visible ordered write for each accessed byte, subject to validity of the typed value. A scheduler or OS making another task runnable, by itself, supplies no user-memory publication. A message receive, lock acquisition, or a `WaitFor(<future>)` that observes terminal completion carries the publication defined by that operation.

| Synchronization boundary | Required publication |
| --- | --- |
| Thread start or task submission | Operations before successful handoff happen before the entry starts. |
| Task resumption on another worker | The previous execution interval publishes state to the acquiring worker before it runs the continuation. |
| Thread or task completion | Terminal publication follows required cleanup. `WaitFor(<future>)` on the thread's or task's completion future acquires that publication when it observes a terminal outcome, as does any operation whose contract observes that same publication. A timeout while the result is pending does not acquire it. |
| Mutex or channel | Unlock publishes to a later successful lock of that mutex. Sending publishes to the receive of that message. A wake notification alone establishes neither ownership nor readiness. |

`WaitFor(<future>)` is the notation used here for waiting on a thread or task's completion future. The memory guarantee is tied to observing terminal completion, even if the outcome is an error or cancellation. The notation does not select a canonical source spelling, change how a result is claimed, or rename foreign interfaces such as `pthread_join`.

### Atomic operations and ordering

The atomic surface has `Atomic<T>` for the supported fixed-width integer types and `Bool`. The initial x86-64 target supports naturally aligned 8-, 16-, 32-, and 64-bit integer atomics and byte-sized Boolean atomics. Integer RMW arithmetic wraps at its declared width. Target support is checked at build time. Unsupported widths produce a target diagnostic. A library can offer a separately named lock-backed cell with its own progress contract. Pointer atomics, cross-process sharing, device memory, and interrupt-specific guarantees require a separate contract.

Use explicit order names. Compare exchange returns the observed value and success indication. A weak comparison may fail spuriously and a failed comparison is a load with the failure order. A successful comparison is one read-modify-write (RMW). A failure order cannot add ordering beyond the read part of the success order.

| Operation | Accepted orderings |
| --- | --- |
| Load | `Relaxed`, `Acquire`, `SeqCst` |
| Store | `Relaxed`, `Release`, `SeqCst` |
| Exchange, fetch operations, successful compare exchange | `Relaxed`, `Acquire`, `Release`, `AcqRel`, `SeqCst` |
| Failed compare exchange | `Relaxed` for any success order, `Acquire` for success `Acquire`, `AcqRel`, or `SeqCst`, and `SeqCst` for success `SeqCst` |
| Fence | `Acquire`, `Release`, `AcqRel`, `SeqCst` |

`Relaxed` guarantees atomicity and object coherence. `Acquire` applies to a read, `Release` to a write, and `AcqRel` combines them for RMWs and fences. A `SeqCst` read or write has the corresponding acquire or release behavior. A `SeqCst` RMW or fence has both. The restricted surface has no consume ordering. Compile-time invalid combinations are diagnostics. A library operation accepting a dynamic ordering must validate it before executing or expose a type that represents only legal combinations.

### Atomic execution rules

1. Each atomic object has a total modification order (`mo`) starting with initialization. Each atomic read obtains its value from one specific modification of that object (`rf`, read-from). A successful RMW reads the immediate `mo` predecessor of its own write. A failed comparison contributes only a read.
2. Enforce all four coherence constraints for events on one object. If a write happens before a write, their order agrees with `mo`. If a write happens before a read, the read observes that write or a later one. If a read happens before a write, the read's source strictly precedes that write. If a read happens before a read, the second source is the same or later in `mo`. Apply read and write constraints to the relevant components of an RMW.
3. A release sequence consists of a release modification followed by contiguous RMW modifications in `mo`. A plain store ends the preceding sequence even if the releasing thread makes it or it writes the same value. An acquire that reads the head or a sequence member synchronizes with the head. Equal flag values never substitute for the identity of the observed write.
4. A release fence can publish through a later sequenced atomic modification `X`. An acquire that reads `X` or an RMW in the sequence `X` would head if it were release acquires that fence. A release modification can publish to an acquire fence sequenced after an atomic read of that modification or its release sequence. A release fence and acquire fence synchronize when these respective modification and observation witnesses link them. These are the N4861 fence relations. A fence requires the specified atomic witness. [Fence reference](https://timsong-cpp.github.io/cppwp/n4861/atomics.fences)
5. There is one total order `S` of all `SeqCst` operations and fences. It respects strongly happens-before, defined by program sequencing, direct synchronization between SC atomic operations, program sequencing on both sides of an `hb` edge, and transitive closure. For atomic operations `A` and `B` on the same object with `A` coherence-ordered before `B`, require `A < B` in `S` if both are SC. A preceding SC fence that happens before `A` can replace `A` in this constraint. A following SC fence that `B` happens before can replace `B`. Apply each eligible combination. Coherence-ordered before is the transitive closure of write-to-read via `rf`, write-to-write via `mo`, and read-to-later-write where the later write follows the read's source in `mo` and is a distinct operation. Mixed-order code does not get a global interleaving guarantee from `S`. [SC reference](https://timsong-cpp.github.io/cppwp/n4861/atomics.order)
6. Reject self-justifying data and control speculation. For this edition, a cycle consisting of read-from edges and semantic dependencies from a read to a write's existence, selected location, or stored value is excluded. An independently justified constant store can still take part in permitted weak outcomes. This conservative execution constraint is part of LLMLang's contract. Backend candidates must justify it for the supported program fragment rather than infer it from a hardware test.

For ordinary data publication, a release/acquire path justifies unsynchronized payload access only after it establishes `hb`. Negative litmus tests that are meant to observe stale payloads use an atomic payload. The corresponding unsynchronized non-atomic access is a race, so it has no defined expected stale result.

### Compiler, contracts, and verification

Lower against the selected language edition, target atomic-width support, and verified backend mapping. The Rust backend can use its matching atomic operations. An LLVM backend candidate maps `Relaxed` to `monotonic` and other orders to their corresponding atomic or fence orderings. This mapping requires target and optimization evidence, including read and write widths, failure orders, and synchronization. A stronger target implementation may suppress permitted outcomes without promising the stronger behavior for portable programs. Optimizations cannot introduce source-forbidden observations, reorder observable boundary effects illegally, invent invalid accesses, or use LLMLang borrow guarantees outside their proven scope.

Ownership and callable effects are checked during normal authoring and build validation. Concurrent contracts distinguish the affected regions, synchronization operations, and required publications. A proof of sequential arithmetic does not prove a concurrent contract. Proof evidence names the model edition, primitive identities, and assumptions. Required proofs without a matching supported model follow the existing unsupported-proof publication rule. Memory acquisition and target atomics enter the language through explicit, typed runtime primitives and registered trust boundaries where applicable.

Version the ownership, effect, and memory semantics through the existing language components. This decision defines no SPG table or deployment profile in package source. Version any new canonical annotations with the language component that parses them. Use the ordinary target selection mechanism for machine capabilities.

## Implementation status

Acceptance fixes the source semantics; it does not certify conformance of every backend, runtime, or verifier path. The current Linux x86-64 implementation exercises a bounded atomic model and selected hosted synchronization and handoff paths. The current verifier and fixtures do not establish preservation for general optimized programs or all memory and lifetime transitions. General live-state and destructor-obligation analysis across suspension, synchronization proof coverage, and the typed lifecycle of independent native workers remain implementation work. An unsupported required proof continues to block publication. [Threads implementation plan](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/plan-threads.md) · [Current server verification profile](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/build/server/README.md#bounded-source-memory-model)

## Alternatives and consequences

Rust-style transfer and alias control lets most programs use locks, messages and tasks safely. Explicit atomics are available for runtimes and specialized algorithms at the cost of a more complex proof surface. An exclusively sequentially consistent model would simplify reasoning but remove control needed by low-level algorithms. A lock fallback hidden inside a native atomic would change progress and reentrancy. A garbage collector would address allocation reclamation while leaving data races, synchronization, and resource protocols unresolved.

## Acceptance examples

All examples are acceptance specifications. Store LLMLang bodies in normal SPG packages and use independent model fixtures for axioms and outcome sets.

| Example | Observable success criterion |
| --- | --- |
| Ownership and scopes | Move an owned buffer to a worker that returns it on completion. `WaitFor(<future>)` observes completion, and the caller sees the worker's update when it takes the returned buffer. Use after move, overlapping exclusive borrows, an escaping scoped borrow, and transfer of a thread-local reference each fail with the corresponding diagnostic. |
| Shared mutation | A synchronized counter reaches a known total and an owned channel message contains the producer's initialized fields. An unsynchronized mutable cell shared across threads is rejected in safe code. |
| Store buffering | With both locations initialized to zero, each worker stores one and loads the other location. The model admits `(0,0)` for relaxed accesses and excludes it when all accesses are SC. A target run need not exhibit every allowed outcome. |
| Publication and relay | Release followed by an observed relaxed RMW and acquire publishes the payload. A plain store that writes the same flag value breaks the relay for a read from that store or a later RMW. Misplaced-fence controls do not publish. A plain payload in the failing control is classified as a race. |
| Coherence and compare exchange | Witness tests cover all four coherence rules, duplicate RMW predecessors, legal and illegal comparison orders, and weak failure without a write. Mixed SC/fence cases exercise each constraint on `S`. |
| Dependencies and backend preservation | Reject a cyclic value-dependent atomic publication with no independent write. Inspect optimized IR and machine code for the supported widths and representative orders, run with and without optimization, and reject a build for an unsupported width. Check the source outcome sets with an independent bounded oracle. |

The simplest weak-order fixture uses two independent locations. The
notation is pseudocode for the acceptance harness.

```text
x = Atomic<U32>(0)
y = Atomic<U32>(0)

worker A                      worker B
x.store(1, order)             y.store(1, order)
a = y.load(order)             b = x.load(order)
```

Enumerate both read-from witnesses and result pairs after `WaitFor(<future>)`
has observed completion for each worker. For `Relaxed`, the model admits all four Boolean pairs. For
`SeqCst`, it admits `(0,1)`, `(1,0)`, and `(1,1)`. A machine run
compares observed pairs with the allowed set. An independent model check
compares complete sets.
