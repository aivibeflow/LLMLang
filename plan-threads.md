# Implementation tasks for the LLMLang memory model, threads, and coroutines

Implement [ADR-052](draft/adr/052-ownership-and-memory-model.md) and [ADR-053](draft/adr/053-threads-coroutines-and-local-storage.md) in the existing SPG, server, compiler, and package pipeline. The initial native target is Linux x86-64. The final target for this plan includes both stackless tasks and movable stackful fibers on the validated Linux x86-64 configuration. A pinned fiber is an intermediate implementation milestone and a permanent placement option.

ADR-052 and ADR-053 are Accepted as the source memory and execution models. This plan records implementation assignments and sequencing. Acceptance does not register an adopting edition or close any implementation or conformance gate. [The libc plan](plan-libc.md) owns the wider C ABI and libc work. This plan owns native thread and task storage, synchronization, both coroutine backends, and the executor. The libc plan uses this implementation for its cross-library `errno` gates. See the [ADR acceptance order](draft/ARCHITECTURE-DECISIONS.md#acceptance-order-for-memory-concurrency-and-object-semantics). A task can be implemented and tested before its release gate if an integration dependency is pending.

## Working agreement

- Keep compiler checks in LLMLang's frontend and typed lowering. Backend rejection provides defense in depth. Implement thread and task lifecycle, scheduling, storage, and synchronization in LLMLang packages using existing types, atomics, and `syscalls` wherever the required checked contracts can be preserved. Use the typed `builtin` boundary for a machine operation that requires new compiler support. Preserve exact implementation and contract evidence. [Primitive admission](draft/adr/034-built-in-function-prefix.md)
- Version source changes through the existing language components. Preserve the signature and hash rules for supported editions. Keep canonical signatures in `function_signatures`. Preserve historical source and foreign body encodings under their original profiles. In the [unified profile](draft/adr/implementation-073-075-unified-profile.md), store canonical AST envelope bytes in `functions.canonical_body` and check `body_hash` on import. Use existing SPG records and binding target selection. Exercise authoring through MCP, storage through commit and import, and builds through the server.
- Each assignment includes its tests. Use compile-pass and diagnostic fixtures for type rules, independent witnesses for the memory model, controlled schedules for runtime races, and separately compiled C consumers for the ABI. Acceptance examples run through the production compiler or runtime boundary where the feature is claimed. A native stress run supplements controlled schedules and checks only that its observations are allowed.
- For each completed assignment, record commands and outcomes, source edition, target, toolchain, and any unchecked cases. Report a mismatch between an accepted rule and implementation as a concrete blocker with a minimized example. Keep scope tied to the named assignment.

## Work order

| ID | Status | Depends on | ADRs | Edition / profile | Acceptance | Negative control | Evidence | Remaining |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| T01 | partial | - | 033, 038, 053, 079 | 2.5.8.1.1 | Round-trip callable identities and call pins | Reject new syntax in earlier editions | MCP exact and bound async calls | Check identity changes across editions |
| T02 | partial | T01 | 052, 063 | frontend | Accept disjoint borrows and ordered destruction | Reject aliasing and use after move | Hosted tuple borrow tests | Check joins and early exits |
| T03 | partial | T02 | 052, 053 | transferable tasks | Transfer eligible captures while preserving pinning | Reject live thread-affine state | Hosted movable task checks | Validate generic transfer and destructor obligations |
| T04 | partial | - | 052 | bounded source model | Compare complete bounded outcomes with independent oracle | Reject self-justifying cycles | Fixed-path witness ledger | Check typed input correspondence |
| T05 | partial | T02, T04 | 040, 052 | Linux x86-64 | Compare native atomics with T04 | Reject illegal ordering pairs | Native atomic wrapper fixture | Document lowering constraints across widths |
| T06 | partial | T03, T05 | 052, 053 | hosted and independent | Publish thread completion after TLS cleanup | Reject self-join and escaping borrows | Hosted threads and independent worker probe | Complete independent creation and join |
| T06-ABI | partial | T06, L04 | 019, 053 | POSIX C ABI | Confirm shared thread substrate and cleanup | Preserve errno on failed POSIX join | Hosted pthread adapter tests | Verify independent linked adapters |
| T07 | partial | T01, T03 | 053 | callable effects | Preserve stackful effects through bindings | Reject suspension through synchronous C frames | C callback fixture | Check recursive and indirect effect propagation |
| T07b | partial | T07 | 053, 070 | current unified callable contracts | Check both coroutine kinds and offload | Reject unknown or blocking inline effects | [Poll and callback](draft/reports/implementation-070-invocations.md), [stackful tail](draft/reports/implementation-070-stackful-tail.md), [static record drops](draft/reports/implementation-070-static-cleanup.md) | Extend declaration checks to stackful checkpoints, coroutine-owned cleanup and syscalls |
| T08 | partial | T05, T07 | 053 | common scheduler | Transfer one execution right per dispatch | Discard stale wakes | Hosted local executor and handoff tests | Replay all wake and cancellation races |
| T09 | partial | T07, T08 | 053 | stackless | Preserve live values through nested await | Prevent cold body execution | Hosted stackless pair | Check destruction at each suspension |
| T10 | partial | T08, T09 | 053 | shared protocol and stackless | Publish outcomes after cleanup and settlement | Reject duplicate result claims | Hosted cancellation and completion tests | Complete general scope and wait APIs |
| T11 | partial | T06, T08, T09, T10 | 053 | in-process FLS | Preserve task slots across suspension | Reject reentry and escaping borrows | Named I64 and U32 keys | Support owned keys and source destructors |
| T11-ABI | partial | T11, L06 | 019, 053 | stackless C ABI | Match errno addresses across library calls | Detect cached lookup across task switches | Hosted shared errno fixture | Verify independent provider and startup |
| T12 | partial | T06, T07, T08, T10, T11 | 052, 053 | pinned Linux x86-64 | Resume deep stacks with ordered cleanup | Refuse incompatible placement | Pinned fiber and timer fixtures | Replay T10 with stackful callers |
| T13 | partial | T03, T06, T10, T11 | 052, 053 | worker pools | Preserve identity through migration and offload | Reject racing admission after shutdown | Hosted stackless handoff and offload | Verify pool shutdown and settlement |
| T14 | partial | T12, T13 | 052, 053 | movable Linux x86-64 | Transfer suspended stacks after dispatcher handoff | Reject live foreign frames | Hosted migration within one executor | Check transfer summaries and destination authority |
| T15 | partial | T01, T02, T03, T04, T05, T06, T07, T08, T09, T10, T11, T12, T13, T14, T07b, T06-ABI, T11-ABI, L07 | 018, 040, 052, 053, 070 | Linux x86-64 release | Reproduce proofs and both migration paths | Block commit without required proof | T15 release evidence report | Close production and independent coverage gaps |
| T16a | planned | T07, T08 | 053, 056, 071 | dispatcher model | Release each permit after acknowledged handoff | Ignore stale pause epochs | - | Exercise permit races with simulated CPU |
| T16b | partial | T07b, T12, T16a | 070, 071 | pinned heavy | Rotate eligible fibers at safe checkpoints | Reject unbounded helpers and excess admissions | Hosted countdown experiment | Check recursion, cleanup and clock failures |
| T16c | partial | T13, T16b | 071 | heavy worker pools | Verify weighted service across simultaneous grants | Prevent catch-up credit after affinity loss | Single-group hosted policy selection | Measure contention and foreground latency |

T04 can start independently of frontend work. T06 and T07 can proceed
in parallel once their prerequisites pass. T06 and T11 deliver runtime
interfaces with in-process tests. Their consumers in libc build the C
artifacts before T06-ABI and T11-ABI verify those interfaces across the
library boundary. Record the runtime profile and artifact identities
for each result. A separately compiled C consumer may still use the
hosted runtime. An independent native claim needs its own startup, TLS,
linkage and execution evidence.

T12 and T13 can proceed in parallel. T12 adds the stackful adapters to
the protocol established in T10. Run the combined C checks as the
corresponding artifacts become available. Close the migration matrix
in libc step 7 before T15. T08 provides the dispatch boundary used by
the optional T16 work. T16b can use pinned fibers without T14. T15
can close independently of all T16 work.

## T01. Integrate the next language edition

**Implement.** Add the versioned callable kinds and the canonical signature forms `async (input: I64) -> I64` and `(input: I64) -> I64 effects(suspends)` to the existing signature machinery. Parse body syntax by edition. Preserve the existing exact call-resolution and binding pipeline. Check callable kind and effect compatibility in the frontend before lowering. Tie signature and implementation identity to the canonical declaration, using the current hashing pipeline. Keep parsing, semantic checks, and lowering distinct. See the [signature implementation](draft/src/library/signature.rs), [language version registry](draft/src/library/language_version.rs), and [server build pipeline](draft/src/server/native.rs).

**Acceptance.** A new-edition function round-trips through ChangeSet, dump, fresh import, and compilation with the same declarations and call pins. A declaration that changes callable kind or effect receives a different identity. Invalid declarations fail during ChangeSet validation. Check signatures and builds for current inputs and applicable [release cases](draft/adr/079-release-only-package-migration.md). Use a parser fixture to check that an older supported edition rejects new syntax. Build outputs and generated compiler sources stay outside the authored package.

## T02. Implement affine ownership and borrowing

**Implement.** Track initialized and moved places along control flow, including projections, branch joins, loops, aggregate moves, and early exits. Infer borrow lifetimes from uses and any retained reference or destructor. Check shared, exclusive, and parent/child reborrows. Admit disjoint place projections only when disjointness is established. Generate cleanup for initialized owners with a defined order across return and error paths. Add typed raw-pointer operations and unsafe access checks for the supported subset. Keep interior mutation explicit and use conservative backend alias metadata unless the source checker proves stronger properties.

**Acceptance.** Pass disjoint field writes, valid reborrows, a borrow ending before a subsequent mutation, and initialization before use on every path. Reject use after move, use of a possibly uninitialized place, a conflicting borrow, a borrow escaping the owner, and unchecked raw dereference outside unsafe code. Observe exactly-once destruction on early return and ordinary failure. Exercise null and invalid range contracts at safe wrappers with controlled fixtures. Invalid unsafe dereferences are checked by the reference model or diagnostics, where available.

The [hosted thread fixture](draft/build/server/tests/host_threads_target.py)
executes writes to disjoint tuple fields from the caller and its scoped
worker. The caller observes both updated fields after join at O0 and O3
from a freshly imported package. The Rust backend rejects both a second
exclusive borrow and a concurrent shared access to the field that the
worker borrows exclusively.

## T03. Implement `Send`, `Sync`, lifetime transfer, and pinning

**Implement.** Derive transfer and sharing properties from fields and closure captures. Respect explicit affinity and interior mutability, including raw pointers and TLS borrows. Check generic constraints against declaration identity and concrete instantiation. If supporting a trusted unsafe implementation of either property, verify declaration authority and record its contract. Model scope-borrowed inputs separately from independently valid unscoped captures. Use liveness and pending drop obligations at suspension points. Pin address-sensitive frames and distinguish address stability from thread placement.

**Acceptance.** An owned buffer is transferable; an unsynchronized cell with a transferable payload can move exclusively and cannot be shared concurrently. Shared borrowing requires a shareable referent. A synchronized wrapper only exposes its payload under the expected permissions. Reject a capture whose borrow outlives the scope, a live TLS borrow in a transferable continuation, a non-transferable destructor obligation, and moving a pinned value out of place. Accept migration when the affine value is destroyed before the park and no reference or drop obligation survives.

## T04. Build the executable source memory model

**Implement.** Translate a bounded typed execution fixture into evaluation events with allocation identity, byte ranges, order tags, and result observations. Enumerate or solve for `rf` and `mo`, then derive `sb`, `sw`, and `hb`. Implement race and overlap classification, all four coherence rules, RMW predecessor checking, release sequences, all fence witness forms, mixed-order `SeqCst` constraints, and the ADR's semantic dependency cycle restriction. Keep witness identity even when two writes produce the same value. Compare against an independent encoding or a pinned model for the matching subset, and use an independent interleaving oracle for SC-only cases. Build a separate expectation for LLMLang's conservative dependency restriction. [Execution-relation fixtures](research/language-design/RT-04/RESEARCH-SCENARIO-118-ATOMIC-EXECUTION-RELATIONS.md) · [RMW and fence witnesses](research/language-design/RT-04/RT-04-RMW-RELEASE-SEQUENCES-AND-FENCES-2026-11-24.md)

**Acceptance.** Store buffering admits `(0,0)` under Relaxed and excludes it under SC. Observe release relay through a relaxed RMW, its interruption by a same-value plain store, correct and misplaced fences, all four coherence constraints, a weak comparison failure without a write, and mixed-SC fence ordering. Classify an unsynchronized plain payload read as a race and use an atomic payload for its stale-value counterpart. Reject mixed-width overlapping atomic views and a self-justifying write cycle. Retain complete outcome sets and witnesses for the bounded corpus.

The [bounded execution model](draft/build/server/memory_model.py) and
[witness ledger](draft/build/server/tests/fixtures/adr_052_witnesses.jsonl)
cover these cases for fixed execution paths. The
[reproduction and scope notes](draft/build/server/README.md#bounded-source-memory-model)
describe the oracle comparison and the limits of the model.

## T05. Lower atomics and implement synchronization boundaries

**Implement.** Implement typed fixed-width integer and Boolean atomics, including load, store, exchange, applicable fetch operations, strong and weak compare exchange, and fences. Validate ordering pairs before executing and preserve the failure observation and spurious failure behavior. Enforce target width and natural alignment. Map operations to backend primitives, expose exact primitive contracts, and validate synchronization for successful handoff, completed join, lock acquisition, and channel receive. Document aliasing assumptions at the boundary. [RT-13 backend obligations](research/compiler-and-translation/RT-13/RESEARCH-SCENARIO-116-ATOMIC-BACKEND-LOWERING-OBLIGATIONS.md)

**Acceptance.** For each x86-64 supported width, compile operation representatives in unoptimized and optimized builds and inspect their lowered operations and access widths. Reject illegal load, store, fence, and comparison orders and an unsupported width. Verify the wraparound RMW and failure-order cases. Compare target litmus observations with T04 and document the backend correspondence for the dependency-cycle restriction, including which transformations are constrained. An unavailable native operation yields a target diagnostic. A named lock-backed library cell can expose a separate progress contract.

The [native atomic profile](draft/build/server/README.md#native-atomics)
documents the generated MCP wrapper package and the
[target comparison](draft/build/server/tests/atomic_target.py).

## T06. Implement OS threads and native TLS

**Implement.** Use a typed target boundary for native thread entry on the new stack with TLS. Implement start publication, termination coordination, and join in a shared LLMLang package for `Thread.spawn` and scoped threads. Expose that substrate to libc step 4. Initialize the native stack and target TLS before entry. Integrate runtime-owned cleanup with normal thread exit and publish completion after cleanup. On a failed start, reclaim initialization resources in the caller. Keep runtime ownership until a detached OS thread exits if its owning handle was dropped. Initialize external threads through the supported host loader or native startup path. Implement `ThreadLocal<T>.with`, including recursive initialization and scoped borrow checks.

**Core acceptance.** Start and join threads through LLMLang using the target TLS and lifecycle operations. Verify observed worker identity, distinct live TLS addresses, initializer and cleanup order, release-to-entry and finish-to-join publication, and ownership for dropped handles. Fault-inject start failure and observe cleanup exactly once. Reject escaping scoped borrows and self-join. Exercise cleanup and startup in the targeted hosted and independent native configurations once their respective artifacts are available.

### T06-ABI. Check POSIX thread integration

After T06 and [libc step 4](plan-libc.md#4-integrate-posix-thread-adapters),
use an independently compiled C client and an LLMLang caller with the
same runtime provider. Exercise `pthread_create` and `pthread_join`
alongside LLMLang thread creation. Verify distinct live TLS slots,
publication, one cleanup before join returns and the specified POSIX
error numbers with unchanged errno on creation and join failures.
Inspect the generated header, entry symbols and provider at O0 and O3.
For the independent profile require the admitted worker and join paths
in the linked artifact. Keep the restricted native worker probe and
rejection of hosted imports as separate controls.

The [hosted thread profile](draft/build/server/README.md#hosted-threads-and-thread-local-storage)
documents the initial `I64` operations and links their executable target
checks. The [hosted pthread profile](draft/build/server/README.md#hosted-pthread-adapters)
covers C start and join through the same substrate.

## T07. Check suspension and foreign-call boundaries

**Implement.** Infer local stackful `suspends` through direct calls and recursive components, and record explicit public and indirect callable effects. Check the effect on binding and exact call resolution. An `async` call constructs a computation. A stackless computation may submit or await a stackful task and cannot directly invoke a stackful-suspending callable. Compile foreign ABI entry and synchronous callback paths with a non-suspending boundary. Track the cancellation exit through frames that admit it. Apply known blocking-call contracts in cooperative contexts and route offload through the library. Effect metadata and call-site diagnostics use versioned source declarations.

**Acceptance.** Check a deep ordinary LLMLang chain with a declared stackful effect and a separately submitted stackful operation awaited by a stackless task at the frontend. T12 runs that pair with native continuations. Reject effect erasure by function pointer or interface binding, a direct stackful wait in a stackless body, and a suspension or cancellation exit through a live C call chain. An attempted unauthorized reentrant scheduler entry from a synchronous C frame cannot park that frame. Reject `async` and `effects(suspends)` providers selected as the ordinary `main` binding. Preserve both synchronous entry signatures.

The [C callback fixture](draft/build/server/tests/c_callback_target.py)
passes an exported LLMLang callback to C through the generated shared
library. Its synchronous call chain runs after a fresh package import at
both optimization levels. Candidate edits that introduce a suspending
provider in the chain fail during authoring through both a named binding
and an exact call pin.

## T07b. Check scheduling effects at coroutine boundaries

**Implement.** Apply [ADR-070](draft/adr/070-scheduling-effect-contracts.md)
after T07. Keep the type-level `effects(suspends)` and the contract rule
`scheduling_effects` distinct. Round-trip canonical masks through the
current unified repository. Equivalent spellings must hash
identically. Preserve the difference between an absent bound and an
explicit empty set. Retain the original identities of earlier packages.

Compute bounds across recursive calls, indirect calls, bindings, callbacks,
native helpers, implicit drops and cleanup on every exit. Check each
provider against the required bound. Both stackless and stackful execution
forbid inline `thread_block` even if an explicit clause allows it. An
unknown effect path cannot satisfy that restriction without applicable
evidence. Check a delegated operation in its native worker context and
check submission, waiting, result handling and any inline fallback in the
coroutine. A synchronous callback can still block.

**Acceptance.** Exercise the checker on typed inputs before runtime
integration. At T15 repeat the cases through verification, commit and
native build with both coroutine kinds.

- Distinguish cold construction from polling, ready-fast return from a
  forced yield, and a cooperative wait from an OS-thread join. Reject
  a blocking callback or cleanup, including through a recursive caller.
  Admit an explicitly delegated blocking call whose coroutine path meets
  its bound. Reject an executor fallback that can run it inline.
- Replace a provider with an unknown or wider bound and require a
  diagnostic naming the affected path. Recheck a conforming replacement
  against the unchanged public bound. Invalidate evidence when a consumed
  native fact or effect rule changes. Check backend-inserted helpers too.
- Import and export a minimal admitted Linux syscall catalog under
  `llmlang-linux-syscall-contracts/v4`. Check a forbidden kernel entry,
  OS yield, a selector that can choose futex wait or wake, and an
  unresolved selector. Reject a claim of no blocking based solely on
  `O_NONBLOCK`. Missing, revoked or legacy annotations confer no stricter
  bound. Record exactly which wrappers and targets were validated.

## T08. Implement the common scheduler and local executor

**Implement.** Use a common task control block and a locked protocol for the first implementation. Use the same protocol for both continuation backends. The control block keeps execution state, cancellation request, current wait identity, pending wake, and one terminal result. Body versus cleanup is a separate phase so cleanup can park without restarting the body. Executor queues own runnable rights. A dispatcher owns one running right. Wait registrations carry task identity and a non-reused wait generation while delayed registrations can still exist. Keep poll, cleanup, destructor, and foreign calls outside scheduler locks. Notify waiters after releasing the object lock. Publish scheduling state and queue ownership as one logical handoff, with a single lock or a documented lock order. [Wait predicates](research/runtime-and-systems/RT-10/RT-10-WAIT-PREDICATES-AND-CANCELLATION-2026-11-25.md)

| Event | Required transition |
| --- | --- |
| Admit and dispatch | Successful admission moves the task to Runnable and owns one queue entry. Dispatch removes it and grants exactly one running right. |
| Arm wait | While Running, create the generation and arm it before asking the readiness source to register. Registration reports already-ready under the source's publication protocol or installs the wake. The dispatcher retains the running right. |
| Wake before park commits | A wake for the current armed generation records a pending wake. It does not enqueue a currently running task. |
| Commit park | Only the dispatcher commits the interval's disposition after polling or switching off the stack. It consumes a pending wake into one Runnable entry, or changes Running to Waiting. |
| Wake after park | A matching wake changes Waiting to Runnable with exactly one queue entry. A duplicate or stale generation cannot take a second scheduling right. |
| Yield | Publish one Runnable entry after the execution interval ends. The next chosen task is scheduler policy. |
| Settle | Publish one terminal result after required cleanup and wake registered observers. Terminal tasks cannot become runnable again. |

Recheck predicates after wake. Report cancellation of a cancellable waiter before taking an observed result if its request is already pending at the decision. Among readiness and deadline observed together, readiness wins. A forced ready yield runs once for the wait, then rechecks before delivering the result. A timed-out wait unregisters or invalidates its generation and leaves the target running. Use an injectable monotonic clock and controlled dispatcher for tests. Give admitted tasks stable identities and owning scopes, and make their identities and worker identity available at the start and end of each interval, including cleanup. Use the same dispatcher boundary for both continuation backends. The acceptance harness records these boundaries without implementing resource metrics or quotas. Start with one `LocalExecutor` and affine `Task<T>` handles. A shareable `Completion` exposes readiness only. Keep result-taking exclusive.

**Acceptance.** A deterministic harness covers readiness before registration, between registration and dispatcher commit, and after commit. Coalesced and stale wakes, false notifications, simultaneous timeout/readiness, and cancellation races have exact expected traces. Verify no duplicate queue claim, no lost wake, one terminal result, and single result ownership. Test both fast ready and forced yield. For two interleaved tasks, verify that each execution interval has exactly one start and end on the same worker and that cleanup retains the task and scope identity. Use a compiler-independent test continuation only as the protocol oracle. T09 and T12 exercise the same scheduler through production continuations.

**Extension seam.** Keep ready-task selection and execution-interval
ownership distinct from continuation resume/return. Use the existing
dispatch boundary for T16a rather than adding a second scheduler.

## T09. Lower and run stackless computations

**Implement.** Compile a cold one-shot computation with states for entry, each reachable suspension, return, and destruction. Evaluate arguments and establish captures at construction. Generate poll, resume, and drop paths from the frontend's liveness and initialization results. Nested await retains the enclosing task identity. Use stable storage for self-references and the common wait registration API for a pending operand. Connect authored `async fn` and `await` to `scope.spawn_async` and the local executor. Keep any backend translation traceable to source operations.

**Acceptance.** Use a fixed test scope for this gate. T10 generalizes scope exit and cancellation. An unpolled computation has no body effects and drops captures once. A controlled two-task program verifies cold start, ready-fast await, pending await with no blocked OS worker, multiple suspension points, and preservation of live values. Test dropping each reachable frame state and preservation of exact call pins after lowering. Round-trip and execute the public path through MCP.

The [hosted local executor profile](draft/build/server/README.md#local-executor-for-stackless-tasks)
documents the initial two-task stackless path and its protocol checks.

## T10. Implement scopes, waits, and cancellation

**Implement.** Add scope operations, `WaitUntilSet`, `WaitFor`, `WaitForFast`, explicit blocking variants, `take_result`, and the cancellation-request and cancellation-exit operations defined in ADR-053. Keep the unique result-taking right intact after timeout or cancellation of the waiter. T10 closes on the shared protocol, stackless execution and ordinary blocking paths. T12 owns the stackful adapters and their native acceptance tests. Make scope exit wait for all children. On a failing or cancelled parent exit, request cancellation, settle all children, and then publish the parent outcome. Cleanup retains task identity and may wait for a child or foreign invocation. A request is monotonic and cooperative. First dispatch checks it before body entry, so a pre-cancelled task only cleans up captures. After body entry, a normal return may win before a cancellation exit is taken. Carry the originating task, scope, and invocation identity through foreign settlement. Keep the operation pending after a cancellation acknowledgment and distinguish the matching terminal disposition from stale or duplicate reports. Expose a shared promise/future view where explicitly needed without duplicating owned results. [Terminal settlement evidence](research/runtime-and-systems/RT-10/RT-10-ASYNC-TERMINAL-SETTLEMENT-2026-11-25.md) · [Invocation-specific evidence](research/runtime-and-systems/RT-10/RESEARCH-SCENARIO-129-CANCELLATION-AND-INVOCATION-EVIDENCE.md)

**Acceptance.** Cover scope return, failure, cancellation before start and while parked, a normal return racing a request, and repeated cancellation during cleanup. Verify drops occur once, no borrowed child state survives scope exit, an acknowledgment leaves the operation pending and a stale foreign receipt cannot release a newer buffer, and terminal publication follows observable cleanup. Timeout tests observe the target completing later. Polling readiness and taking the result twice exercise distinct paths. Cancel one of two waiters, let the other observe terminal completion, and then take the result once. Verify simultaneous-condition priority, a fast ready path without rescheduling, an explicit forced yield, and refusal to block a coroutine or the only worker needed for progress.

The [hosted local executor profile](draft/build/server/README.md#local-executor-for-stackless-tasks)
covers the initial cancellation controls and settlement after frame
destruction.

The stackless pair executor exposes readiness-only completion views.
The [target fixture](draft/build/server/tests/local_tasks_target.py)
observes pending readiness after a cancellation request and ready status
after cleanup. The runtime test checks the view during the frame destructor
and verifies that multiple observers leave the executor's result intact.

The same profile supports asynchronous readiness waits over an admitted
completion view. Publication wakes registered waiters after cleanup.
A false wake triggers another readiness check, and dropping a cancelled
waiter unregisters it without changing the target. The MCP fixture
awaits a normal and a cancelled peer and checks the pair executor's
results. A bounded monotonic deadline can wake a parked stackless
waiter. Ready wins over deadline at the decision point, and cancellation
before poll takes precedence over either outcome. The timed fixture
checks that a target can settle normally after its observer times out.
The hosted stackless forced-ready adapter yields once after observing
readiness and rechecks before delivery. The source fixture distinguishes
the fast and forced paths and cancels a waiter during the forced yield.
The timed and untimed fast waits also observe cancellation before reporting
readiness. The source fixture requests cancellation during the current
execution interval after a peer has settled. The waiter exits at its next
wait, and the peer keeps its original outcome.
The accepted general wait and result API remains unimplemented; these checks cover the hosted fixture profile.

The [scoped movable join fixture](draft/build/server/tests/local_tasks_target.py)
uses a readiness view and an exclusive child handle. It observes terminal
readiness on a scoped OS thread before starting the first join waiter. The
first waiter yields on that ready view and a peer cancels it before it can
take the result. A second waiter takes the original result, and a duplicate
claim is rejected. This covers the hosted `I64` child profile through fresh
imports and generated builds at both optimization levels.

The hosted movable scope accepts a monotonic cancellation request through
one scoped child handle. The handoff fixture checks that a parked child
settles as cancelled, a sibling keeps its normal outcome, and admission
stays open. The native harness keeps cleanup pending while it verifies
that the request leaves the exclusive result claim intact.
The hosted current-task query reads that request inside the active interval.
The local and movable fixtures observe a request and still return a normal
result. The hosted C callback fixture checks refusal in a foreign frame.
The hosted stackless cancellation checkpoint exits through an explicit
await. The fixtures distinguish an ordinary return after a query from
cancellation at the checkpoint and observe nested frame cleanup before
terminal readiness.

## T11. Implement FLS and the shared `errno` context

**Implement.** Add stable per-task storage and `FiberLocal<T>.with` with the same scoped access discipline as TLS. Install current task in OS TLS before each execution interval, including cleanup, and restore the previous context on departure. Scope nesting and nested await retain task identity. Explicit spawn gets independent FLS. Reject slot reentry and escape, and destroy initialized slots in reverse order without permitting reinitialization during teardown. Reserve an eagerly initialized C `int` errno slot in both task and thread contexts. Use one selector for LLMLang and `__errno_location()`. The accessor makes no scheduler transition and requires no lazy heap allocation.

**Core acceptance.** With T10 cancellation available, verify in-process isolation between two
stackless tasks, stable addresses after resumption, an independent
spawned slot, shared nested awaits, reverse destruction and restoration
of the worker slot. Check the context selector during cancellation
cleanup. T11 exports that selector to libc step 6. These tests run
without the generated C library.

### T11-ABI. Check the shared errno context

After T11 and [libc step 6](plan-libc.md#6-verify-shared-errno-through-fls-and-the-c-abi),
check that each executable and its shared-library consumers use a
single runtime context owner. For hosted integration, verify which
provider supplies the selector to each artifact by inspecting imports
and loader symbol resolution. For independent native execution, check
the linked provider and TLS initialization before any libc call.
Step 6 owns the C export and generated header, including annotations
compatible with a context-dependent result. Check that the syscall
boundary returns raw negative errors and only libc converts them.

**Acceptance.** On one worker, stackless task A observes `EBADF` and task B observes `EAGAIN` from the same generated shared object. Both retain their values and stable, distinct addresses across yields. A synchronous C callback agrees with the LLMLang accessor for each task, and worker TLS retains its sentinel outside tasks. A normal foreign C thread uses its own TLS. Nested await shares the slot, spawn starts with its own slot, successful I/O preserves errno, and cleanup still selects the terminating task's slot. Verify actual dynamic symbol and runtime ownership, and run optimized fixtures to catch accidental lookup caching. T11-ABI closes on the stackless pair. Repeat with a pinned fiber once T12 is available and after migration in libc step 7. Record both repeats for T15. [libc slice and TLS prerequisites](plan-libc.md#3-add-tls-and-build-the-first-libc-slice)

The [local executor](draft/src/server/native_local_tasks.rs) installs
the active task context across polling and frame cleanup. The
[libc fixture](draft/build/server/tests/libc_io_target.py) exercises
distinct task values, nested await, and restoration of worker TLS.
The [shared errno fixture](draft/build/server/tests/shared_errno_target.py)
checks the same provider across a generated hosted executable and C
shared library. Both optimization levels preserve the active task address
through a synchronous C callback and restore the worker slot afterward.
The native executor stores boxed values under typed static task-local
keys. Each value must be `Send + 'static`, and each key lends its value
through a scoped synchronous callback. The native harness checks stable
addresses and values across handoff, nested access to different keys,
rejected reentry of the same key, and refusal to switch with a key
borrowed. Each child starts with its own slots. The executor destroys
values in reverse order of successful initialization with the task's
context active before publishing terminal readiness. A nested initializer
checks the distinction between the start and completion of initialization.
Teardown refuses access to both initialized and unused keys. On cancellation after a
stackless handoff, the frame destructor sees both original addresses and
values while the completion view is pending. The native dispatch test
checks that both slots are empty before the task leaves cleanup. The opt-in
`task_local_with_i64` and `task_local_with_secondary_i64` builtins lend the
two fixed I64 keys to synchronous source callbacks with restricted access
to the dereferenced scalars. The
[handoff fixture](draft/build/server/tests/stackless_handoff_target.py)
checks task isolation, refused reentry and preserved FLS through migration.
It rejects reference escape, suspension and forged wrappers.

The opt-in hosted profile also accepts exact named I64 and U32 constant
declarations as keys for `builtin::task_local_with_key_i64` and
`builtin::task_local_with_key_u32`. The constant hash selects the task's
slot, and its typed literal supplies the first value. Equal literals in
different declarations select distinct slots. The
[named-key fixture](draft/build/server/tests/keyed_fls_target.py) checks
cross-package access to one key, isolation between tasks, and preservation
through handoff, using fresh imports and native O0 and O3 builds.
Authoring rejects unpinned expressions, mismatched key types, and escaping
borrows. General owned key values and user-defined initializers and
destructors in LLMLang source remain pending.

## T12. Implement pinned stackful fibers

**Implement.** For Linux x86-64, allocate nonrelocating stacks with a guard and enforce stack probes or equivalent bounds checks. Implement ABI-correct bootstrap, parking, yielding, resuming, and task exit. Preserve target ABI state, stack alignment, relevant floating-point control, and supported unwind/cleanup paths. Detect unsupported target facility combinations at build time. If a supported target can activate an incompatible feature at runtime, reject before starting a fiber. Reclaim a stack on the scheduler side after execution has left it. Attach the pinned placement to the common scheduler. Implement the stackful scope and wait adapters for the T10 protocol, including `WaitUntilSet`, `WaitFor`, `WaitForFast`, `Yield` and same-thread `SwitchTo`. Preserve the ordinary call chain. Implement explicit cancellation exit through the supported LLMLang frames.

**Acceptance.** A recursive function parks at depth, resumes with per-frame values intact, and visits destructors in order on return and cancellation. Check stack alignment and context saving with a native probe. Exercise stack overflow protection in an isolated fixture and detect unsupported backend configurations. Stackless and stackful tasks await each other in separate acyclic tests on one executor. A pinned fiber can change queues on its owner, and requesting another thread produces a placement error. Replay the T10 cancellation, cleanup, timeout and wait-priority cases with stackful callers. Check FLS in-process. Combine both task kinds with the real shared libc after T11-ABI for the T15 integration gate.

The [pinned-fiber fixture](draft/build/server/tests/pinned_fiber_target.py)
authors a suspending recursive provider and drives it alongside a
stackless peer on the existing local queue. A yield resumes the recursive
frames on their original OS thread. Both tasks retain their own errno
values, and the worker's value is restored after the pair settles. The
native probe checks stack alignment, saved floating-point controls,
destruction on return, and guard pages at both optimization levels.
The stackless peer can request cancellation after the recursive fiber
parks. The fiber exits through the same declared frames, whose
destructors run once on its owner with its task-local errno before
settlement. The mixed driver also covers cancellation before body entry
and normal return after a request.

The hosted pinned wait borrows a completion view inside the launch scope
and shares the stackless registration and deadline protocol. The source
fixture checks fast and forced waits on a settled stackless task and lets
a stackless observer wait for the fiber to settle. The native fixture also
parks the fiber on a pending stackless peer and covers deadline, forced
yield, and simultaneous cancellation and readiness. Neither wait takes
the target's result. The builder refuses a completion borrow at movable
fiber entry and rejects the wait in a synchronous provider. Queue switching
remains open.

A separate source case waits from a pinned fiber on a pending stackless
child in a movable scope. The fiber runs on a scoped OS thread. Its local
stackless peer cancels the target while the fiber is parked, and the fiber
observes terminal readiness across the executor boundary. The original
child handle still claims the cancelled outcome.

The optional hosted stackful timer shares the stackless monotonic
deadline queue. The source fixture sleeps on the pinned worker with a
live stack-local reference and on a movable fiber after handoff. The
native fixture injects an early wake, checks that the same timer remains
armed against the new dispatch interval, and then cancels on the
destination worker. The timer is gone before terminal readiness, and
the fiber still sees its original task-local errno. Active task-local
borrows and foreign frames refuse the timer.

## T13. Add worker pools and movable stackless tasks

**Implement.** Build a pool over T06 and the T08 scheduler, with synchronized queue handoff, admission closure, graceful drain and cancel-and-join shutdown. Define placement and switch failure without moving the current context on failure. Allow only eligible live state to move. For the T13:offload deliverable, build a separate blocking pool adapter that captures the C result and its applicable errno on the worker before publishing the result. Capture and carry the initiating task and scope plus the invocation identity with the submitted work and completion. Keep that attribution separate from the blocking worker's own TLS and active task. Apply the caller-facing error contract in the originating task. Implement the core LLMLang library primitives used by acceptance programs, including mutex and condition with predicate rechecking, bounded channels, semaphore, monotonic timers, and serialized executor. Define cancel and close behavior for pending operations and expose ownership of any undelivered message.

**Acceptance.** Force a stackless task to suspend on worker A and continue on worker B. Observe both worker IDs, the unchanged task and scope identity, the same task FLS address and value, and unchanged worker TLS values. Verify that a delegated operation finishing on the blocking worker still reports the original task, scope, and invocation. Test refusal of a live thread-affine capture, one dispatch right under concurrent wakes, admission racing with shutdown, all admitted work settling, and own-worker shutdown rejection. An explicit blocking C failure carries the captured error while another task continues on the cooperative pool. A timed-out channel send preserves the documented ownership state, semaphore cancellation leaks no permit, and a spurious condition wake does not consume work. A serialized executor permits B to run while A sleeps and prevents overlapping execution intervals.

The initial hosted slice delegates an explicit blocking C call from a local
stackless pair. The worker captures the C result and host libc errno for
the originating task and invocation. The fixture checks that a sibling
runs while the call is blocked and that cancellation waits for worker
settlement. [Blocking offload fixture](draft/build/server/tests/blocking_offload_target.py)

The hosted stackless handoff slice transfers a cold scalar computation to a
second OS worker after an explicit suspension. The native backend checks
that the computation is transferable. The fixture compares worker IDs,
the task's errno value, and each worker's independent TLS. The runtime
test compares the task's errno address and exercises duplicate and stale
wakeups during the transfer. The fixed two-task batch shares the same
source and destination workers. Its acceptance program has one task
reach the destination while its sibling is still on the source, then
observes both tasks on the same destination with independent errno.
The driver closes admission at entry and drains both tasks before
returning their results.
The hosted dynamic scope admits new owned computations while its two
workers run. The acceptance program waits for the first child before
submitting a second, closes admission while it is still suspended,
rejects another submission, and verifies both accepted children complete
before the scope returns. Cancel-and-join closes admission with a
monotonic request to all admitted children and joins workers after
terminal cleanup. A native test checks a transferred parked child and
an active poll, including stable task errno during cleanup.
An optional scoped child handle gives one claim to the scalar outcome.
Readiness views share terminal state and remain useful after the claim.
The acceptance program checks pending, completed and cancelled outcomes,
refuses a second claim, and rejects a handle escaping its scope.
[Stackless handoff fixture](draft/build/server/tests/stackless_handoff_target.py)

An ordinary hosted thread can observe terminal readiness with
`task_completion_block_for`. It waits against a monotonic timeout and
checks readiness first. A worker driving an executor or entering a
foreign frame is refused. The movable child fixture imports a readiness
view into an ordinary thread and checks that the original child handle
can still claim the single result after the thread observes readiness.

The hosted stackless `task_sleep_for` operation starts a monotonic timer
when first polled. A zero duration completes immediately. A pending
sleep parks the computation and removes its timer registration when
the computation is cancelled. The local executor fixture exercises
zero and positive durations after a fresh package import.
[Local tasks fixture](draft/build/server/tests/local_tasks_target.py)
The handoff fixture sleeps on each worker while retaining task-local
values. The native cancellation test waits for a registered timer on
the destination before cancelling. It checks timer removal, one cleanup
with the same task-local addresses, and a cancelled result after cleanup.
The single-worker local executor test records a pending sleep, a peer
poll while that timer is armed, and the peer's completion after
cancellation. A guard around each poll checks that the intervals do
not overlap.
The [source fixture](draft/build/server/tests/serialized_executor_target.py)
drives the local scheduler from an ordinary LLMLang entry point. Its two
tasks record a six-event trace and check the owner of each marked
interval. The peer runs while the sleeper is pending on a long timer
and observes cancellation cleanup. A separate run checks the sleeper's
normal resumption after a short timer. Both tasks compare Linux thread
IDs with the driver across their observed intervals.

The local native runtime has a one-slot `I64` channel with a single
sender and receiver. A blocked send retains its input until the slot
accepts it. Timeout and receiver closure return that input. Explicit
receiver closure recovers the queued value, and sender closure allows
the receiver to drain the slot before reporting end of stream. Polling
rechecks readiness before testing the deadline. The native fixture
injects an early wake and checks timeout, closure, and cancellation
of both waiting endpoints. The checked hosted wrappers in the
`--local-channel` profile let the authored local pair split the owned
endpoints, send with a timeout, receive, and close. A task returning an
endpoint borrow or transferring an endpoint between workers is refused.
An authored receiver also closes a full slot while the sender is waiting
on a second send. The receiver recovers the buffered value once, and the
sender receives its undelivered value with `Closed` before its deadline.
The authored fixture observes the receiver consume a delivery while
the sender is still alive. It also cancels a recipient after delivery
wakes it and before its next poll. Closing the borrowed receiver then
returns the buffered value once. Timed receive uses the same deadline
queue and returns `Value`, `Closed`, or `TimedOut`. A buffered value
or closure observed at the deadline takes precedence over timeout.
Once the receive settles or is cancelled, its waiter and timer are
removed.
The native slot and send future also accept owned values that cannot be
copied. A pending send owns its value until delivery, timeout, receiver
closure, or cancellation. Timeout and closure move the original value
back to the sender. Cancellation releases the wait registration and
destroys the undelivered value during task cleanup. A native fixture
checks allocation identity and exactly one destructor call in each case.
The checked hosted `--local-cancel-channel` profile also specializes the
slot to the owned `TaskCancel` type. Its source fixture sends an owned
control, recovers a bound control with its terminal completion on both
timeout and closure, and rejects using the control after moving it.
The synchronous `try_send` uses the same slot check without registering
a waiter or deadline. It returns the original control with `Full` or
`Closed`. An exclusive sender borrow prevents a second send from
bypassing a pending send, and only successful delivery wakes a receiver.

A local native `I64` mutex queues contenders and rechecks the payload's
exclusive borrow after every wake. The guard exposes the payload through
a scoped callback. Cancelling an owner releases the borrow before the
next waiter runs. Dropping the head waiter after a wake passes an
available borrow to the next contender. The hosted `--local-mutex`
profile exposes creation and a cooperative access operation. The
operation waits for the guard, then runs a synchronous callback with the
scoped borrow. The authored fixture checks successive mutations,
refuses suspension or escape in the callback, and refuses a portable
wrapper or a mutex captured by a movable task.

The native local `I64` condition binds waiting and payload access to one
mutex. It registers under that mutex, releases the guard before parking,
and checks the predicate again under the mutex after every notification.
Notification does not consume work. A cancelled waiter leaves the
payload available to the next task. The native fixture checks irrelevant
and early notifications, listener removal, and cancellation between a
notification and the next poll.
The hosted `--local-condition` profile exposes this operation with a
synchronous read-only predicate and a separate synchronous consumer.
The authored fixture observes false notification and cancellation after
wake, and rejects predicate mutation, callback suspension or escape,
and movement of a condition between workers.
The single-notification operation selects listeners in registration
order. A listener that is cancelled before acquiring the guard, or
whose predicate still requires waiting, passes the notification to the
next listener registered before that notification. The notification
expires when no such listeners remain. New listeners never receive an
earlier notification. A ready listener consumes once under the guard.

The [local semaphore publisher](draft/build/server/local_semaphore_package.py)
implements bounded permits and close in LLMLang over the hosted condition.
The [MCP fixture](draft/build/server/tests/local_semaphore_target.py)
publishes and imports the package, then cancels an acquirer while queued
and after notification but before claiming. Another local task takes
exactly one permit in each case. Without cancellation, the original
waiter takes it. The fixture also checks closure with a pending acquirer,
the permit limit, and rejection of a semaphore borrow in a movable task.
The package uses one local executor's condition handle.

## T14. Implement movable stackful fibers on the initial target

**Implement.** Establish a transfer-safe variant of the structured stackful effect. At each potentially suspending call site and park, compute the values and drop obligations live across suspension. Require transferable live state in the current frame and a compatible checked summary for the callee. Propagate this condition through recursive components and callable types so every suspended LLMLang frame is covered. An unknown indirect target cannot supply the summary. Reject unaudited suspending providers, live C frames and OS-thread-affine values. Keep the stack allocation fixed and transfer the continuation only after the old worker releases the execution right. Restore task-local context before resuming. Model TLS as a property of the receiving thread, leaving the target thread pointer under the OS TLS ABI. Validate platform details such as context and unwind metadata, stack protection and applicable hardening. Treat unavailable transfer support as a target capability error.

**Acceptance.** Force migration of a deep suspended fiber between two observed OS thread IDs. Verify the same stack-local addresses, frame contents, FLS address and errno value, with destination worker TLS selected for thread-local operations. Cancel after transfer and compare the ordered cleanup trace. Include C ABI and thread-affinity negative builds, a conservative indirect-call rejection, stale wake and competing-wake controls, and optimized native code inspection. Port a source-level YTsaurus-style scenario with forced/fast wait and executor switch, and compare event order, executor identity, FLS and cleanup. [YTsaurus scheduling fixtures](https://github.com/ytsaurus/ytsaurus/blob/main/yt/yt/core/concurrency/unittests/scheduler_ut.cpp)

The [native context probe](draft/src/server/native_fiber_stack.rs) hands a
suspended recursive test stack to a second Linux OS thread after checking
that thread's shadow-stack status. The optimized and unoptimized builds
observe the same frame address, the receiving thread's TLS value and
ordered frame destruction on that thread. An injected active shadow
stack refuses the handoff and leaves the suspended context available
for resumption on its original thread.
Separate source, fiber and destination rounding modes check that
transfer preserves the fiber's MXCSR and x87 controls and restores
each worker's controls. The refusal probe verifies control restoration
when the source resumes the returned context.
The hosted admission probe refuses an incompatible destination before
entry. The source drops the cold capture once, and the readiness
channel closes before publishing a completion or cancellation
capability. A subsequent admitted handoff can use the same control.
The [stackless fixture](draft/build/server/tests/local_tasks_target.py)
executes generated stackless ELF artifacts without fiber switch or
bootstrap symbols. Its configuration check rejects both movable fiber
drivers when the stackful build flag is absent.

The [source fixture](draft/build/server/tests/pinned_fiber_target.py)
declares recursive scalar providers with `effects(suspends, movable)`.
`task_run_movable_fiber_i64` admits one exact zero-argument entry, and
`task_fiber_switch_worker` transfers the suspended stack once. The
driver also supports one explicit return to its original
worker with `task_fiber_return_worker`. The native gate checks worker
identities, stable stack and FLS addresses, and cleanup on the original
worker. A live FLS borrow or foreign frame prevents the return. The
compiler requires movable direct providers throughout the suspended
call chain. The scalar borrow checker tracks uses across straight-line
statements, nested blocks, and both arms of an `if`. The source fixture
reads through a shared borrow on the destination worker in the arm that
can still use it, and performs several accesses through an exclusive
borrow on the original worker before yielding. References cannot escape
or be passed to a callable. A borrow is unavailable at an `if` join when
either arm may have suspended. One non-parking call is recognized: a named
binding whose selected Linux x86-64 implementation is a safe synchronous
I64 identity. The fixture uses shared and exclusive borrows on both sides
of an identity call. It rejects the same live borrow across a timer,
including a timer evaluated as part of the identity's argument, and
rejects an ordinary arithmetic helper outside the recognized body
shape. Other calls remain potential suspension boundaries.
The [C archive fixture](draft/build/server/tests/c_import_target.py)
rejects a movable C import signature and a call to a bound C import
from a movable frame. The same archive links for synchronous callers.
The native test checks worker identities, the address and value of
task-local errno, and ordered frame destruction on the new worker.
The source fixture consumes signed integer and Boolean values after
repeated yields on both sides of the handoff. A pinned entry can use
a live stack reference after a yield and a timed sleep. The movable checker
rejects the same body, a reference dereferenced after handoff, and
an indirect callable used after handoff.
The native probes verify that each yield keeps the current owner, that
a stale source wake cannot requeue a parked destination fiber, and
that competing wakes for its current wait resume it once.
The native cancellation gate accepts a request once the shared scheduler
assigns the suspended stack to the destination. Its readiness view
stays pending through explicit cancellation and ordered destruction on
that worker. The same task-local errno remains active during cleanup.
Checked movable source frames can call the exact hosted cancellation
wait and early-return operations. The non-cancellable driver leaves
both operations inactive on either worker.
The native control can issue an owned request token for an admitted
fiber. An external thread can wait for handoff with this token and
record one cancellation across competing requesters. Settlement
before handoff or executor abort releases waiting requesters.
The source driver lends this request to a synchronous scoped callback
on a separate OS thread after admission. The scope joins the requester
and exposes the fiber's cooperative exit after cleanup. The requester
can wait specifically for return to the original worker. A request
follows the same task across the return. The native gate checks the
stale destination wake, single cancellation, FLS during cleanup,
and readiness only after cleanup. The compiler
requires an exact movable entry and rejects escaping the request borrow.
The native fast/forced wait probe makes cancellation ready after one
handoff and before either wait. The fast path keeps its dispatch
generation. The forced path yields once before rechecking readiness.
Both preserve destination ownership, task errno and cleanup order.
The source fixture uses its first cancellation wait to establish
readiness after handoff. It compares the existing fast wait with
`task_fiber_wait_cancel_forced`, which yields once when the first
observation is already ready. A pending cancellation wait parks
directly. The native probe checks the dispatch generation and the same
FLS address and value before resumption and during cleanup.
General readiness adapters, cross-executor transfers and live-state
inference remain pending.

## T15. Integrate concurrency evidence and define the release gate

The [TLA+ scheduler verification plan](plan-tla.md) defines a candidate
follow-up for [task 0012](examples/0012-scheduler-cancellation.md): relate
T08 operations to a finite protocol model and report progress separately
under explicit assumptions. TLA-04 consumes the relevant T08 operations.
TLA-05 integrates its evidence with T15. Neither a TLA+ run nor completion
of that candidate plan is a prerequisite for T15. Finite model evidence
cannot discharge a required source proof on its own.

**Implement.** Feed typed accesses, affected regions, synchronization events and callable effects into the concurrency verification path. Attach model edition, target and runtime primitive identity to evidence. Use the T04 reference for the supported finite proof fragment and validate lowered observations against its source outcome sets. Make supported proof limits explicit, including host callbacks, unbounded schedules, liveness, and target-specific assumptions. Missing required proofs produce the existing unsupported-proof diagnostic and block commit. Reused evidence depends on the relevant implementations, model, target and primitive contracts. [Formal verification boundaries](draft/adr/018-formal-verification-backends.md) · [Primitive contracts](draft/adr/040-native-primitive-contracts.md)

**Acceptance.** Add the ADR acceptance programs as SPG examples and run authoring, verify, commit, fresh import, and native build in CI. Cover positive publication and ownership examples, rejected race-prone safe programs, a failing concurrent contract with a witness, and an unsupported required proof. Run C ABI fixtures independently in optimized and unoptimized builds, including two kinds of TLS threads, both coroutine kinds, both migration paths, libc errno address preservation, and the POSIX cancellation control. The [release-evidence report](draft/docs/threads-release-evidence.md) separates implemented and tested behavior, proof coverage, trusted assumptions, and unavailable capabilities. Close T15 for Linux x86-64 only after T01–T14, the T07b integration cases, T06-ABI, T11-ABI and libc step 7. Include the mixed stackless and pinned pair and both migration paths. Distinguish hosted and independent results and keep missing required evidence open. Track optional heavy scheduling separately in T16.

The [POSIX cancellation control](draft/build/server/tests/fixtures/posix_cancel_io.c)
joins a host thread with a queued deferred cancellation. It verifies
that cleanup runs once and checks whether the byte reached the pipe or
caller before cancellation. It compares host libc with LLMLang's
direct-syscall wrappers in both optimization modes. This exercises the
boundary between thread cancellation and the I/O effect.

The [hosted atomic publication fixture](draft/build/server/tests/host_threads_target.py)
checks result contracts for a straight-line scoped child and its calling
thread over local `I64` atomics. It proves release/acquire publication,
rejects relaxed publication with an exact read-from witness, and accounts
for thread-start failure separately. The source subset uses stores of
literals or earlier named loads with optional checked I64 literal
arithmetic. Addition accepts the literal on either side. Subtraction
takes the load value on the left. The profile also supports literal
fetch-add in Relaxed, Acquire, Release, AcqRel, and SeqCst order,
Acquire, Release, AcqRel, and SeqCst fences, and checked scalar result arithmetic. It
admits at most six atomic events. The fixture checks the acquire and
release halves of AcqRel fetch-add in separate publication cases. In a
store-buffering fixture, the SeqCst fetch-add prevents both threads from
observing the initial values. The AcqRel control permits this outcome.
The SC fence fixture combines the worker's observation with one I64
observation the parent copies to a caller-owned scalar before join
returns. Two SC fences, or one SC fence paired with SC atomics on the
other thread, exclude the jointly stale result. The AcqRel controls admit
it. The fixture compares full result sets and witnesses with the
independent Python memory model and executes freshly imported builds at
O0 and O3.
The fixture also checks that a relaxed fetch-add relays a release to an
acquire and that a
same-value relaxed store between the release and the fetch-add breaks the
sequence. It also checks wrapping arithmetic and the old value returned
by fetch-add. A release fence before a relaxed flag store synchronizes
with an acquiring flag load. A release flag store synchronizes with an
acquire fence after a relaxed flag load. The fixture moves each fence to
the other side of the flag operation and identifies the stale payload's
read-from sources. The fixture checks strong compare exchange with signed
literal operands, a mismatch, and a weak spurious failure. The witness
for either failure identifies the read and shows that the comparison
contributes no write. In store buffering, failed SeqCst comparisons
participate in the total order and prevent both reads from observing the
initial values. The same test with Acquire failure ordering admits that
outcome. The worker can use a comparison's observed value
and success flag together in its result. The fixture checks that a
failed strong comparison reads the competing store and that a weak
comparison can fail while observing the expected value. The copy fixtures
preserve the precise read-from witness from an independent write, and the
model rejects a cycle in which two copies depend on each other. A
dependent store whose arithmetic can overflow rejects verification. Atomic
effects in the worker's result expression, statement-level conditional
executions, and oversized models fail closed.
A homogeneous I32 load/store case checks both signed bounds and an
explicit load-result widening to I64. The witness retains the original
32-bit observation. A literal Relaxed I32 fetch-add checks the old
value and wraps the write in both directions at the signed bounds.
The sum of two explicitly widened observations distinguishes stale
payload data after observing a publication flag. An acquire load or
acquire fetch-add that observes the release rules out that witness.
A Release fetch-add publishes to an acquiring reader. The Acquire-only
writer control retains the stale payload witness. A Release fetch-add
on the reader side also admits the stale payload. In the same publication
fixture, AcqRel fetch-add rules out stale payload in either role. The
Relaxed variants admit it in both roles. The I32 SeqCst fetch-add
fixture uses an intervening Relaxed marker store. Coherence through
that store orders the two SeqCst operations on the marker cell. The
result distinguishes the permitted AcqRel execution from the outcome
excluded by the SeqCst total order. The mixed-width control fails closed.
Paired acquire and release fences also work with homogeneous I32 and U32
cells. The fixture checks that a relaxed read of the flag connects the
two fences only in the proper source order. The signed case reports the
32-bit flag bits in the witness and sign-extends the observed value when
computing the I64 result.
Literal compare-exchange supports homogeneous I32 and U32 cells. Strong
success, unequal operands, and weak spurious failure share the bounded
comparison model. The witness records the cell-width bits and the failure
contributes no write. A worker can use a comparison's success flag to
choose between already observed values and sums of explicitly widened
values. Both projections refer to the same event. Result expressions
with atomic effects, sums widened after the addition, and executions
with more than six atomic events fail closed.
Persisted evidence pins the model profile, target, language edition, and exact
primitive providers. The native harness
runs freshly imported exports at both optimization levels and checks the
observations against the allowed model results.

**Process-case regression.** The authored task process cases run in the
[optional process-case workflow](.github/workflows/llmlang-process-cases.yml).
The [release-evidence report](draft/docs/threads-release-evidence.md#private-and-optional-evidence)
records their coverage. Required MCP I/O runs the separate POSIX control.

## T16. Stage CPU-heavy stackful scheduling

The accepted [ADR-071](draft/adr/071-heavy-fiber-scheduling.md)
defines an opt-in profile. The preparatory dispatcher work may start
without enabling the profile or changing existing scheduling behavior.
The first heavy-fiber implementation needs pinned stackful support,
not movable stacks. Profile enablement and target claims still
require an adopting edition and native evidence; this staging does
not change the existing T15 release requirements.

### T16a. Establish the shared dispatch boundary first

**Implement.** Separate ready-task selection and dispatch accounting
from the machine stack switch. Reuse the task, worker, and execution
interval identities in T08. Give each dispatch an epoch and a single
commit point for ending the interval, with explicit reasons for a
wait, voluntary yield, a requested quantum handoff, or terminal
return. Keep the existing scheduler policy and source behavior.
Use a small deterministic scheduler model to exercise permit
acquisition and release, with a fake CPU clock. Do not start a second
queue or duplicate the wait/cancellation state machine.

**Acceptance.** Existing local, movable, pinned, serialized, wait,
cancellation, and TLS/FLS regressions are unchanged. A pending
pause does not release a live permit; stale or duplicate requests
for old epochs, cancellation, and concurrent wakes cannot release
it early or twice. Release follows saved-state or terminal handoff
to the existing dispatcher.

### T16b. Implement the smallest native heavy-fiber slice

**Implement.** Use pinned Linux x86-64 fibers, one worker, one heavy
execution permit, and `uniform` round-robin. Attribute CPU time by
dispatch and insert a compiler-generated budget check at a verified
safe loop boundary. Reuse the existing pinned-fiber park/resume
path, not a second switching ABI. Reject transitive thread blocking
and scope the new handoffs to explicitly admitted code and allowed
effects.

**Acceptance.** In a production-backend fixture, A computes in a
long loop with no explicit `Yield` and B is ready on the same worker.
B runs before A completes. A later continues with its original
stack-local values, FLS, and pinned worker. Check at O0 and O3 that
an inserted handoff never crosses a forbidden effect, and that
cancellation and terminal cleanup still settle exactly once. Use a
separate controlled fixture with two T06 workers and one permit to
check that B cannot start while A's pause is pending. Replay that case
with the T13 production pool in T16c.

**Admission controls.** Validate two different ceilings. With
`max_running_heavy = 1` and `max_outstanding_heavy = 2`, park two
admitted tasks. Reject a third even though both have released their
execution permits. Admit a replacement only after one task settles.
Exercise cancellation at admission, while running and while parked.
Cleanup needs a permit. Reject zero or inconsistent limits and an
unsupported CPU quantum. On a per-thread CPU clock failure, drain or
fail explicitly at a safe boundary without granting an extra permit or
fabricating a time charge.

For the preemptible policy require a checked finite work bound from
entry and each resume or checkpoint to a permitted handoff or exit.
Exercise optimized loops and recursion. Reject an opaque unbounded helper,
an uncovered recursive edge or a cleanup path lacking that bound.
A check inside a region that forbids switching cannot establish coverage.
Validate T07b transitively and inspect checkpoint survival at O0 and O3.
Record the [hosted countdown experiment](draft/build/server/README.md#experimental-pinned-countdown)
under its exact supported shapes, clock choices and single-group scope.

### T16c. Expand policies and worker coverage

**Implement.** Add multiple permits and workers without requiring
stack migration. Add non-rotating `fifo` admission and weighted
group `fair_share` over the same ready-task selection interface.
Measure CPU-clock quanta, overrun, group service, and foreground
latency before choosing a platform default. Treat OS demotion
(`nice`, `SCHED_IDLE`), signal-based preemption, and movable stacks
as independent capabilities, not prerequisites for this rollout.

**Acceptance.** Cover FIFO order and deliberate non-rotation,
per-task round-robin and weighted shares with unequal task counts,
two simultaneous grants, affinity constraints, and foreground
capacity under load. Verify that true pause acknowledgments still
gate the transfer of a live permit, including alongside native
shutdown and cancellation. Record the measured limits rather than
claiming a hard deadline.

**Policy controls.** Reject a quantum for `fifo` and invalid group
weights. In a two-permit `fair_share` trace, account for outstanding
grants before the second choice and replace each estimate with measured
CPU time on settlement. Charge overruns and cleanup. Exclude parked
time and delegated worker CPU. Remove a group's eligible workers,
advance other groups, then restore eligibility. Verify the service floor
prevents catch-up credit while preserving prior debt. Check that work
continues on eligible workers. If OS demotion is supported, a worker
with failed priority restoration must stay out of ordinary dispatch. Record topology, clock
resolution, pause latency, throughput, overshoot, live grants, group
shares and foreground queue latency under oversubscription. State the
finite work bounds used in these experiments.
