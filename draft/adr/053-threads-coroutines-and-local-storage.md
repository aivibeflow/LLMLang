# ADR-053 — Threads, coroutines, local storage and CPU-heavy tasks

- **Status** — Accepted design
- **Source decisions** — [ADR-053](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/053-threads-coroutines-and-local-storage.md) · [ADR-071](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/071-heavy-fiber-scheduling.md)

## Decision

### Execution units and suspension

| Unit | Execution and lifetime |
| --- | --- |
| OS thread | Kernel-scheduled context with its own native stack and TLS. An LLMLang thread and a libc thread created by `pthread_create` use the same substrate in the native runtime. |
| Stackless task | A launched computation whose continuation and live locals are stored in a compiler-generated frame. Within it, `await` polls a computation and may return control to the executor. |
| Stackful task (fiber) | A launched LLMLang entry with its own stack and saved machine context. A stackful wait can suspend deep in ordinary LLMLang calls. Resuming continues those frames in place. |
| Executor | A library object that admits and schedules runnable tasks. It owns scheduling policy and exposes documented placement, progress, and shutdown behavior. |

Calling an `async fn` constructs a cold, one-shot computation. Argument evaluation and capture moves occur during construction. The body starts on the first poll, either through `await` or after successful submission. A nested await within a task uses the same task identity and local context. A ready operand may complete without yielding. The executor-directed yield operation always returns control to the scheduler without promising that another task runs first.

A stackful entry and any ordinary callable that can suspend have the `suspends` effect. The effect propagates through direct calls, recursion, indirect callable types, and interface bindings. LLMLang may infer it for local definitions. A public callable that can suspend exposes it in its canonical signature. A stackless body can await a stackful task's completion or submit a stackful entry. It cannot directly call an operation with the stackful suspension effect. A stackful task can wait for the completion of a submitted stackless task. Ordinary non-suspending functions can run in either context where their call contract permits it. Every stackless and stackful coroutine must exclude inline `thread_block` throughout its execution intervals, regardless of executor or worker allocation. Apply [ADR-070](070-scheduling-effect-contracts.md) transitively to calls, bindings, callbacks, and cleanup. Ordinary synchronous OS-thread execution may block when its contract and progress rules allow it.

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

The names below denote ordinary functions, not receiver methods. These
are abstract API shapes. They do not introduce name overloading or infer
effect changes from the call. A concrete edition chooses the matching
typed profile for each execution context.

```text
SpawnThread(entry)                            -> Result<Thread<T>, SpawnError>
CreateLocalExecutor()                         -> Result<LocalExecutor, ExecutorError>
CreateThreadPool(worker_count: U32)            -> Result<ThreadPool, ExecutorError>
Shutdown(executor, mode)                      -> Result<Unit, ExecutorError>

TaskScope(body)                              -> ScopeOutcome<T>
FiberScope(body)                             -> ScopeOutcome<T>
SpawnAsync(scope, executor, computation)       -> Result<Task<T>, SpawnError>
SpawnFiber(scope, executor, entry, placement)  -> Result<Task<T>, SpawnError>
GetCompletion(handle)                        -> Completion
RequestCancel(task)                          -> Unit
CancellationRequested()                     -> Bool
CancelCurrent()                              -> Never

WaitUntilSet(completion, options)             -> WaitOutcome
WaitFor(result_source, options)                -> WaitResult<R>
WaitForFast(result_source, fast_options)       -> WaitResult<R>
BlockingWait(completion, options)             -> WaitOutcome
BlockingGet(result_source, options)            -> WaitResult<R>
take_result(owner)                            -> Result<Option<R>, TakeResultError>

Yield()                                      -> Unit
SwitchTo(executor)                           -> Result<Unit, PlacementError>
WithThreadLocal(key, callback)                -> Result<R, LocalAccessError>
WithFiberLocal(key, callback)                 -> Result<R, LocalAccessError>
```

- A successful submission admits one task and makes the scope responsible
  for settlement. On failure it admits no work and drops the owned input
  once in the submitting context. A native thread's entry and captures
  must be transferable and valid for the resulting thread lifetime. A
  scoped thread may borrow enclosing values only if it settles before
  those borrows end. Dropping an unscoped thread handle relinquishes the
  result right; the runtime still owns the resources needed to finish and
  reclaim the thread. A C `pthread_join` adapter retains POSIX semantics
  and is not renamed by this API.
