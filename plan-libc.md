# LLMLang libc implementation plan

The first target is Linux x86-64 with the System V C ABI. Build an ELF shared library from LLMLang and reuse the same library implementations from LLMLang programs. The first end-to-end slice covers `read`, `write`, and `__errno_location`, including calls made inside coroutines that can move between worker threads.

This plan schedules implementation work under the accepted native interoperability decision. The [ADR acceptance order](draft/ARCHITECTURE-DECISIONS.md#acceptance-order-for-memory-concurrency-and-object-semantics) also identifies the runtime integration dependencies. The threads plan owns coroutine implementation. Steps 5–7 exercise that implementation through libc and the C ABI. [ADR-019](draft/adr/019-bidirectional-native-library-abi.md) · [POSIX runtime architecture study](research/runtime-and-systems/RT-10/POSIX-RUNTIME-ARCHITECTURE.md)

## Execution and storage invariants

- Implement libc and its C-facing adapters in LLMLang packages. Declare the C ABI in LLMLang and let the toolchain emit target-specific symbols and calling conventions. Hosted dependencies can bootstrap incomplete profiles. An independent native profile uses the LLMLang package bodies over the kernel interface. [Native ABI](draft/adr/019-bidirectional-native-library-abi.md) · [Primitive admission](draft/adr/034-built-in-function-prefix.md)
- `syscalls` returns raw kernel results. The libc implementation applies the operation's C contract and sets `errno` when required. A successful `read` or `write` does not clear `errno`.
- Each OS thread has a TLS fallback slot. Each LLMLang coroutine has a separate FLS slot with a stable address for the lifetime of the coroutine. Migration carries the slot's ownership and address along with the coroutine state.
- The scheduler sets a thread-local pointer to the active coroutine before executing it and restores the previous pointer when execution returns to the scheduler. The LLMLang accessor and the C export `__errno_location()` both use this selection. A synchronous C call and any synchronous callback see the same active context.
- The executable and its libc shared library must resolve the context accessor to a single runtime instance. Loading a library does not create a second scheduler context or a second fallback slot for the same runtime.
- A live C call chain remains on its calling OS thread and in its originating context. A pointer returned by `__errno_location()` is valid only for the lifetime of its context and must be used within that context. C-facing asynchronous APIs can expose task handles with explicit poll or wait operations.

## Work order

| ID | Status | Depends on | ADRs | Edition / profile | Acceptance | Negative control | Evidence | Remaining |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| L01 | partial | - | 019, 021, 052 | Linux x86-64 System V | Match C layout and passing modes | Reject unsafe unguarded pointer operations | C17 nested record fixture | Check remaining pointer and layout cases |
| L02 | partial | L01 | 019, 073 | ELF shared library | Link generated exports and imported symbols | Reject missing or incompatible symbols | Hosted C archives and export tests | Close import and linkage coverage |
| L03 | partial | L01, L02 | 019, 053, 059 | hosted and independent TLS | Preserve errno on successful I/O | Convert EBADF exactly once | Independent initial-thread I/O fixture | Verify provider identity across startup modes |
| L04 | partial | L03, T06 | 019, 052, 053 | POSIX adapters | Build pthread adapters and matching header | Reject hosted adapters in independent builds | Hosted pthread creation and join | Implement independent adapters for T06-ABI |
| L05 | partial | L02, T07, T08, T09, T10 | 019, 053 | local executor | Drive stackless tasks from synchronous main | Refuse reentrant scheduler entry | Hosted local executor C bridge | Validate all settlement paths |
| L06 | partial | L03, L05, T11 | 019, 053 | shared errno ABI | Bind C accessor to task selector | Detect reused errno across tasks | Hosted shared errno and header checks | Confirm independent linkage for T11-ABI |
| L07 | partial | L04, L05, L06, T06-ABI, T11-ABI, T13, T14 | 019, 053 | stackless and stackful migration | Retain task errno across worker changes | Reject migration through live C frames | Hosted migration and delegated I/O | Replay both paths per claimed profile |

L01–L07 correspond to steps 1–7 below. Task IDs beginning with T refer to the [threads plan](plan-threads.md#work-order).
Steps 4 and 6 consume the T06 and T11 runtime cores. Their outputs
feed T06-ABI and T11-ABI respectively. Record integration results by
runtime profile, target, toolchain and linked provider. An independent
C client can test a hosted artifact. An independent native claim requires
startup and linkage evidence for that artifact, including the absence
of host libc. Include worker lifecycle evidence where the claim covers
worker threads. Record missing
coverage explicitly for each profile.

## 1. Define data representation at the C boundary

**Work.** Specify raw pointer operations, nullability, alignment, initialization, and the operations that require `unsafe`. Add C-compatible structure layout and the representation of function pointers. Resolve the widths and signedness of C types such as `int`, `size_t`, and `ssize_t` from the build target. LLMLang's fixed-width types keep their language semantics. Use a single target-specific layout calculation for type checking, code generation, and header generation.

**Success criteria**

- An independently compiled C fixture and LLMLang agree on sizes, alignments, and field offsets for the supported scalar, pointer, and structure cases. Round-trip each supported structure passing mode.
- The compiler diagnoses a type that cannot be represented in a declared C signature, an invalid layout, and a raw-pointer operation outside an allowed unsafe context.
- The target and representation rules are explicit in the ABI declarations and tests. [RT-09 layout and C ABI proposal](research/compiler-and-translation/RT-09/RT-09-STRUCTURAL-TYPE-IDENTITY-LAYOUT-AND-C-ABI-PROPOSAL.md)

The [raw C pointer profile](draft/build/server/README.md#raw-c-pointers)
documents scalar pointees, the explicit unsafe boundary, and the
independently compiled conformance fixture.

The [C callback fixture](draft/build/server/tests/c_callback_target.py)
lends a C-owned heap buffer to an LLMLang export and its synchronous C
callback. The callback reads it through a nested LLMLang entry and
returns an interior pointer. The original C owner checks the
surrounding bytes and releases the allocation. Both sides are built at
`O0` and `O3`. MCP rejects `Allocation<U8>` in the tested C import and
export declarations.

## 2. Import and export C functions and build a shared library

**Depends on step 1.** Extend the server's build path to produce a position-independent ELF shared object from explicit SPG ABI declarations. Generate the C header from the same declarations. Define exported names, symbol visibility, import provider and linkage, function-pointer calls, and the behavior at the boundary if LLMLang execution fails. Confine panics and other unwinding to their supported side of the boundary. Temporary build inputs and artifacts stay outside the package directory.

**Success criteria**

- A C program built with an independent toolchain links to the generated library. A second fixture loads it dynamically and resolves an exported function. A reverse fixture calls a C implementation from LLMLang and exercises a synchronous C-to-LLMLang callback.
- ELF inspection verifies the intended dynamic symbols, relocations, and required libraries. Negative fixtures exercise unsupported signatures, a missing symbol, and a mismatch detected by the available ABI declarations.
- The generated header builds as C, and building leaves the package dump unchanged. [ADR-019](draft/adr/019-bidirectional-native-library-abi.md)

The [hosted import profile](draft/build/server/README.md#hosted-c-imports)
documents the initial static-archive path and aggregate round trips.
The [hosted export profile](draft/build/server/README.md#hosted-c-export)
defines the separate SPG export table and its MCP operations.
The [export rename fixture](draft/build/server/tests/fixtures/libc_export_rename.c)
links against the generated header and renamed ELF export at `O0` and
`O3`. It calls the renamed accessor and checks symbol visibility on the
original, renamed, and erased snapshots with the dynamic loader.
The [function pointer profile](draft/build/server/README.md#c-function-pointers-and-synchronous-callbacks)
documents the synchronous callback fixture.

The [C export fixture](draft/build/server/tests/mcp_e2e.py) builds the
generated header and an independent C client at `O0` and `O3`. Both a
checked scalar failure and a native panic terminate the caller process
with `SIGABRT`. The [libc ELF fixture](draft/build/server/tests/libc_io_target.py)
inspects the task and thread errno relocations and their declared
runtime provider dependency in both optimization modes.

## 3. Add TLS and build the first libc slice

**Depends on steps 1 and 2.** Specify thread-local initialization, access, and lifetime. Implement `read`, `write`, `__errno_location`, and the `errno` header macro. Keep error conversion in the shared LLMLang implementation and use `syscalls` for kernel access. Implement the common accessor with a TLS slot. Exercise ELF TLS in the hosted shared-object fixture and provide startup initialization for the independent native slice.

The same Linux x86-64 packages expose `close` to C and LLMLang.
Success leaves `errno` unchanged. The fixture closes a writer, observes
EOF and checks that a second close returns `EBADF`. The independent
executable also checks that the raw syscall preserves the errno slot
when returning a negative kernel error.

The hosted Linux x86-64 adapter also exposes `lseek` with C `off_t`
and LLMLang `I64`. The [C fixture](draft/build/server/tests/fixtures/libc_seek.c)
checks 64-bit and negative relative offsets, the resulting read position,
and `EINVAL`, `EBADF`, and `ESPIPE` at `O0` and `O3`.

The [fixed-arity openat fixture](draft/build/server/tests/fixtures/libc_openat.c)
checks directory-relative creation and reopen, mode after umask,
`O_CLOEXEC`, and the selected error slot for `EEXIST`, `ENOENT`, and
`EBADF`. The generated Linux x86-64 library and host C run at `O0` and `O3`.

The fixed-width Linux x86-64 `ftruncate` adapter takes C `off_t` and
LLMLang `I64`. It preserves the open file offset when shrinking or
zero-extending a writable regular file and preserves `errno` on success.
The [C fixture](draft/build/server/tests/fixtures/libc_truncate.c) checks
resize effects and `EINVAL` and `EBADF` for both host and generated libc
at `O0` and `O3`. The independent LLMLang case checks the raw negative
kernel result separately from the converted libc error.
The same fixture checks pathname-based `truncate(const char *, off_t)`.
It resizes the named file without moving an already open descriptor's
offset. After unlink, pathname lookup reports `ENOENT` while that
descriptor still reads the resized file. LLMLang separately checks the
raw and converted forms of the missing-path outcome.
The fixture also replaces the pathname after opening the original file.
`truncate` resizes the replacement, while `ftruncate` through a duplicate
descriptor resizes the original. The shared offset and the two
independent offsets keep their values across both calls.

The [dup fixture](draft/build/server/tests/fixtures/libc_dup.c) verifies
that the hosted Linux `dup` adapter allocates the lowest free descriptor,
shares the original description's offset, and clears `FD_CLOEXEC` on
the new descriptor. The duplicate stays usable after the original is
closed. Host and generated libc preserve both errno slots on success
and select their own slot for `EBADF`. The independent LLMLang case
checks raw and converted errors and reuse of a known free descriptor.
[RT-10 file identity](research/runtime-and-systems/RT-10/RT-10-POSIX-FILE-IDENTITY-2026-11-25.md)

The same fixture checks the fixed Linux `dup3` adapter. It replaces the
specified descriptor, shares the original offset, and sets or clears
close-on-exec according to the flags. A surviving duplicate still reads
the replaced description. Invalid flags, identical descriptors, and a
bad source return their errors with the target intact. The independent
LLMLang case checks raw and converted `EINVAL` and successful replacement.

The Linux x86-64 `pread` adapter uses the existing `pread64` syscall.
The [C fixture](draft/build/server/tests/fixtures/libc_pread.c) checks
short reads above 4 GiB and EOF through a duplicate descriptor while
both descriptors retain their shared offset. It compares the generated
libc and host C results and errno slots on success, `EINVAL`, `EBADF`,
and `ESPIPE` at `O0` and `O3`.

The Linux x86-64 `pwrite` adapter uses the existing `pwrite64` syscall.
The [C fixture](draft/build/server/tests/fixtures/libc_pwrite.c) checks
sparse writes above 4 GiB, a short count and `EFBIG` at the file-size limit,
and Linux append placement. It also checks the shared offset and both
errno slots, including `EINVAL`, `EBADF`, and `ESPIPE`, with both C
providers at `O0` and `O3`.
[Linux pread and pwrite semantics](https://man7.org/linux/man-pages/man2/pread.2.html)

The Linux x86-64 `pipe2` adapter creates both pipe descriptors with the
requested flags. An [independent C fixture](draft/build/server/tests/fixtures/libc_pipe2.c)
tests flag-zero and nonblocking close-on-exec pipes, success-time errno
preservation, and unchanged output on `EINVAL` and `EMFILE`. Leaving
only one descriptor slot free checks that failure releases any partial
allocation. [RT-10 descriptor feature coverage](research/runtime-and-systems/RT-10/RT-10-POSIX-EDITION-DESCRIPTORS-2026-11-25.md)

The Linux x86-64 `fsync` adapter uses the checked descriptor syscall.
The [C fixture](draft/build/server/tests/fixtures/libc_fsync.c) checks
success, a usable duplicate with an unchanged shared offset, and the
`EBADF` and `EINVAL` results for an invalid descriptor and a pipe.
Both C providers run at `O0` and `O3` and expose separate errno slots.
Persistence after a crash needs a storage-specific test.
[RT-10 synchronous file I/O](research/runtime-and-systems/RT-10/RT-10-SYNCHRONOUS-FILE-IO.md)

**Success criteria**

- C and LLMLang exercise the same operation bodies. A successful or short I/O operation returns its byte count. A failed operation such as `read(-1, buffer, count)` returns `-1` and sets `EBADF`. Success preserves a preloaded `errno`.
- Two concurrently live C threads outside any coroutine have distinct `errno` addresses and independent values. Repeated lookup on one thread returns the same address.
- An independent native executable uses the slice with TLS initialized before its first access. Artifact inspection verifies the absence of a host libc dependency in the independent artifact. In the hosted fixture, verify which shared object supplies the tested functions and accessor so symbol interposition cannot mask results.

The [Linux libc I/O profile](draft/build/server/README.md#linux-libc-io-and-errno)
documents the prefixed hosted C API, the LLMLang interfaces and the
initial-thread independent startup path.

The [pointer-origin fixture](draft/build/server/tests/errno_provenance_target.py)
proves that an ordinary LLMLang C export forwards the current task's
pointer when supplied and the thread's pointer otherwise. It rejects a
reversed selection and exercises the C export with live task slots and
independently live thread slots. The C fixture owns the supplied
storage for the duration of each lookup.

The [current-origin fixture](draft/build/server/tests/libc_errno_origins_target.py)
uses the same ordinary `errno_location` body with the target slot
providers in hosted artifacts and an independent executable. It checks
stable, distinct TLS storage, nested installation and restoration of
task slots, and the original C signature. The proof records the target
acquisition assumptions for both slots. Preventing pointer escape in
arbitrary foreign code remains part of the caller's lifetime contract.

The same fixture checks ordinary `errno_get` and `errno_set` bodies
against the exact location provider. It exercises safe access across a
movable fiber handoff and concurrent use of independently owned TLS and
task slots. The checker rejects a store of a constant in place of its
argument, and a separate build test rejects an unchecked imported
provider that claims the scoped contract.

Blocking offload captures the error from the dedicated worker's thread
slot, then restores its prior value. The fixture executes the current
library and offload path with an interposer that traps calls to the old
shared selector symbol. A separate C check exercises that symbol for
independently linked ABI observers.

The [hosted C fixture](draft/build/server/tests/libc_io_target.py)
checks that writing to a pipe with no readers delivers `SIGPIPE` and
returns `-1` with `EPIPE`. It runs the generated shared-library export
and host libc as separate calls, checking that each failure sets only its
own errno slot. On a nonblocking Linux pipe, both providers return zero
for zero-length reads and writes and preserve both errno values. A
positive read reports `EAGAIN` on an empty pipe with its writer open. A
zero-length read preserves a queued byte for the subsequent positive
read. Closing the writer after draining the pipe makes the positive
read return EOF. The generated library and C client run at `O0` and
`O3`.
[RT-10 nonblocking pipe I/O](research/runtime-and-systems/RT-10/RT-10-POSIX-NONBLOCKING-PIPE-IO.md)

The [signal fixture](draft/build/server/tests/fixtures/posix_interrupt_io.c)
observes a blocked write on a full pipe before delivering a signal with
restart disabled. The generated library and host C write both return
`-1` with `EINTR` in their respective errno slots. The other slot and
every previously queued byte retain their values. The C client and
generated adapter run this control at `O0` and `O3`.

The [native package gate](draft/build/server/tests/native_build_e2e.py)
uses the archived `stdlib` 0.7.0 package to read a known byte, observe
EOF and close the file. It converts legacy snapshot pins in an offline
v11 catalog copy, imports the regenerated packages into a fresh state,
and compares the success and missing-file outcomes at `O0` and `O3`.
It verifies the original archive bytes after re-import.

## 4. Integrate POSIX thread adapters

**Depends on step 3 and [T06](plan-threads.md#t06-implement-os-threads-and-native-tls).** Implement the initial C ABI adapters for `pthread_create` and `pthread_join` over the same native substrate used by LLMLang threads. T06 supplies the core thread and TLS lifecycle and publication at entry and join. Step 4 owns the POSIX return and error conventions and the matching C header. Publish the artifacts and adapter test results for [T06-ABI](plan-threads.md#t06-abi-check-posix-thread-integration), which checks the two entry paths across the library boundary.

**Success criteria**

- A thread created through either API executes its entry function, sees an independent TLS slot, and returns a result that the joining thread can observe.
- Synchronization tests exercise safe publication, a wait racing with notification, and notification without a satisfied wait predicate. Negative language tests reject unsupported transfers or sharing through the safe API.
- Tests cover creation failure and cleanup after normal exit. A failed POSIX thread operation returns the documented error number through its own return convention. [RT-04 shared memory and concurrency](research/language-design/RT-04/RESEARCH-SCENARIO-61-CONCURRENT-MUTABLE-STATE-AND-MEMORY-MODEL.md) · [RT-10 wait predicates](research/runtime-and-systems/RT-10/RT-10-WAIT-PREDICATES-AND-CANCELLATION-2026-11-25.md)

The [hosted pthread profile](draft/build/server/README.md#hosted-pthread-adapters)
documents the default-attribute adapters, their shared substrate and
the C conformance fixture. A live worker verifies that self-join returns
`EDEADLK` before the joining thread claims the token. Its thread-local
destructor then observes `ESRCH` for the claimed token while the main
join waits for cleanup. Both errors preserve the result output and
LLMLang `errno`. The generated adapter and C client run at `O0` and
`O3`.

Two independently started host C threads also join the same live
generated token. The contender that receives `ESRCH` releases the
worker. The successful join receives the result after one cleanup, and
both callers preserve their own host and LLMLang errno values.
The host-call controls also change host `errno` during creation and join
and check that the generated adapters restore it.

The [source pthread fixture](draft/build/server/tests/pthread_target.py)
also calls the adapters from an LLMLang executable. An independently
compiled worker uses the same runtime provider, observes zero-initialized
worker errno, updates the caller's context, and returns it through
`pthread_join`. Rebuilding this executable with the explicit independent
runtime profile rejects the reachable hosted adapters before linking.
The [independent I/O fixture](draft/build/server/tests/libc_io_target.py)
uses that profile for the initial-thread TLS positive case.

The independent worker probe uses a freestanding ELF at `O0` and
`O3` with a writable alternate stack, a guard page and an initialized
worker TLS record. It observes the process and thread identities, the
worker's stack range and distinct errno slots for both threads. While the
worker is held, a futex wait on its live TID times out. The parent then
releases the worker and waits for Linux to clear the TID before unmapping
the stack. An explicit release/acquire publication carries the worker's
result. ELF inspection checks for the absence of an interpreter and
dynamic segment.

The [target continuation](draft/src/server/native_thread_start.rs)
adapts the corrected Linux x86-64 `clone` ABI to a System V C entry. Linux
changes `rsp` and FS before the child returns from the syscall, so the
instruction path restores the entry and argument from the new stack,
calls the entry and uses thread-only `exit`. The caller supplies aligned
storage and keeps it live until the clear-TID wait completes. This
boundary assumes the kernel's `CLONE_SETTLS`, parent TID store and
clear-TID wake semantics. The probe exercises those assumptions with
one restricted entry and fixed clone flags. Checked LLMLang worker
admission, owning creation and join, and the independent
`pthread_create`/`pthread_join` surface remain follow-up work.
[Worker fixture](draft/build/server/tests/fixtures/independent_worker.rs)

The same independent ELF also forces a real `clone` failure through a
test-process seccomp filter after the successful worker has exited. The
target continuation returns `-EAGAIN` on the parent's original stack.
The fixture checks that no entry ran, the TID is still zero, and neither
the parent's installed TLS nor the prepared worker errno slot changed.
The caller unmaps its prepared stack and probes every page with
`mincore` for `ENOMEM`. This checks caller ownership on a failed launch.

The Rust fixture owns the stack and its separate TLS and clear-TID
control page in one mapping. It parks the worker after publishing its
result and rejects reclamation while the TID is still live. Joining
after the kernel clears the TID permits release, and `mincore` checks
that the stack, guard, and control pages are unmapped. An injected
launch failure returns the same prepared owner for release. The
fixture's checked state transitions surround an unsafe Linux launch
boundary. Package-level worker admission still requires the scoped
mapping and kernel TID capabilities below.

A source package can already allocate, protect and unmap a stack through
the exact syscall bindings, and apply release/acquire to an LLMLang
atomic. The unchecked address word from `mmap` currently carries no
affine mapping identity. `AtomicRef<I32>` also carries no projection
for a scoped kernel TID store and futex wait on that same atomic. The
typed target boundary needs an initialized independent TLS record, an
exclusive prepared stack, a kernel-visible TID slot tied to the
worker scope, and a synchronously callable entry pinned to a compatible
implementation. A successful launch holds these borrows until clear-TID
completes, while an error preserves their ownership in the caller.
These are the premises a package needs before it can express a checked
scoped worker and join with ordinary atomics and syscalls.
[ADR-052](draft/adr/052-ownership-and-memory-model.md) ·
[ADR-053](draft/adr/053-threads-coroutines-and-local-storage.md)

## 5. Integrate the single-thread coroutine runtime

**Runtime prerequisites.** Step 2 supplies the C entry points and callback ABI. [T07–T10](plan-threads.md#t07-check-suspension-and-foreign-call-boundaries) own the compiler's suspension checks, scheduler, stackless lowering, single-thread executor and cancellation semantics. Use those production entry points for this integration gate. The libc work adds a fixture that starts from synchronous `main`, drives the executor, and invokes the synchronous C exports and callbacks. A future async API exposed to C uses explicit task handles.

**Success criteria**

- A deterministic fixture interleaves two tasks at explicit suspension points and checks the order of visible effects and the preservation of task-local values.
- Cancellation tests distinguish a request, task termination, and completed cleanup. The terminal result becomes observable only after required cleanup, and each owned resource is released once.
- The compiler rejects suspension through a synchronous C entry point. A synchronous C callback completes on the originating thread and sees the expected context. [RT-10 async scheduling](research/runtime-and-systems/RT-10/RESEARCH-SCENARIO-58-ASYNC-FUNCTION-TYPES-AND-SCHEDULING.md) · [RT-10 terminal settlement](research/runtime-and-systems/RT-10/RT-10-ASYNC-TERMINAL-SETTLEMENT-2026-11-25.md)

The [local executor fixture](draft/build/server/tests/local_tasks_target.py)
also calls independent C while a task is polling. C attempts a nested
launch through the busy native scheduler and the generated C export.
Both refuse the launch while preserving the address and value of the
task's errno. The original task resumes after yielding to its peer
and releases its owned guard once before the scheduler returns. The
generated shared library, C bridge and native driver run at `O0` and
`O3`.

## 6. Verify shared errno through FLS and the C ABI

**Depends on steps 3 and 5 and [T11](plan-threads.md#t11-implement-fls-and-the-shared-errno-context).** Use T11's in-process FLS storage and current-context selector. Bind the C accessor and generated header to that selector, check pointer lifetime and compiler annotations at the C boundary, and verify the shared runtime owner in the linked artifacts. Use two stackless tasks for this step. Hand the exported artifact and header to [T11-ABI](plan-threads.md#t11-abi-check-the-shared-errno-context). Repeat with both coroutine kinds after T11-ABI and [T12](plan-threads.md#t12-implement-pinned-stackful-fibers) for the T15 integration gate.

**Success criteria**

- Two coroutines interleaved on the same worker obtain different `errno` values and addresses from the same `libc.so`. After suspension, each observes its own value and address through both the LLMLang accessor and a C test function.
- A synchronous round trip from LLMLang through C and back to LLMLang preserves the selected address. On return to the scheduler, outside any coroutine, the worker's original TLS `errno` is visible.
- The tests exercise the real shared-library boundary under optimization. The executable and shared object must agree on the active context and storage address. An ordinary C thread outside the scheduler continues to use its TLS slot.

The [shared errno fixture](draft/build/server/tests/shared_errno_target.py)
checks two stackless tasks and a pinned fiber interleaved with a
stackless task. Independently compiled C calls the generated libc and
passes the selected address to a LLMLang callback in a separate shared
object. Each task retains its address across suspension and observes
`EBADF` or `EAGAIN` from the generated libc. The worker's original TLS
address and value remain visible after both runs. The executable and
both shared objects declare the same runtime provider in both
optimization modes.

An independent C executable includes the generated libc header and calls
the accessor directly before, during, and after the provider selects a
task slot on the same worker. At `O0` and `O3` it checks the address and
value selected by both the accessor and the header's `errno` macro.

The [C function pointer fixture](draft/build/server/tests/fixtures/fls_errno_function_pointer.c)
runs two local stackless tasks through the hosted executor. After each
task yields, a synchronous LLMLang helper invokes an independently
compiled C function pointer. The callback reads and updates the task
slot through the generated libc accessor. Each task observes its own
updated value and stable address after another yield, and the caller
observes its original thread slot after both tasks return. The C
archive, executable, and shared libc are built at `O0` and `O3`.

The fixture also runs a pinned stackful fiber alongside a stackless
peer. The fiber invokes the same synchronous C callback before and
after a successful `task_fiber_yield`. The second callback finds the
same fiber slot and the value written by the first callback. The
fiber and peer have distinct slots, and the caller recovers its TLS
slot and value after the pair returns.

## 7. Verify libc behavior after coroutine migration

**Depends on steps 4–6, T06-ABI, T11-ABI and both migration paths.** Begin stackless checks after [T13](plan-threads.md#t13-add-worker-pools-and-movable-stackless-tasks) using the worker pools, placement checks and blocking call adapter. Verify that a blocking C failure carries its captured error and that applying it in the resumed task follows the operation contract. Repeat the same FLS and C ABI checks for stackful migration after [T14](plan-threads.md#t14-implement-movable-stackful-fibers-on-the-initial-target). Step 7 closes after both paths pass for the claimed profile. Supply these results to [T15](plan-threads.md#t15-integrate-concurrency-evidence-and-define-the-release-gate).

**Success criteria**

- A test forces a coroutine to suspend on one worker and resume on a different worker, with both identities observed. Its FLS `errno` retains both value and address through the move. The source and destination workers keep their own distinct TLS values.
- The scheduler never executes one coroutine simultaneously on two workers. Negative cases exercise ineligible migration and a live synchronous C call. A delegated failing C call delivers the captured error even when the receiving worker has a different TLS value.
- The end-to-end CI fixture drives both the LLMLang and independently compiled C paths through the production library artifact and reruns the TLS, FLS, and migration cases with compiler optimization enabled.


The [blocking offload fixture](draft/build/server/tests/blocking_offload_target.py)
runs a C call through the generated libc and observes `-1` and `EBADF`
in the originating task's receipt while host C errno contains a separate
value. It also checks the host C path in the same execution. Repeated
generated-libc calls validate the worker's zeroed slot on entry. The
originating task retains its errno until it applies the captured value.
Both optimization modes exercise the shared object.

The same fixture cancels a stackless task while a C call waits on a
blocking worker. Completion and owned frame cleanup stay pending until
the worker observes `EBADF` through the generated libc and returns.
Cleanup runs once with the cancelled task's saved errno, and the task
settles without delivering the receipt.

For a blocked pipe read, the C fixture owns the buffer and the task
holds only its scalar handle. The peer observes the exact Linux read
arguments before cancelling. It supplies one byte after checking that
the task still owns the handle. The worker verifies the byte and its
unchanged errno. Terminal cleanup releases the matching C allocation
and pipe once in the originating task.

The peer then reuses the C resource slot with a fresh scalar handle in
the same scheduler run. The second pipe read returns two bytes and its
own errno receipt. The peer keeps its original errno, and each
allocation is released once after its matching call settles.

The [native shared-errno fixture](draft/build/server/tests/fixtures/movable_shared_errno.rs)
also drops a stackless offload future without taking its receipt, before
and after the blocking worker settles. The original call holds its
invocation slot while pending. When it settles, the same moved task can
submit another call and receives only the new result and errno. The
task keeps its FLS address and value until it applies the new receipt.
Both optimization levels exercise the independently compiled C calls.

The native fixture also requests stackless cancellation in a resumed
dispatch interval after the C worker completes and before the task
takes its receipt. The receipt decision checks cancellation under the
same lock as invocation settlement. The cancelled task keeps its
previous errno and settles at the next cancellation checkpoint.

The [shared errno fixture](draft/build/server/tests/shared_errno_target.py)
also runs a one-way stackless handoff through the generated libc and the
separately built observer ELF in both optimization modes. Independent C
code observes different Linux thread IDs and distinct worker TLS values.
The task and the C callback agree on the task slot's address and value
before and after the handoff. A failed generated-libc read sets `EBADF`
in the resumed task, and the original worker's slot is restored when the
driver returns. The additional address observation carries an integer
between intervals, with each synchronous C call completing before
suspension. Once transferred, a task in the fixed movable pair delegates a second
failing read to the destination's bounded blocking pool. The C probe checks the
blocking worker's thread ID and selected errno slot. The task resumes on
the destination with its former slot value and applies the received
`EBADF` explicitly. Submission before the handoff returns `None`.

The [C function pointer fixture](draft/build/server/tests/fixtures/fls_errno_function_pointer.c)
invokes the same synchronous callback on both sides of a checked
stackless handoff. Linux thread IDs distinguish the two workers and
remain stable within each call. The callback finds the same task
slot and the value written before the handoff. It preserves each
worker's fallback slot and restores host C `errno` before returning.
The driver observes its original TLS slot and value after the pair
settles. Both optimization modes compile the C archive and build the
LLMLang executable and shared libc.

After the handoff, the task delegates the same callback to a blocking
worker. The receipt contains that worker's distinct Linux thread ID
and its captured errno. The resumed task checks that the receipt
arrived with its original FLS address and value. Applying the receipt
updates that slot and preserves the destination worker's fallback and
host C errno. The source worker also retains its fallback and host C
errno when the driver returns.

The same fixture also links the native movable fiber driver against the
generated runtime provider and runs the independently compiled C probe
against the generated libc and observer ELF. The Linux thread ID changes
while the task's errno address and initial value hold. The failing read
on the destination records `EBADF` in the same slot. A separate C TLS value
starts independently on each worker, and the source worker recovers its
own errno slot after the fiber settles. On each worker, a synchronous
C callback reenters C and attempts to yield or switch in the inner
call and again after the inner call returns to its enclosing foreign
frame. The driver checks refusal, the active slot and host errno,
and successful suspension after the outer call returns. The stackful
case exercises the native driver at `O0` and `O3`.

The native driver also delegates a failing generated-libc read after
the stackful handoff. The destination consumes the worker's `EBADF`
receipt without changing the saved task slot until explicitly
applying the error. A separate cancellation case observes a delegated
read blocked in the kernel, requests cancellation, and checks that
completion and socket cleanup remain pending. After the controller
releases the read, the destination suppresses the receipt, closes its
socket once using the task's original errno context, and publishes
completion. The native driver, C observer and generated libc all run
at `O0` and `O3`.

The combined hosted fiber and blocking profile publishes the checked
`task_fiber_offload_libc_i64` wrapper through MCP. The rebuilt
LLMLang executable tests receipt delivery and explicit errno
application after the handoff. Verification rejects borrowing or
staging another call inside the delegated closure and rejects a
separate inline use of a provider that the movable frame can access
only through this boundary.

The [C function pointer fixture](draft/build/server/tests/shared_errno_target.py)
asks MCP to admit the synchronous callback wrapper in a checked movable
fiber before and after `task_fiber_switch_worker`. Both edits fail with
`movable fiber requires an explicitly movable direct provider`. Inline
coverage requires a checked provider that can access the active fiber
slot while invoking the foreign callback synchronously. The current
scalar errno accessors do not confer that capability.

The same fixture uses `task_fiber_offload_libc_i64` after a successful
switch. The independently compiled callback observes the blocking
worker's fallback slot and writes its errno. The receipt carries that
value while the movable fiber retains its own errno until it explicitly
applies the receipt. The caller recovers its TLS slot and value. The
archive, executable, and shared libc run at `O0` and `O3`.

The checked LLMLang fiber also retains the affine descriptor returned by
`stdlib::io::stdin()` across its worker handoff. Its scoped requester
observes the generated-libc read blocked in the kernel, records
cancellation, and confirms that the duplicate is live before releasing
the call. The cancelled frame retains its original errno value and
exits through the ordinary resource cleanup. The caller observes a
settled cancellation and `EBADF` for the closed duplicate. This check
relies on the independent C probe using the descriptor only during its
call and on the raw Linux syscall contract for `close`.

After both handoffs, the independent C probe reads a known pipe byte
through the generated libc with the task's errno unchanged. A subsequent
failed read sets `EBADF` in the same task slot. The separate observer ELF
agrees on the address and value. The probe also selects the destination
worker's actual libc TLS slot in the same synchronous C frame and
verifies that its preloaded value survives both reads.

A checked movable fiber uses the exact Linux builtin scalar errno
get and set before and after the handoff. Its executable and generated
libc share a runtime provider. Independent C code seeds and checks the
destination's TLS before and after dispatch. The source checks its
original TLS value after the driver joins the destination. The compiler
checks the exact registration and rejects raw errno pointers and C
imports in these movable frames.

## Follow-up compatibility work

After the end-to-end slice, extend the API and its test matrix to variadic calls, allocation, signals, standard I/O, and POSIX thread cancellation. Define cancellation races and partial I/O outcomes explicitly. A raw Linux syscall and a libc cancellation point can leave different observable effects. [RT-10 libc syscall cancellation](research/runtime-and-systems/RT-10/RT-10-LIBC-SYSCALL-CANCELLATION-2026-11-25.md)

The [signal interruption fixture](draft/build/server/tests/fixtures/posix_interrupt_io.c)
observes a blocked read before signaling the child. It checks `EINTR`
without buffer changes when restart is disabled and checks the byte
returned after a kernel restart when restart is enabled. A separate
blocking write transfers a prefix before the signal. The fixture checks
the short return count, the preserved error slots, and the pipe contents.
Both paths run against the generated shared library and host libc.
[RT-10 read interruption](research/runtime-and-systems/RT-10/RT-10-POSIX-READ-INTERRUPTION.md)

The [POSIX cancellation control](draft/build/server/tests/fixtures/posix_cancel_io.c)
compares the hosted libc with the generated LLMLang `libc.so` on a
ready pipe. A queued deferred cancellation reaches the host read or
write before the transfer. With the LLMLang calls the transfer settles
before the explicit host cancellation checkpoint. Both cancelled cases
join as `PTHREAD_CANCELED` and clean up once. The test checks the actual
pipe contents and LLMLang errno at both optimization levels. The
primitive evidence identifies the LLMLang operations as direct
syscalls without POSIX cancellation points. Implementing POSIX
cancellation points and handling requests racing blocking I/O remain
separate work.

The [hosted pthread fixture](draft/build/server/tests/pthread_target.py)
covers a host C joiner that disables deferred cancellation before entering
the generated join. The controller optionally queues a request before
releasing that caller. The generated worker waits for the join claim
before exiting. The join publishes the result, consumes the token, and
preserves both errno slots. The joiner then restores the host cancellation
state and checks for cancellation in C. The queued case terminates as
`PTHREAD_CANCELED` and runs its host cleanup once, after the generated
worker's cleanup. The control returns normally at both optimization
levels.

A future cancellation-enabled join needs a boundary that keeps foreign
unwind out of generated frames. For cancellation confirmed before the host
consumes the target, a candidate contract would return the same join
authority to its registry token and leave the output untouched. An
early-cancellation test can hold the target before exit, observe the
active claim, cancel and join the waiter, and check that its output
stayed untouched. The controller can then release the target and check
that a second authorized joiner receives the result after one target
cleanup. Cancellation racing completed host join needs a separate rule
for when the claim and result become irrevocable.

The [atomic pipe write fixture](draft/build/server/tests/fixtures/posix_atomic_pipe_write.c)
leaves one byte free in a nonblocking pipe. A two-byte write within
`PIPE_BUF` returns `EAGAIN` and sets only the adapter's errno slot.
A one-byte write then succeeds, and draining the pipe yields the
original prefix followed by that byte. The generated LLMLang shared
library and host libc are checked at both optimization levels.
[RT-10 nonblocking pipe I/O](research/runtime-and-systems/RT-10/RT-10-POSIX-NONBLOCKING-PIPE-IO.md)

Treat binary compatibility with a pinned glibc release as a separate milestone. Audit symbol versions, startup objects, dynamic loading, public data layouts, and assumptions behind cached `__errno_location()` results. The success criterion for any claimed compatibility subset is an isolated run of C binaries built against that glibc release, with explicit coverage of the claimed symbols and behaviors, including the supported interactions with coroutine execution.
