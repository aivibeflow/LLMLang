# ADR-053 — Define threads, coroutines, and local storage

- **Status** — Proposed
- **Date** — 2026-11-30
- **Scope** — OS threads, stackless and stackful tasks, executor interfaces, suspension, cancellation, TLS, FLS, and native interoperability
- **Related decisions** — [Native ABI](019-bidirectional-native-library-abi.md) · [Program entry](032-program-package-main.md) · [Signature storage](033-function-signature-storage.md) · [Process cases](041-entry-point-process-cases.md) · [Language versions](038-composite-language-version.md) · [Primitive contracts](040-native-primitive-contracts.md) · [Ownership and memory model](052-ownership-and-memory-model.md)
- **Design sources** — [RT-10 task lifetimes](../../research/runtime-and-systems/RT-10/RESEARCH-SCENARIO-57-STRUCTURED-CONCURRENCY-AND-TASK-LIFETIMES.md) · [Async semantics](../../research/runtime-and-systems/RT-10/RESEARCH-SCENARIO-58-ASYNC-FUNCTION-TYPES-AND-SCHEDULING.md) · [Wait predicates](../../research/runtime-and-systems/RT-10/RT-10-WAIT-PREDICATES-AND-CANCELLATION-2026-11-25.md) · [Terminal settlement](../../research/runtime-and-systems/RT-10/RT-10-ASYNC-TERMINAL-SETTLEMENT-2026-11-25.md) · [RT-04 resource cancellation](../../research/language-design/RT-04/RT-04-ASYNC-RESOURCE-CANCELLATION-2026-11-25.md) · [YTsaurus scheduler API](https://github.com/ytsaurus/ytsaurus/blob/main/yt/yt/core/concurrency/scheduler_api.h) · [YTsaurus FLS](https://github.com/ytsaurus/ytsaurus/blob/main/yt/yt/core/concurrency/fls-inl.h)

## Context

An LLMLang service needs compact asynchronous computations and the ability to wait deep inside an ordinary call chain. A native C caller expects synchronous calls and per-thread `errno`. LLMLang tasks need their own error slots even when multiple tasks share a worker, or the same task resumes on a different worker. One library implementation must serve both LLMLang and its C shared-library ABI.

RT-10 separates continuation semantics from scheduler policy and demonstrates why notification, readiness, cancellation requests, and terminal cleanup need separate states. YTsaurus supplies practical precedent for stackful waits, executor switching, serialized dispatch, and context storage. This proposal supports source ports of those patterns through explicit effects and a library adapter.

## Proposal

### Execution units and suspension

| Unit | Execution and lifetime |
| --- | --- |
| OS thread | Kernel-scheduled context with its own native stack and TLS. An LLMLang thread and a libc thread created by `pthread_create` use the same substrate in the native runtime. |
| Stackless task | A launched computation whose continuation and live locals are stored in a compiler-generated frame. Within it, `await` polls a computation and may return control to the executor. |
| Stackful task (fiber) | A launched LLMLang entry with its own stack and saved machine context. A stackful wait can suspend deep in ordinary LLMLang calls. Resuming continues those frames in place. |
| Executor | A library object that admits and schedules runnable tasks. It owns scheduling policy and exposes documented placement, progress, and shutdown behavior. |

Calling an `async fn` constructs a cold, one-shot computation. Argument evaluation and capture moves occur during construction. The body starts on the first poll, either through `await` or after successful submission. A nested await within a task uses the same task identity and local context. A ready operand may complete without yielding. The executor-directed yield operation always returns control to the scheduler without promising that another task runs first.

A stackful entry and any ordinary callable that can suspend have the `suspends` effect. The effect propagates through direct calls, recursion, indirect callable types, and interface bindings. LLMLang may infer it for local definitions. A public callable that can suspend exposes it in its canonical signature. A stackless body can await a stackful task's completion or submit a stackful entry. It cannot directly call an operation with the stackful suspension effect. A stackful task can wait for the completion of a submitted stackless task. Ordinary non-suspending functions can run in either context where their call contract permits it. Mark known blocking operations at the library boundary, and require explicit offload for their use on cooperative workers unless the executor allows blocking.

The canonical signature forms are exemplified by `async (input: I64) -> I64` and `(input: I64) -> I64 effects(suspends)`. Ordinary callables keep their existing spelling. A callable type distinguishes synchronous results from cold computations and admits a synchronous provider only when its effects fit the required callable type. A suspension-capable callable cannot satisfy a non-suspending requirement. The selected canonical signature contributes to its existing signature hash and exact implementation identity. Store the signature and body using the existing SPG records. The language edition gates the new grammar and type checks. No package schema field or source-selected platform profile is introduced.

### Responsibilities

| Layer | Required work |
| --- | --- |
| Language and frontend | Check callable kinds, effects, captures, ownership, lifetimes, cross-thread transfer and boundaries with C. Define `async`, `await`, and valid suspension contexts. |
| Compiler and backend | Lower stackless frames, suspension and drop paths. Generate checked stackful park points and validate target stack-switch support. Keep diagnostics and verification evidence scoped to the accepted primitive boundary. |
| Target runtime boundary | Provide the typed machine operations required for entry on a new stack with initialized TLS, access to target TLS, and switching stackful contexts. Record their effects and target assumptions. |
| LLMLang packages | Implement thread and task lifecycles, stack ownership, join, runnable handoff, task scopes, executors, pools, completion, channels, timers, blocking offload, and synchronization. Implement TLS and FLS value lifetimes and `errno` selection using the target storage boundary. Use existing atomics and `syscalls` for publication, blocking, and wakeup. |

Use the primitive admission rule for any additional machine operation.
The project-provided C adapters and language thread API use the same
LLMLang package implementation of thread lifecycle.
[Primitive admission](034-built-in-function-prefix.md) · [Native ABI](019-bidirectional-native-library-abi.md)

The stackful backend preserves the target ABI's required register and floating-point control state, stack alignment, and unwinding rules for supported LLMLang exits. Each live fiber owns a nonrelocating stack with a guard page. Stack-growth checks or probes prevent large frame allocations from skipping the guard. Release a terminating fiber's stack only after execution has left it. The backend must diagnose an unsupported facility combination, including target hardening or instrumentation that would make a context switch invalid. Process abort and asynchronous OS termination fall outside task cleanup guarantees.

### Interface and ownership

These declarations specify the operations and callable shapes. Generic and method notation illustrates the API independently of the final source grammar.

```text
Thread.spawn(entry)                            -> Result<Thread<T>, SpawnError>
Thread.join(handle)                            -> Result<T, ThreadError>

LocalExecutor.create()                         -> Result<LocalExecutor, ExecutorError>
ThreadPool.create(worker_count: U32)            -> Result<ThreadPool, ExecutorError>
executor.shutdown(mode)                        -> Result<Unit, ExecutorError>

await task.scope(body)                         -> ScopeOutcome<T>
fiber.scope(body)                              -> ScopeOutcome<T>
scope.spawn_async(executor, computation)       -> Result<Task<T>, SpawnError>
scope.spawn_fiber(executor, entry, placement)   -> Result<Task<T>, SpawnError>
task.completion()                              -> Completion
task.cancel()                                  -> Unit
task.take_result()                             -> Result<Option<TaskOutcome<T>>, JoinError>
task.cancellation_requested()                  -> Bool
task.cancel_current()                          -> Never

await task.join()                              -> Result<TaskOutcome<T>, JoinError>
fiber.wait(completion, options)                 -> WaitOutcome
thread.wait(completion, options)                -> WaitOutcome

await task.yield_now()                          -> Unit
fiber.yield_now()                               -> Unit
await task.switch_to(executor)                  -> Result<Unit, PlacementError>
fiber.switch_to(executor)                       -> Result<Unit, PlacementError>

thread_local.with(callback)                    -> Result<R, LocalAccessError>
fiber_local.with(callback)                     -> Result<R, LocalAccessError>
```

- `Thread<T>` owns the ability to join a native thread. `Thread.spawn` takes an owned transferable entry and captures valid for the resulting thread lifetime. Join consumes the handle and acquires terminal publication after thread-owned cleanup. Dropping an unscoped thread handle relinquishes that right and the runtime retains ownership needed for the thread to finish and reclaim its resources. A scoped thread may borrow the parent only while guaranteed to join before those borrows end. A native thread entry may use an explicit executor and cannot directly suspend as a fiber. A bare coroutine wait on a worker thread must use its coroutine's wait mechanism instead of blocking that worker.
- A successful submission admits one task and gives its scope responsibility for settling it. A failed submission admits no work and drops the passed owned computation or entry once in the submitting context. The child has one affine result-taking handle. `Completion` is a shareable readiness view that delivers terminal readiness without lending or moving the result. `take_result` returns `Ok(None)` while pending, transfers the terminal result once, and reports `AlreadyJoined` after transfer. `task.join` is a stackless wait followed by result-taking under an exclusive borrow of the handle. It can report `WaitCancelled` for cancellation of the waiter. Such an interruption leaves the join right intact.
- `TaskOutcome<T>` is `Completed(T)` or `Cancelled`. Operations report domain failure through their own return type, which may be `T = Result<V, E>`. A recoverable runtime failure needs a separately specified outcome. Process faults that abort cannot publish a normal task result.
- The first scope API owns the lifetimes of children. The stackless and stackful scope forms run the parent body in its existing task and use their corresponding wait mechanism. A normal scope exit waits for all children. A failing or cancelled scope exit requests cancellation of all outstanding children, then waits for terminal cleanup. The scope preserves the parent's outcome after cleanup. A child handle tied to the scope cannot escape. Unclaimed results are dropped during scope cleanup. A child's application-level result is observable through its handle and does not implicitly select a policy for its siblings. Unscoped detachment is left outside the initial task API.
- Wait options include an optional monotonic deadline and a choice of yielding when readiness is already known. `WaitOutcome` distinguishes `Ready`, `TimedOut`, and `Cancelled` for the *waiter*. A deadline leaves the awaited task running. A wait that observes both completed readiness and an expired deadline under its registration protocol chooses readiness. A pending cancellation of the waiting task is observed before a new cancellable wait consumes a result. A synchronous thread waiter has the same deadline policy. It reports cancellation only if its wait was given an explicit cancellation token. A suspendable caller can ask to resume on a specified compatible executor. A failed placement request leaves the running context unchanged.
- The public shared promise/future adapter can expose a separately shared immutable result or explicit cloned values. It uses the same readiness protocol. This supports multiple observers without creating multiple owners of an affine result.
- `LocalExecutor` runs tasks on one declared OS thread. `ThreadPool` owns a set of workers and can schedule eligible tasks on any of them. Both can stop accepting submissions. Graceful shutdown drains admitted work and joins owned workers. Cancel-and-join shutdown requests cooperative cancellation and waits for settlement. Neither operation guarantees a deadline when tasks fail to make progress. A worker must not synchronously join its own executor.

### Wakeup, cancellation, and terminal publication

A task has one scheduler-owned execution right. The scheduler transfers it through runnable, running, waiting, cleanup, and terminal transitions. Release publication and acquire handoff protect the continuation and its local state. A ready task is dispatched at most once per opportunity. A wake is an instruction to check readiness. It may be coalesced with other wakes. A notification alone does not prove a condition object is ready.

```mermaid
stateDiagram-v2
    [*] --> Runnable: admitted
    Runnable --> Running: acquire execution right
    Running --> Runnable: yield or pending wake
    Running --> Waiting: park with registered interest
    Waiting --> Runnable: completion or cancel wake
    Running --> Cleaning: task exits
    Cleaning --> Terminal: cleanup settles and result is published
    Terminal --> [*]: handles released
```

The cleanup phase may itself wait and resume when a scope or in-flight operation needs settlement. It retains its execution identity and can use the same runnable and waiting machinery without re-entering the task body. Register readiness or a pending-wake marker before releasing the running right. A wake concurrent with the park either records the pending wake or changes the waiting task to runnable. The handoff must eliminate the lost-wake window and avoid duplicate queue ownership. Event registrations carry the identity of the task and wait instance. A delayed wake from a previous wait cannot consume a later result.

Cancellation is a monotonic request observed at declared checkpoints. It may wake a parked task. A cancellable wait reports cancellation to its caller, and running code can check the current task's request explicitly. `cancel_current` enters the compiler-supported cancellation exit for the current task without returning a domain value. It is valid in a task context, propagates only through LLMLang frames that admit that exit, and cannot cross the C boundary. A stackful task resumes and propagates that exit through its frames. Stackless cleanup consumes or drops the saved state once. A normal return can still win if cancellation was merely requested and no cancellation exit was taken. Cancellation during cleanup is recorded without discarding required cleanup. An already completed operation may have observable effects, such as a partial write. A cancellation acknowledgment for foreign work does not release borrowed memory or handles until the matching invocation has settled. A task with no checkpoints can delay cancellation indefinitely. [Cancellation and raw read](../../research/runtime-and-systems/RT-10/RT-10-LIBC-SYSCALL-CANCELLATION-2026-11-25.md) · [Invocation-specific settlement](../../research/runtime-and-systems/RT-10/RESEARCH-SCENARIO-129-CANCELLATION-AND-INVOCATION-EVIDENCE.md)

There is no language-wide fairness or latency guarantee. A serialized executor runs at most one execution interval at a time. Other tasks may run as soon as the current task suspends. A lock or permit can protect a larger region under its own lifetime rules. A library can publish a scheduling bound with its eligibility and progress assumptions. [RT-10 scheduler fairness](../../research/runtime-and-systems/RT-10/RESEARCH-SCENARIO-94-SCHEDULER-FAIRNESS-AND-LIVENESS.md)

### Execution attribution boundaries

The runtime assigns a stable task identity and records the owning scope
at admission. Identity and scope remain available while the task or any
of its tracked operations still need settlement. Reusing a task or scope
slot must not cause an old operation to resolve to a new owner. Nested
await within one task retains its identity. Spawn creates a new identity.

Use the common dispatcher boundary to identify the start and end of each
task execution interval on a single worker. Both continuation backends
use this boundary, including intervals that run cleanup. A subsequent
dispatch can run on a different worker under the same task identity.
Wait time between intervals is outside those execution intervals.

When the runtime delegates tracked blocking work, carry the initiating
task and scope identity plus a unique invocation identity to the worker
and back with the result. The worker retains its own execution context.
A cancellation request or acknowledgment is distinct from the matching
terminal disposition of the invocation. Keep the association until that
disposition is recorded. This is runtime metadata shared by both
continuation backends. Resource metrics, quotas, limit enforcement, and
public policy APIs are separate design work. [Task-switch
accounting](../../research/runtime-and-systems/RT-26/RT-26-TASK-SWITCH-ACCOUNTING-2026-11-25.md) ·
[Cancellation accounting](../../research/runtime-and-systems/RT-26/RT-26-CANCELLATION-ACCOUNTING.md)

### Placement and migration

Local tasks and default fibers are bound to an owning OS thread. A transfer-eligible stackless task can move to a compatible worker between execution intervals. The compiler checks queued captures, live state at suspension, and outstanding references, resources and destructors. A thread-affine value eliminates eligibility when its lifetime spans the transfer. A permitted move preserves stable storage for address-sensitive state and FLS.

The target design also supports explicitly movable fibers on a backend that validates stack transfer. Prove the transfer requirements at each eligible park across the entire suspended LLMLang call chain. The stack allocation and internal addresses remain fixed. A live foreign frame, thread-bound borrow, thread-affine lock guard, or unaudited callable that can suspend prevents a movable entry from being admitted. A pinned fiber can switch to a different queue on its own thread. A requested switch to an executor requiring another thread returns a placement error. Publish placed task support per target. Linux x86-64 starts with pinned fibers. Cross-thread stack transfer is a separate capability and acceptance gate.

### TLS, FLS, and libc

| Storage | Owner and identity | Access and reclamation |
| --- | --- | --- |
| TLS | An OS thread. The same key can resolve to different storage on different threads. | The native library uses the target TLS ABI. Initialize TLS before LLMLang or C startup code can use it. Destroy runtime-owned values on the same thread before publishing normal thread completion. An externally created host thread uses the host loader's TLS and lifecycle hooks where required. |
| FLS | A task, whether stackless or stackful. Nested calls and awaited computations in that task share it. A spawned child starts with its own storage. | Slots remain address-stable through suspensions and eligible migration. The scheduler installs the active task pointer in native TLS before each execution interval and restores the prior pointer after leaving it. Complete FLS destruction in the task context before terminal publication. |

The library provides `ThreadLocal<T>` and `FiberLocal<T>` with scoped safe access. A fiber lookup outside a task reports absence. Local-slot operations lending a reference use a non-suspending callback and forbid escape, conflicting reentry and cross-context access. User values initialize on first successful access and settle once, in reverse order of successful initialization, at normal exit. They cannot be initialized again during local storage teardown. Scoped access diagnoses a key that is initializing, borrowed incompatibly, or unavailable during teardown. Selected tracing or diagnostic metadata may use a separate explicitly propagated context. Ordinary FLS is private to the task.

The shared libc accessor is a dedicated operation. Reserve a stable, initialized C `int` slot in each thread and each task context. `__errno_location()` returns the current task's slot if installed, or the current thread's slot otherwise. Lookup has neither lazy heap allocation nor a scheduler transition. `errno` itself is not inherited on spawn. Successful `read` and `write` preserve it. A failure converts raw `-errno` to the positive code in the active slot and returns the function's prescribed error result. Both LLMLang and the C adapter use the same LLMLang implementation and slot selector. Record runtime-provider identity in the native build and verify that the executable and its shared library resolve to one runtime context owner. A hosted loader and an independent native startup path each need TLS initialization tests.

```mermaid
flowchart LR
    A["LLMLang libc call"] --> S["Shared errno accessor"]
    B["C call through libc.so"] --> S
    S --> C{"Active task in worker TLS?"}
    C -->|yes| F["Stable errno in task FLS"]
    C -->|no| T["Errno in OS-thread TLS"]
```

Synchronous calls into C and their callbacks stay in the originating execution interval. A live C call chain cannot cross a yield, park, or migration. A foreign pointer to `errno` may only be used within the originating live context. Publish a generated C header whose optimizer annotations match the context-dependent lookup. Binary compatibility with clients built using another libc's headers or TLS assumptions needs its own evidence. When a blocking operation is explicitly delegated to another worker, the worker captures its error with the result before returning it. The caller applies any required update to its own context's `errno`. A foreign library that uses a different libc supplies its own error-access contract.

### Program entry and process cases

The ordinary `main` binding keeps the synchronous signatures specified
by ADR-032, `() -> ExitStatus` and `(args: LaunchArgs) -> ExitStatus`.
The server rejects an `async` or `effects(suspends)` implementation
as the ordinary entry point. Startup does not implicitly create an
executor or adapt either callable kind to `main`. The direct-entry
startup mode remains governed by its own ABI and has no process-case
attachment under this proposal.

A synchronous `main` can enter an executor through an explicit,
non-suspending runtime call. That call drives work on the calling thread
or waits for other workers to make progress. It cannot block the only
worker needed to execute the task being joined. When `main` waits on
structured work, its scope settles before the terminal outcome becomes
available to `main`. Cancellation of that work is a task outcome.
Application code explicitly maps that outcome to an `ExitStatus` and
any output it promises. The runtime reserves no process exit code
for task cancellation.

A `process_case` attaches only to the provided or public contract of
the exact selected ordinary `main` binding under ADR-041. The task
entry, its callable contract, and a caller's required contract do not
accept a process case. The case observes process input, outputs, and
exit using the existing bounds and permission rules. A harness timeout
is a process-case failure. It is not a task cancellation signal or
evidence that task cleanup ran. Passing process cases still give finite
process evidence. Report it separately from formal results. [Entry
binding](032-program-package-main.md) · [Process-case execution](041-entry-point-process-cases.md)

### Porting library code

A YTsaurus adapter can expose invokers, promises, and wait combinators over these operations. `WaitFor` selects a fiber wait with a forced yield, `WaitForFast` permits the ready path, and `SwitchTo` selects the continuation executor with the placement rules above. The invoker contract distinguishes serialized execution intervals from exclusive access across a wait. Foreign C++ callbacks that must suspend need a source port through the wait boundary or a bridge that completes a promise from the original runtime. [YTsaurus invokers](https://github.com/ytsaurus/ytsaurus/blob/main/yt/yt/core/actions/invoker.h) · [YTsaurus scheduling tests](https://github.com/ytsaurus/ytsaurus/blob/main/yt/yt/core/concurrency/unittests/scheduler_ut.cpp)

## Alternatives and consequences

A stackless-only runtime would require suspension-aware lowering through the deepest call paths. Stackful-only execution would make routine asynchronous work reserve stacks and would introduce more target dependencies. Supporting both costs two continuation backends. Sharing executor, wait, and completion semantics gives them one cancellation and local-storage contract. Thread-local `errno` alone would let one fiber overwrite another's value. Keeping an address-stable task slot also supports synchronous C callers inside a fiber.

## Acceptance examples

Use deterministic barriers, readiness markers, or a controlled test executor in place of timing assumptions. Author LLMLang examples as SPG packages. Compile C ABI fixtures separately.

| Example | Observable success criterion |
| --- | --- |
| Thread entry, TLS and join | Start workers through LLMLang and `pthread_create`. Compare stable addresses of concurrently live TLS slots, transfer a result through join, and observe local cleanup before either join succeeds. |
| Deep fiber | Park at the bottom of an ordinary recursive call chain. Resume with intact per-frame data, then exercise cancellation from the same depth. Verify normal or cancellation cleanup in the specified order, with no duplicate destructor. |
| Stackless and stackful interoperability | On one executor, each coroutine kind waits for the other in separate acyclic fixtures. Test ready-fast, forced yield, timeout without target cancellation, and completion observation without result ownership transfer. Verify a synchronous thread can wait for the same completion. |
| Racing wake and cancel | Force readiness before registration, during the park handoff, and after it. Duplicate notifications and a stale wait identifier do not duplicate execution. Repeated cancellation during cleanup records one terminal cancellation after cleanup. A late foreign acknowledgment cannot release a newer invocation. |
| Serialized executor and scope | Verify that task B can run while A waits, with no simultaneous execution intervals. Exit a scope normally and with cancellation and confirm children settle before borrowed values are released. |
| Shared libc with FLS | Interleave a stackless and stackful task on one thread. Use the same production shared object to return `EBADF` and `EAGAIN`. Confirm LLMLang and a separately built C callback observe each task's own value and address. Outside both, an ordinary C thread and the original worker observe their independent TLS slots. |
| Migration and affinity | Force a transferable stackless task to resume on a different observed worker while its FLS address and value remain stable. Run the equivalent deep-stack case for each backend claiming movable fibers. Reject an ineligible live borrow or foreign frame and exercise the placement error for a pinned task. |
| POSIX and YTsaurus boundary controls | Compare a raw syscall with the libc cancellation-point fixture. Port a source-level callback that waits deep in the call chain, switches executor, then completes or cancels. Compare readiness, executor identity, FLS and cleanup order with the reference behavior. |
| Execution attribution | Trace paired dispatch boundaries for two interleaved tasks including cleanup. Move one task between workers and verify stable task and scope identities. Delegate a blocking call and verify that acknowledgment leaves its invocation pending until the matching terminal result. |
| Process cases for task-driven programs | Run an ordinary synchronous `main` with separate cases for normal task completion and structured task cancellation. Check cleanup output before the application-selected exit in the cancellation case. Reject direct async and stackful-suspending `main` bindings and process cases attached to task contracts. A harness timeout fails the case without marking task cancellation as observed. |
| Build and verification | Run supported fixtures with optimization on and off, observe the real C ABI exports and TLS behavior, and inspect the stack-switch boundary. The report identifies unchecked target facilities and matches assumptions to the runtime implementation identities. A missing required proof produces an unsupported-proof diagnostic. |

The shared-libc fixture records the following trace using scheduler
barriers and a C callback compiled against the generated header.

```text
worker 0 outside a task       record TLS slot and a sentinel value
worker 0 enters stackless A   read(-1, buffer, 1), observe EBADF and address a
worker 0 enters stackful B    read(empty_nonblocking_pipe, buffer, 1),
                              observe EAGAIN and address b
worker 1 resumes A            callback observes address a and EBADF
worker 0 resumes B            callback observes address b and EAGAIN
worker 0 outside a task       observe original TLS slot and sentinel
```

Keep the pipe writer open so the second call reports `EAGAIN` rather
than end of file. Verify `a != b` and both addresses differ from the
worker's TLS slot. Keep A and B alive until the address comparisons
complete. The initial pinned-fiber build uses this same trace with
stackless A as the migrating task. A backend claiming movable fibers
also runs a variant where B migrates while its nested LLMLang frames
remain live.