- `Completion` is a shareable, read-only view of terminal readiness. It
  can outlive a claim of the result, subject to the owning scope's
  lifetime. It carries no authority to take the result or request target
  cancellation. For a thread or task it becomes ready only after required
  cleanup. `Ready` acquires that terminal publication. In the memory
  model, the earlier notation `WaitFor(<future>)` denotes that acquire
  observation, not a requirement to take the result.
- Each task has one affine result-taking handle. `take_result` never
  waits or implicitly requests cancellation. Under exclusive access it
  returns `Ok(None)` while pending, moves the terminal outcome once, and
  reports `AlreadyTaken` on a later attempt. Taking a ready result also
  acquires its publication. The thread result profile follows the same
  rule where it exposes a unique owned outcome. Keep result ownership and
  runtime thread reclamation separate.
- A task result is `TaskOutcome<T> = Completed(T) | Cancelled`.
  Application-level failure can be a `Result` inside `T`; a process
  fault that aborts cannot publish a normal task result.
- Both scope forms run the parent body in the existing task. Normal scope
  exit waits for all admitted children. A failing or cancelled parent
  requests cancellation of outstanding children and still waits for
  terminal cleanup. Later cancellation cannot interrupt this mandatory
  settlement. Preserve the parent's original outcome; drop unclaimed
  results during scope cleanup. A child's application-level result does
  not itself cancel siblings. Tied child handles and borrowed child
  state cannot escape the scope. Unscoped task detachment is out of scope.
- `LocalExecutor` runs on one declared OS thread. `ThreadPool` owns
  workers and schedules eligible tasks on them. Shutdown closes admission,
  then either drains or requests cancellation and settles admitted work
  before reclaiming workers. Neither mode guarantees a deadline without
  progress; a worker cannot block waiting for its own executor to stop.

### Waiting, result observation, and executor selection

| Operation | Observable meaning |
| --- | --- |
| `WaitUntilSet` | Observe readiness without borrowing, copying, or moving the result. Return `Ready`, `TimedOut`, or `WaitCancelled`. The latter two describe the waiter, not the target. |
| `WaitFor` | Wait for readiness and then obtain a result under the source's declared access mode. Report `Ready(R)`, `TimedOut`, or `WaitCancelled`; report `AlreadyTaken` for an already claimed unique result. |
| `WaitForFast` | Same result and cancellation rules as `WaitFor`, but do not reschedule if readiness is already known and the wait succeeds. Resume on the current executor if suspension is needed; do not combine this fast form with an explicit destination. |
| `BlockingWait`, `BlockingGet` | Explicitly block an eligible OS-thread caller. The former observes readiness and the latter obtains the result with the same access rules as `WaitFor`. The blocking profiles are not callable from a coroutine. |
| `Yield`, `SwitchTo` | Yield schedules another interval on the current executor without promising fairness. SwitchTo schedules it on an eligible destination or returns a placement error while leaving the source context unchanged. |

For a shared result, the source must support stable shared access or
produce an explicitly copyable or cloned result. For a unique result,
the waiting operation requires exclusive access to the result-taking
handle and takes it only after readiness wins. Its timed-out or
cancelled waiter leaves the ownership right intact. A read-only
`Completion` cannot be used to call a result-taking operation. A
borrowed result cannot outlive its shared source.

Inside a stackless task, an ordinary wait uses its asynchronous
suspension mechanism; inside a stackful fiber it parks the fiber.
Neither path blocks the worker. A synchronous caller uses the explicit
blocking API or an executor entry operation that drives work, not an
implicit change of strategy. Reject any path that may block its OS
thread during coroutine execution. A synchronous executor worker also cannot block if its own
progress is required by the awaited work. Do not promise general
deadlock detection.

For a blocking operation needed by a coroutine, explicitly submit it to
an eligible native thread and wait through a coroutine-aware completion.
An unready completion parks the coroutine, not its worker. The offload
may not fall back to running the blocking body inline. The native worker
captures the result and any associated error before publishing completion.

Use a monotonic deadline for the wait. The ordinary suspendable
`WaitFor` and `WaitUntilSet` may select a compatible resuming executor
and a force-yield policy; the default coroutine path reschedules even
when already ready, while the fast form above does not. Validate
destination eligibility before using it. A pinned fiber can change
queues on its owning thread; moving to another thread requires the
existing transfer rules. A failed placement neither changes the
current context nor consumes a result.

Arbitrate simultaneous conditions at the wait-registration boundary:
for a cancellable wait, an observed request to cancel the waiter wins
over readiness, and readiness wins over a simultaneously observed
expired deadline. Neither timeout nor waiter cancellation requests
target cancellation by default. A task that settled with a cancelled
outcome is nonetheless ready; only result observation reports that
target outcome. A synchronous thread wait is cancellable only with an
explicit cancellation capability. Mandatory scope settlement is not a
cancellable user wait.

YTsaurus distinguishes readiness-only `WaitUntilSet` from result-returning
`WaitFor` and `WaitForFast`; the latter skips rescheduling on readiness.
It also permits a blocking strategy inside a fiber and tests propagation
from a cancelled waiting fiber into the awaited future. LLMLang reuses the
names and readiness distinction, not those two behaviors. Unlike the
YTsaurus readiness API, LLMLang reports the wait outcome explicitly.
[YTsaurus scheduler API](https://github.com/ytsaurus/ytsaurus/blob/main/yt/yt/core/concurrency/scheduler_api.h) · [YTsaurus wait and cancellation tests](https://github.com/ytsaurus/ytsaurus/blob/main/yt/yt/core/concurrency/unittests/scheduler_ut.cpp)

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

Cancellation is a monotonic request observed at declared checkpoints. It may wake a parked task. A cancellable wait reports cancellation to its caller, and running code can check the current task's request explicitly. `CancelCurrent` enters the compiler-supported cancellation exit for the current task without returning a domain value. It is valid in a task context, propagates only through LLMLang frames that admit that exit, and cannot cross the C boundary. A stackful task resumes and propagates that exit through its frames. Stackless cleanup consumes or drops the saved state once. A normal return can still win if cancellation was merely requested and no cancellation exit was taken. Cancellation during cleanup is recorded without discarding required cleanup. An already completed operation may have observable effects, such as a partial write. A cancellation acknowledgment for foreign work does not release borrowed memory or handles until the matching invocation has settled. A task with no checkpoints can delay cancellation indefinitely. [Cancellation and raw read](../../research/runtime-and-systems/RT-10/RT-10-LIBC-SYSCALL-CANCELLATION-2026-11-25.md) · [Invocation-specific settlement](../../research/runtime-and-systems/RT-10/RESEARCH-SCENARIO-129-CANCELLATION-AND-INVOCATION-EVIDENCE.md)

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
attachment under this decision.

A synchronous `main` can enter an executor through an explicit,
non-suspending runtime call. That call drives work on the calling thread
or waits for other workers to make progress. It cannot block the only
worker needed to execute the awaited task. When `main` waits on
structured work, its scope settles before the terminal outcome becomes
available to `main`. Cancellation of that work is a task outcome.
Application code explicitly maps that outcome to an `ExitStatus` and
any output it promises. The runtime reserves no process exit code
for task cancellation.

A `process_case` attaches only to the provided or public contract of
the exact selected ordinary `main` binding under ADR-032. The task
entry, its callable contract, and a caller's required contract do not
accept a process case. The case observes process input, outputs, and
exit using the existing bounds and permission rules. A harness timeout
is a process-case failure. It is not a task cancellation signal or
evidence that task cleanup ran. Passing process cases still give finite
process evidence. Report it separately from formal results. [Entry
binding](032-program-package-main.md) · [Process-case execution](032-program-package-main.md#executable-process-cases)

### Porting library code

A YTsaurus adapter can expose invokers, promises, and wait combinators over these operations. `WaitFor` selects a fiber wait with a forced yield, `WaitForFast` permits the ready path, and `SwitchTo` selects the continuation executor with the placement rules above. The invoker contract distinguishes serialized execution intervals from exclusive access across a wait. Foreign C++ callbacks that must suspend need a source port through the wait boundary or a bridge that completes a promise from the original runtime. [YTsaurus invokers](https://github.com/ytsaurus/ytsaurus/blob/main/yt/yt/core/actions/invoker.h) · [YTsaurus scheduling tests](https://github.com/ytsaurus/ytsaurus/blob/main/yt/yt/core/concurrency/unittests/scheduler_ut.cpp)

## Alternatives and consequences

A stackless-only runtime would require suspension-aware lowering through the deepest call paths. Stackful-only execution would make routine asynchronous work reserve stacks and would introduce more target dependencies. Supporting both costs two continuation backends. Sharing executor, wait, and completion semantics gives them one cancellation and local-storage contract. Thread-local `errno` alone would let one fiber overwrite another's value. Keeping an address-stable task slot also supports synchronous C callers inside a fiber.

### Worked example: count records on two shards

Given two independent shards, submit one count per shard before waiting for
either result. Each operation owns its input and returns a count; no worker
writes to a shared accumulator. The examples below describe the accepted
typed profiles, not final source grammar or runnable fixtures. In particular,
`move ||`, `&mut`, and the closure notation illustrate owned captures,
exclusive access, and scope bodies.

In this example, `Report` is the application type
`Result<U64, CountError>`. `CountBlocking(shard)` performs blocking I/O and
returns a `Report`. `BeginCount(shard)` starts the same request without
blocking and provides a unique result source containing a `Report`. I/O
failures are values in that result. The request service owns the in-flight
state until settlement. It holds no borrowed caller state, and dropping
its result source does not implicitly cancel the I/O. The application helper `SumCounts(x, y)`
selects the first error in shard order (A, then B) or returns a checked sum.
The following adapters only match values; they never wait, request
cancellation, or implicitly abort.

```text
fn CountFromWait(wait: WaitResult<Report>) -> Report {
    match wait {
        Ready(report) => return report;
        TimedOut      => return Err(DeadlineExpired);
        WaitCancelled => return Err(WaiterCancelled);
        AlreadyTaken  => return Err(ResultAlreadyTaken);
    }
}

fn CountFromTaskWait(wait: WaitResult<TaskOutcome<Report>>) -> Report {
    match wait {
        Ready(Completed(report)) => return report;
        Ready(Cancelled)         => return Err(ChildCancelled);
        TimedOut                 => return Err(DeadlineExpired);
        WaitCancelled            => return Err(WaiterCancelled);
        AlreadyTaken             => return Err(ResultAlreadyTaken);
    }
}
```

#### Two OS threads

```text
fn TotalOnThreads(a: Shard, b: Shard) -> Report {
    let mut a_thread = match SpawnThread(move || CountBlocking(a)) {
        Ok(handle) => handle;
        Err(error) => return Err(SpawnFailed(A, error));
    };
    let mut b_thread = match SpawnThread(move || CountBlocking(b)) {
        Ok(handle) => handle;
        Err(error) => {
            discard BlockingGet(&mut a_thread, NoDeadline);
            return Err(SpawnFailed(B, error));
        }
    };

    let x = CountFromWait(BlockingGet(&mut a_thread, NoDeadline));
    let y = CountFromWait(BlockingGet(&mut b_thread, NoDeadline));
    return SumCounts(x, y);
}
```

`NoDeadline` here also supplies no cancellation capability. The caller is
an eligible OS thread outside any executor that the producers need. Both
native threads can block in the I/O library; the caller explicitly blocks
when taking their results. If the second launch fails, this caller still
waits for the first thread before reporting the launch error.

#### Two stackless tasks

```text
async fn CountAsync(shard: Shard, options: WaitOptions) -> Report {
    let mut reply = BeginCount(shard);
    return CountFromWait(await WaitFor(&mut reply, options));
}

async fn TotalOnStackless(pool: ThreadPool, a: Shard, b: Shard,
                          options: WaitOptions) -> ScopeOutcome<Report> {
    return await TaskScope(async |scope| {
        let mut ta = match SpawnAsync(scope, pool, CountAsync(a, options)) {
            Ok(handle) => handle;
            Err(error) => return Err(SpawnFailed(A, error));
        };
        let mut tb = match SpawnAsync(scope, pool, CountAsync(b, options)) {
            Ok(handle) => handle;
            Err(error) => return Err(SpawnFailed(B, error));
        };

        let x = CountFromTaskWait(await WaitFor(&mut ta, options));
        let y = CountFromTaskWait(await WaitFor(&mut tb, options));
        return SumCounts(x, y);
    });
}
```

Calling `CountAsync` constructs a cold computation. Each successful
`SpawnAsync` admits a child. At a pending `await`, the task saves live state
and its continuation in its frame and releases the worker. A suspendable
helper on this path must expose an asynchronous computation for its caller
to await.

#### Two stackful fibers

```text
fn ReceiveCount(shard: Shard, options: WaitOptions)
    -> Report effects(suspends)
{
    let mut reply = BeginCount(shard);
    return CountFromWait(WaitFor(&mut reply, options));
}

fn CountFiber(shard: Shard, options: WaitOptions)
    -> Report effects(suspends)
{
    return ReceiveCount(shard, options);
}

fn TotalOnFibers(executor: LocalExecutor, a: Shard, b: Shard,
                 options: WaitOptions)
    -> ScopeOutcome<Report> effects(suspends)
{
    return FiberScope(|scope| {
        let mut ta = match SpawnFiber(scope, executor,
                                  move || CountFiber(a, options), Pinned) {
            Ok(handle) => handle;
            Err(error) => return Err(SpawnFailed(A, error));
        };
        let mut tb = match SpawnFiber(scope, executor,
                                  move || CountFiber(b, options), Pinned) {
            Ok(handle) => handle;
            Err(error) => return Err(SpawnFailed(B, error));
        };

        let x = CountFromTaskWait(WaitFor(&mut ta, options));
        let y = CountFromTaskWait(WaitFor(&mut tb, options));
        return SumCounts(x, y);
    });
}
```

`WaitFor` in `ReceiveCount` parks the whole fiber. It releases the worker
while preserving both call frames. On a one-thread executor the requests
can overlap, but the fibers do not execute simultaneously. A backend with
validated movable fibers can use the same call chain on a compatible pool
when every suspension point and live frame permits transfer. A blocking
foreign I/O call would still block the worker, so these fibers use the
nonblocking request source.

Both task examples reuse equivalent wait options (no explicit destination).
An application error returned as a value is a normal scope exit in these
examples. The scope still settles all admitted children, including when a
second submission fails or a wait times out. A timeout is not a bound on
scope completion. `WaitCancelled` reports interruption of the caller's
wait; `Ready(Cancelled)` reports a child that has already settled. The
example maps those cases to different application errors. A caller that
wants to cancel its own task instead uses `CancelCurrent`, and scope
settlement still runs before its terminal publication.

## Acceptance examples

Use deterministic barriers, readiness markers, or a controlled test executor in place of timing assumptions. Author LLMLang examples as SPG packages. Compile C ABI fixtures separately.

| Example | Observable success criterion |
| --- | --- |
| Thread entry, TLS and completion | Start workers through LLMLang and `pthread_create`. Compare stable addresses of concurrently live TLS slots and observe cleanup before result-taking or the POSIX join succeeds. |
| Equivalent two-shard count | Admit both producers before releasing either response using a controlled test source. Observe the same checked sum for OS threads, stackless tasks, and stackful fibers. Show that a second request can progress while the first coroutine waits on the only worker; distinguish a timed-out or cancelled waiter from a settled cancelled child. |
| Deep fiber | Park at the bottom of an ordinary recursive call chain. Resume with intact per-frame data, then exercise cancellation from the same depth. Verify normal or cancellation cleanup in the specified order, with no duplicate destructor. |
| Stackless and stackful interoperability | On one executor, each coroutine kind waits for the other in separate acyclic fixtures. Compare fast readiness with forced yield, deadline without target cancellation, and readiness without result transfer. Cancel one waiter while a second still observes completion and the owner takes the result once. Test simultaneous waiter cancellation, readiness and deadline. Verify native-thread blocking and explicit offload. Reject inline blocking from both coroutine kinds, including through an indirect call or cleanup, and reject blocking a worker needed by the producer. |
| Racing wake and cancel | Force readiness before registration, during the park handoff, and after it. Duplicate notifications and a stale wait identifier do not duplicate execution. Repeated cancellation during cleanup records one terminal cancellation after cleanup. A late foreign acknowledgment cannot release a newer invocation. |
| Serialized executor and scope | Verify that task B can run while A waits, with no simultaneous execution intervals. Exit a scope normally and with repeated cancellation; neither cancellation interrupts mandatory settlement or permits borrowed values to be released before children finish cleanup. |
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

## CPU-heavy stackful tasks

### Context and decision

A stackful task can keep a worker busy indefinitely without calling
`Yield`, waiting, or initiating a kernel entry. A pool of such tasks
can starve short callbacks even when no thread is blocked. Blocking
I/O and blocking foreign calls are separate. The inline `thread_block`
ban applies to all stackless and stackful coroutines, not only heavy
fibers. Use coroutine-aware I/O or explicitly delegate the blocking
operation to a native thread and park the coroutine while it is pending.

Add an **opt-in heavy executor** for explicitly admitted CPU-heavy
stackful work. Its scheduler limits live **execution permits**,
independently of the number of native workers, and selects eligible
ready tasks using a configurable policy and CPU quantum. Start with
pinned fibers and compiler-inserted safe points on Linux x86-64.
A fiber resumes on the worker to which it is pinned; that worker can
run other eligible tasks while the fiber is parked. Reserve workers
outside the heavy dispatch set when foreground work needs its own
capacity. A permit does not allocate a physical core, regulate other
executors, or guarantee a foreground deadline.

#### Configuration and admission

These are logical runtime types, not new grammar, package schema, or
SPG identity inputs. Configuration is fixed for the initial executor
lifetime.

| Field | Type and default | Meaning |
| --- | --- | --- |
| `max_running_heavy` | Required positive `U32` | Executor-wide ceiling on live heavy execution permits, not a thread count or OS CPU quota. |
| `max_outstanding_heavy` | Required positive `U32`, at least `max_running_heavy` | Bounds admitted but unsettled tasks, including runnable, parked, waiting, running, and cleaning up. Waiting in the queue does not hold a CPU permit. |
| `policy` | `uniform` (default), `fifo`, or `fair_share` | Selection and rotation policy. |
| `quantum_cpu_time` | Positive duration in CPU nanoseconds, required for `uniform` and `fair_share` | Nominal CPU budget for one dispatch. Reject it for `fifo`, which does not rotate on a timer. Publish the supported duration range and clock resolution. |
| `group_weights` | Optional map from registered group IDs to positive `U32` weights; default weight 1 | Only valid with `fair_share`. Assign the group from an executor-authorized scope or tenant. A task may not choose a new identity or weight to claim more service. |
| `worker_cpu_policy` | `unchanged` (default), `nice(value)`, or `sched_idle` | Target-specific worker priority, not a way to suspend a fiber, supply an execution permit, or enforce a deadline. |

Use the ordinary `SpawnFiber` and scope ownership rules. Classify the
task and resolve its group before admission. Reject invalid or
unsupported configuration, incompatible entry or placement, and
exhausted admission capacity without admitting work. Do not silently
run it in the foreground pool or block the submitting thread. An
executor may offer a separate coroutine-aware wait for capacity.

The strict limit applies to work classified as heavy **before it
starts**. Sampling CPU use on ordinary workers can report starvation;
it cannot make an already running interval count retroactively. The
initial backend does not auto-promote a live pinned fiber. Any later
promotion must occur at an eligible safe boundary with a new admission
decision respecting effects, placement, and ownership.

#### Execution permits and task lifecycle

A scheduler authority atomically accounts for each grant and release.
A permit records an executor, task, worker, and unique dispatch epoch.
The running limit counts grants in flight and running intervals,
including intervals with a pending pause or cancel request.
Only one dispatch epoch for a task may be live.

1. Choose an eligible ready task with a compatible worker. Commit
   its permit before it enters the task body or cleanup.
2. Execute it on that worker. Quantum expiry marks a request for the
   active epoch; the request does not free the permit.
3. At a permitted safe point, save live state and leave the fiber
   stack. A wait, voluntary yield, or terminal exit can also return
   to the dispatcher. Close the matching interval, settle measured
   CPU usage, and release the permit exactly once. Only then may a
   different task receive it. Ignore stale requests or acknowledgments.
4. A yielded or rotated task becomes ready again. A waiting task
   becomes ready only on notification. Terminal readiness still
   requires structured cleanup.

Cancellation does not free a live permit. Wake a parked task if it
needs to unwind; its cleanup runs with a permit even if the body never
resumes. Preserve scope ownership, publication, and TLS/FLS semantics.
An excess worker may retire only when quiescent and when no live
pinned continuation depends on it. Do not kill a native worker to
reduce the number of permits.

#### CPU time and safe points

Charge each task only for the delta in a validated per-thread CPU clock
during its own execution interval: start after its task context and
TLS/FLS are installed and end before removing that context and restoring
the previous one. Include cleanup executed in that interval. Exclude
ready-queue time, parked time, time descheduled by the OS, dispatcher
work outside the interval, and CPU used by other tasks or delegated native
operations. ADR-056 may aggregate delegated CPU separately; it is not
charged to this quantum or to heavy scheduler group service. An
observer may request a pause against the current dispatch epoch. A wall clock can measure latency but cannot substitute
for the CPU clock. Keep runtime accounting outside leaf regions that
forbid kernel entry or switching. A clock failure may not grant an
extra permit or invent usage; drain or fail the affected executor
explicitly at safe boundaries.

Insert checks at safe loop backedges, recursive edges, or other
certified boundaries. A bounded work counter may amortize clock
reads. For the preemptible profiles, admission requires checked finite work
coverage from entry and from each resume or checkpoint to the next
permitted handoff checkpoint or exit from the interval. This applies
transitively to reachable loops, recursion, foreign calls, critical
sections, and cleanup; an uncheckpointed segment needs an admitted
finite work bound. A check at a point that cannot hand off does not
provide that coverage. Reject admission when coverage is unproven.
Opaque native code with unbounded runtime cannot run in the
preemptible heavy profile. Validate that checkpoints
survive optimization and preserve live machine and language state.
A task can exceed its nominal quantum before a safe point. Charge the
overrun; do not claim a hard deadline.

A budget-driven handoff has the existing `coroutine_switch` effect and
must meet stackful suspension rules. The compiler must not insert one
where the effective bound forbids it or where live guards, borrows,
foreign frames, cleanup, or partially published state make switching
invalid. Validate this transitively through calls and bindings; do not
silently widen a non-suspending public contract. Coroutine waits such
as `WaitFor` are allowed where their effects are admitted, but
thread-blocking operations are not. No new effect names or effect
ordering are needed. Involuntary OS preemption is outside these
source-level effects.

#### Ready-queue policies

Choose only tasks that can run on a currently eligible worker. A task
pinned to an unavailable worker does not block other compatible tasks.
An increasing ready sequence orders concurrent ready events and
breaks ties. If there is no other eligible task, the scheduler may
account for an expired interval and renew its grant without an actual
stack switch.

| Policy | Selection and rotation |
| --- | --- |
| `fifo` | Oldest eligible ready event first. Run until completion, a wait, or a voluntary yield. A yield or wake creates a new ready event. A long-running task can monopolize a permit under this policy. |
| `uniform` | Round-robin across individual ready tasks. Choose the oldest eligible ready event. At a safe quantum handoff, return the old task to the tail. Each new dispatch receives the configured CPU quantum. |
| `fair_share` | Allocate CPU service by group weight. Choose the eligible group with least normalized service, then its oldest eligible task. Use the same safe quantum handoff as `uniform`. |

For `fair_share`, track committed service in CPU nanoseconds, charging
the entire measured interval, including overruns. With multiple
permits, estimate one nominal quantum per outstanding grant so a
group cannot take multiple free slots before any usage is reported.
Order groups by `(committed_service + outstanding_estimates) / weight`;
use exact comparisons or checked bounded arithmetic. Replace the
estimate with actual usage on settlement. Maintain a normalized
service floor, initially zero. A group is active if it has a live permit
or a ready task that could dispatch on a currently eligible worker
ignoring only the executor-wide permit ceiling. On each scheduling
decision, first advance the floor to the greater of its previous value
and the minimum committed service divided by weight of groups that
remain active. With no such group, keep the previous floor. Before
including an entering or re-entering group in the active set or ranking
it, raise its committed service to at least the current floor times its
weight (round up to a CPU nanosecond), without erasing existing debt.
A group whose ready tasks are all affinity-ineligible and that has no
live permit is inactive and cannot hold down the floor or earn
catch-up credit. Break ties by oldest eligible ready event, then stable
group identity. Another group may use excess capacity rather than leave
it idle. Weighted shares are targets under sustained
contention, not exact ratios in finite windows or under affinity
constraints.

Example: with one permit, one continuously ready task in group A and
nine in group B, `uniform` targets about one tenth of the CPU service
for A. With equal weights, `fair_share` targets half for each group.
With two permits and three ready tasks under `uniform`, the third
cannot run while a pause is merely pending on one of the first two.

#### Native worker treatment

A worker may leave the ordinary dispatch set while carrying heavy
work. Change dispatch eligibility, not the live stack or the pinned
OS-thread identity. Lowering its OS priority affects all work on that
thread. A worker must restore its original policy and priority before
taking ordinary work. Offer `nice(value)` only when reversible and
`sched_idle` only for explicitly selected independent background
work. On Linux, larger numeric nice values lower priority, nice has
no effect under `SCHED_IDLE`, and restoring settings can require
privileges or a suitable resource limit. Validate the policy on the
target, reject unsupported configuration, and quarantine a worker
from ordinary dispatch if restoration fails. These options do not
guarantee hard CPU isolation or minimum progress.

Do not use `SIGSTOP` or `SIGCONT` to control a single worker: their
stop/continue actions are process-wide. A separate process can be used
for opaque work requiring OS-level stop/resume, provided it does not
hold resources needed for foreground progress. A future catchable
signal backend may request a safe handoff. It must validate the
current epoch and safe instruction, defer at unsafe addresses, and
transfer to a trampoline outside the handler before scheduling.
Preserving live scalar/vector registers, stack, TLS/FLS, signal
nesting and native ABI constraints is a separate target acceptance
gate, not part of the initial implementation.

[Linux `pthread_kill`](https://man7.org/linux/man-pages/man3/pthread_kill.3.html) ·
[Linux scheduling policies](https://man7.org/linux/man-pages/man7/sched.7.html) ·
[Go signal preemption precedent](https://go.dev/src/runtime/signal_unix.go)

### Integration and acceptance

1. **Deterministic model:** use a fake CPU clock and affinity
   constraints to check permit conservation under concurrent
   submissions, expiry, cancellation, wakes, stale epochs, and
   shutdown. Verify release only after the matching handoff or
   terminal acknowledgment.
2. **Pinned backend:** optimized loops and recursion without user
   yields return control. With one permit, multiple fibers progress
   under `uniform` without changing stack addresses, borrow states,
   TLS/FLS, or cleanup. Ordinary work progresses on reserved workers.
3. **Policy traces:** cover FIFO order and no forced FIFO rotation,
   equal round-robin quanta, unequal weights and unequal task counts,
   reactivation debt, two simultaneous grants, and affinity loss and
   recovery without catch-up credit. Check overrun accounting, exclusion
   of delegated CPU from the quantum, and work conservation.
4. **Negative cases:** reject transitive thread blocking and opaque
   unbounded helpers; prohibit handoffs in declared no-switch regions;
   handle unsupported clock and policy restoration; test cancellation
   while pending admission, running, and parked. Never dispatch
   ordinary work on a worker with an unrestored priority.
5. **Measurements:** report foreground queue latency, heavy CPU
   shares, pause-request latency, overshoot, throughput, and live
   permits on fixed workloads, including oversubscription. Record
   clock resolution, work-bound assumptions, and CPU topology.
   Select a numeric default quantum only after target measurements.

The first version adds accounting and compiler instrumentation but
does not require stack migration, a signal ABI, or an OS privilege
change. Acceptance of this decision and a passing scheduler model alone are
not evidence that a native target supports the feature.
