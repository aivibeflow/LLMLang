# ADR-072 — Define asynchronous file I/O in stdlib.aio

- **Status** — Proposed
- **Date** — 2026-12-08
- **Scope** — Cooperative regular-file transfers using native OS completion mechanisms
- **Related decisions** — [Synchronous file I/O](060-stdlib-io-sync-files.md) · [Threads and coroutines](053-threads-coroutines-and-local-storage.md) · [Ownership and shared memory](052-ownership-and-memory-model.md) · [Native library interoperability](019-bidirectional-native-library-abi.md) · [Structure cleanup](054-structure-operations-and-object-behavior.md#automatic-cleanup) · [Scheduling effects](070-scheduling-effect-contracts.md) · [Platform bindings](035-platform-specific-bindings.md#binding-selection)

## Context

`stdlib.io` defines sequential file transfers, typed errors, and exact
partial progress. Its host calls may block the calling thread. Native
completion APIs allow a task to yield while a transfer is pending and let
an existing event loop collect the result. The operating systems expose
different subsets of file operations through their completion APIs.
[RT-10 file and network I/O study](../../research/runtime-and-systems/RT-10/RT-10-STDLIB-FILE-AND-NETWORK-IO.md)
· [RT-10 terminal settlement experiment](../../research/runtime-and-systems/RT-10/RT-10-ASYNC-TERMINAL-SETTLEMENT-2026-11-25.md)

## Proposed decision

Use native file I/O completion facilities. The LLMLang runtime and its
providers create no I/O worker pools or dedicated completion threads.
Completions are dispatched through the existing executor event loop.
The OS may use its own kernel workers. The portable interface separates
potentially blocking handle preparation and disposal from cooperative
transfers. The calling host performs preparation and disposal at an
explicit synchronous boundary outside the cooperative executor. Native
async open and close can be added in a separately qualified profile.

### Public operations

The signatures describe public types and lifetime relationships. `Scope`
is a structured task scope. `'s` denotes a lease that lasts through that
scope's I/O settlement, including cancellation cleanup.

| Name | Signature |
| --- | --- |
| `open` | `open(runtime: &AioRuntime, path: &Path, options: OpenOptions) -> Result<AioHandle, IoError>` |
| `attach` | `attach(scope: &'s Scope, handle: &'s mut AioHandle) -> Result<AsyncFile<'s>, AioError>` |
| `read` | `async read(file: &mut AsyncFile<'s>, dst: &mut [U8]) -> Result<ReadOutcome, AioError>` |
| `write` | `async write(file: &mut AsyncFile<'s>, src: &[U8]) -> Result<U64, AioError>` |
| `seek` | `seek(file: &mut AsyncFile<'s>, from: SeekFrom) -> Result<U64, AioError>` |
| `read_exact` | `async read_exact(file: &mut AsyncFile<'s>, dst: &mut [U8]) -> Result<Unit, AioTransferError>` |
| `write_all` | `async write_all(file: &mut AsyncFile<'s>, src: &[U8]) -> Result<Unit, AioTransferError>` |
| `close` | `close(handle: AioHandle) -> Result<Unit, IoError>` |

| Type | Definition |
| --- | --- |
| `AioRuntime` | A target-selected completion facility integrated with the executor's event loop. Setup and final destruction run at the synchronous host boundary. |
| `AioHandle` | Opaque move-only owner of one native regular-file handle, tied to the runtime that prepared it. It holds the private logical `U64` cursor. No implicit conversion from `stdlib.io.File`. |
| `AsyncFile<'s>` | Opaque exclusive lease of that owner, registered with the structured scope and usable by its eligible tasks. Its drop only retires the lease. |
| `Path` | Native path with no embedded NUL. Linux and macOS use byte paths. Windows uses native UTF-16 code units. |
| `OpenOptions` | Shared record with `access: FileAccess` (`ReadOnly`, `WriteOnly`, `ReadWrite`), `creation: FileCreation` (`OpenExisting`, `OpenOrCreate`, `CreateNew`), `truncate: Bool`, and `append: Bool`. |
| `ReadOutcome` | Shared enum `Bytes(U64)`, `Eof` or `EmptyRequest`. `Bytes(n)` requires `0 < n <= dst.len`. |
| `SeekFrom` | Shared enum `Start(U64)`, `Current(I64)` or `End(I64)`, measured in bytes. The base profile supports `Start` and `Current`. |
| `IoError` | Shared portable enum `InvalidInput`, `InvalidAccess`, `NotFound`, `AlreadyExists`, `PermissionDenied`, `NotRegularFile`, `Interrupted`, `UnexpectedEof`, `WriteZero`, `StorageFull`, `Unsupported`, or `Other`. |
| `AioError` | `Io(IoError)` wraps an operation error, `Cancelled` reports cancellation, `Busy` means the runtime could not take the step without waiting for capacity, and `ShuttingDown` means admission has closed. |
| `AioTransferError` | A record with `cause: AioError` and `transferred: U64`. The count is the confirmed prefix of the compound call and is less than the requested length. |

### File effects and results

- `open` resolves the path with host rules and validates the access,
  creation, and truncation options. `CreateNew` is exclusive,
  `OpenExisting` requires an existing entry, and `OpenOrCreate` creates
  a missing entry. Creation and truncation require writable access.
  The returned regular-file owner starts at offset zero. Reject append
  and unsupported file or backing profiles before a create or truncate
  effect. Qualification must cover the resolved domain through the native
  call, including symlinks, reparse points, and mount transitions. A checked
  managed namespace is one way to establish this for an initial target.
  A host error after a namespace effect provides no rollback.
- `attach` registers an exclusive scope borrow of a handle prepared for
  that runtime. Reject a scope driven by a different completion runtime
  with `Io(InvalidInput)` before leasing the handle. It reserves retirement bookkeeping before admitting
  the lease. The native handle stays owned at the synchronous boundary.
  An `AioHandle` cannot be closed, moved, or implicitly destroyed while
  the scope retains the lease. Even if the token is dropped, the borrow
  lasts through scope settlement. Automatic OS-handle destruction must
  run at the synchronous boundary and carries its scheduling effects.
- `seek(Start/Current)` uses checked arithmetic on the logical cursor.
  Invalid offsets preserve it. Seeking beyond EOF does not extend the
  file. `seek(End)` returns `Io(Unsupported)` in the base profile. An
  extension needs a fresh size observation through a qualified path.
  Append needs a placement contract whose result determines the exact
  new cursor even with competing writers. Pipe, standard-stream,
  positional public operations, and persistence APIs are out of scope.
- Transfers capture their borrows when constructed and submit work only
  when polled. Empty transfers preserve the cursor and issue no native
  requests. Each nonempty step specifies the logical offset explicitly.
  A read changes only its confirmed destination prefix and reports EOF
  without changing the buffer. A write reports its confirmed prefix.
  The cursor advances by precisely the confirmed count. A nonempty
  write with a successful zero count reports `Io(WriteZero)`. An error
  returned by a primitive step preserves its destination and cursor.
  Qualify only native paths that can distinguish exact progress from a
  zero-progress error. A provider may bound the native request length
  and enforce documented direct I/O alignment restrictions on the
  starting offset and requested length.
- `read_exact` and `write_all` continue from the confirmed prefix and
  retry only zero-progress `Interrupted` steps. `read_exact` maps a
  confirmed early EOF to `Io(UnexpectedEof)`. A later failure, including
  a provider's alignment rejection or `Busy`, returns the prefix count.
  Completed effects remain visible. Successful writes and closes give
  no persistence guarantee.
- `close` consumes the owner after settlement returns the scope borrow.
  Make one provider release, including on an error, and retain native
  diagnostic information separately from the portable result. Scope exit
  drains each tracked transfer before returning the handle borrow, even
  when the task or a pending result is cancelled or abandoned.

### Submission, cancellation, and settlement

Use bounded request records, stable native operation structures, and
bounded staging storage. An admitted write copies only the offered
prefix to staging. A native read fills request-owned storage. The
runtime commits the confirmed prefix and logical cursor before resuming
user code, even when scope cleanup must finish an abandoned operation.
An outstanding request retains its scope, owner, buffer, and invocation
identity. Full admission returns `Busy` without an inline blocking path.

Before submission and between steps, observe the task's cancellation
request. A cancellation that wins before native acceptance reports zero
progress. After acceptance, request native cancellation for that
operation when supported. Report `Cancelled` for a confirmed
zero-progress cancellation, or the actual result if completion wins.
Stop before any subsequent compound step after observing cancellation.
Cancellation acknowledgments and readiness notifications do not settle
an invocation. Match the terminal result to its unique identity, and
release storage only after the submission, cancellation and completion
paths relinquish it. This includes completion before submission returns.
An independent waiter cancelling its wait follows the task runtime
rules. Pending native I/O can delay settlement.

```mermaid
flowchart LR
  Cold["Cold transfer"] -->|First poll| Submit["Reserve and submit"]
  Cold -->|Discard| Drop["Release cold captures"]
  Submit -->|Not accepted| Settle["Settle result and release request"]
  Submit -->|Accepted| Pending["Retain native request and leases"]
  Pending -->|Request cancellation| Pending
  Pending -->|Matching terminal result| Commit["Commit confirmed prefix and cursor"]
  Commit --> Settle
  Settle --> Ready["Resume waiter or finish scope cleanup"]
```

Shutdown closes admission without joining the completion loop. The loop
continues to drain accepted operations and scope leases. At the
synchronous host boundary, final destruction checks that all scopes have
settled and all prepared owners have been closed. If any remain, return
`Busy` and leave the facility available for settlement and retry.

Give `attach`, `seek`, and the transfer paths the scheduling bound
`effects { allows_up_to(coroutine_wait) }`. The check covers submission,
completion polling, cancellation, and settlement, including runtime
helpers. An asynchronous API name, a readiness notification, or a zero
wait timeout alone proves no such bound. Verify the actual OS, ABI,
provider and backing before admitting a binding. The idle driver may
wait in the native event loop when no cooperative task can run.

### Native ABI boundary

Implement request tracking, completion dispatch, cancellation handling,
and lifetime management in LLMLang. A provider calls the lowest
supported OS ABI for its target. The completion path has no dependency
on libevent, libuv, libaio, liburing, or another user-space I/O runtime.
Use the executor's own event loop. Keep the platform declarations and
any ABI adaptation at the provider boundary. Call exported OS symbols
through typed imports when the platform exposes the supported interface
there. The target provider is written in LLMLang and reaches that
boundary through compiler-generated calls and native record access.

| Target | Required ABI boundary |
| --- | --- |
| Linux | Reuse the repository's `syscalls` package for the Linux x86-64 kernel ABI. Call `io_setup`, `io_submit`, `io_getevents`, `io_cancel`, `io_destroy`, `eventfd2`, `epoll_create1`, `epoll_ctl`, `epoll_wait`, `read` and `close` through their typed raw wrappers. Pin the UAPI layout of `aio_context_t`, `iocb`, `io_event`, `epoll_event` and the timeout record. Zero-initialize the context output and request records. Put the invocation token in `iocb.aio_data`, the target descriptor in `aio_fildes`, the buffer address and length in `aio_buf` and `aio_nbytes`, and the signed file position in `aio_offset`. Set `aio_resfd` and `IOCB_FLAG_RESFD`. Use the kernel destination events' `data` and `obj` to correlate the token and request address, and interpret `res` as a signed result. Decode raw syscall errors at the provider boundary. Open the notification descriptor with `EFD_NONBLOCK` and `EFD_CLOEXEC`. Read its eight-byte counter as a wake notification and drain `io_getevents` with `min_nr = 0` and a zero timeout. If a dispatch budget leaves work pending, requeue the drain in the executor. The counter does not count terminal results to publish. |
| Windows | Bind directly to the documented `Kernel32.dll` Win32 exports for handle creation, submission, completion, cancellation and release. Use the Windows SDK definitions of `HANDLE`, `OVERLAPPED`, `DWORD`, `ULONG_PTR` and the target calling convention. Zero-initialize each request, set `Offset` and `OffsetHigh` from the checked 64-bit offset, and leave `hEvent` null for port delivery. Use `GetQueuedCompletionStatus` with the target `DWORD` transfer count, pointer-width completion key, and `OVERLAPPED*` output. A failed dequeue with a non-null request pointer carries the operation's failure. Capture `GetLastError` on the failing path before another system call. The public system export is the ABI boundary. Private NT syscall numbers and hand-written traps are outside this profile. |
| macOS | Import Darwin's exported `libSystem` entry points for `aio_read`, `aio_write`, `aio_error`, `aio_return`, `aio_cancel`, `kqueue` and `kevent`, with the corresponding system file calls for host setup and release. Use the target SDK declarations from `<aio.h>`, `<signal.h>` and `<sys/event.h>`. Fill the stable `aiocb` with descriptor, address, byte length, offset and the `sigevent` fields for `SIGEV_KEVENT`. Set `sigev_value.sival_ptr` to the stable address of provider-owned invocation state. XNU registers a one-shot `EVFILT_AIO` event during submission. Match its request address in `kevent.ident` and returned pointer in `kevent.udata` against the live requests. Use the selected `kevent` record consistently. Derive its packing from the SDK and treat `kevent64` as a separate ABI. Private Darwin syscall numbers and traps are outside this profile. |

The Linux raw ABI calls its context type `aio_context_t`. For the first
`x86_64` little-endian binding, use these UAPI layouts. Field offsets
are in bytes. Zero reserved fields and leave the kernel-owned
`aio_key` to the kernel.

| Record | Size / alignment | Field layout |
| --- | --- | --- |
| `aio_context_t` | 8 / 8 | `U64` |
| `iocb` | 64 / 8 | `aio_data: U64 @ 0`, `aio_key: U32 @ 8`, `aio_rw_flags: I32 @ 12`, `aio_lio_opcode: U16 @ 16`, `aio_reqprio: I16 @ 18`, `aio_fildes: U32 @ 20`, `aio_buf: U64 @ 24`, `aio_nbytes: U64 @ 32`, `aio_offset: I64 @ 40`, `aio_reserved2: U64 @ 48`, `aio_flags: U32 @ 56`, `aio_resfd: U32 @ 60` |
| `io_event` | 32 / 8 | `data: U64 @ 0`, `obj: U64 @ 8`, `res: I64 @ 16`, `res2: I64 @ 24` |
| `__kernel_timespec` | 16 / 8 | `tv_sec: I64 @ 0`, `tv_nsec: I64 @ 8` |
| `epoll_event` | 12 / 1 | `events: U32 @ 0`, `data: U64 @ 4`. Access `data` with the packed layout's alignment. |

For synchronous file setup use `openat`, `fstat`, `ftruncate` and
`close` through the raw Linux syscall bindings or the corresponding
Darwin `libSystem` exports. Windows uses `CreateFileW`, documented
handle metadata and truncation APIs, and `CloseHandle`.

For each exact target binding, validate field offsets, sizes, alignment,
signedness and pointer widths against native UAPI or SDK headers. Check
constant values, syscall or import signatures, and the calling
convention. Use small C layout fixtures compiled for the target as
independent build evidence. For SDK imports, also check symbol
availability at the minimum supported OS version. Inspect the built
runtime's dependency closure and import tables to verify that the
provider reaches the selected system boundary directly.

### Toolchain requirements for providers without native adapters

Exact-layout derivation currently supports the Linux x86-64 System V
profile. Native builds on Apple Silicon already support typed imports
from `libSystem`. The Linux syscall catalog names the AIO calls and
its wrappers can use ABI-compatible byte or word storage in prototypes.
The native C pointer profile supports scalar pointers and opaque
addresses. Pointers to aggregates and pointer fields need additional
support. The following cases identify where a C or Rust
adapter could substitute for missing toolchain support during
prototyping and what replaces it in a released provider.

| Target | ABI gap an adapter could cover | LLMLang support required |
| --- | --- | --- |
| Linux | Passing the pointer vector to `io_submit`, passing output storage to `io_getevents` or `io_cancel`, and accessing packed `epoll_event.data`. | Declare `iocb`, `io_event`, `__kernel_timespec` and `epoll_event` with exact Linux UAPI layouts. Lower a contiguous array of writable `iocb` pointers, a writable array of `io_event`, a nullable timeout pointer and the cancellation result slot through the raw syscall ABI. Use the packed `epoll_event` stride of 12 and read or write its eight-byte `data` at offset 4 with the alignment that the layout guarantees. |
| Windows | Initializing the offset arm of `OVERLAPPED` and passing or collecting pointers to it through IOCP. | Add Windows x86-64 and AArch64 native build profiles and typed SDK imports with their calling conventions. Define the SDK layout of `OVERLAPPED`. For x86-64, preserve the 32-byte size, 8-byte alignment, pointer-width `Internal` and `InternalHigh` at offsets 0 and 8, `Offset` and `OffsetHigh` at 16 and 20, and `hEvent` at 24. Expose the offset arm through an exact layout view and preserve the union's size and alignment. Lower `GetQueuedCompletionStatus` outputs for `DWORD`, `ULONG_PTR` and a nullable `OVERLAPPED*` written through a pointer to that slot. Capture `GetLastError` on the calling thread immediately on the applicable failure path. |
| macOS | Initializing the nested `aiocb.aio_sigevent` and `sigval.sival_ptr`, accessing packed `kevent` fields and collecting native error information. | Extend the Apple Silicon `libSystem` import profile for layout-pinned aggregates and add the macOS x86-64 build and import profile. Declare exact SDK layouts for `aiocb`, `sigevent`, `sigval`, `kevent` and `timespec`. Pin the inline child layouts and retain the whole `sigval` storage while exposing its pointer arm. Validate the LP64 `kevent` geometry of 32-byte size and 4-byte alignment against the target SDK and preserve that event array stride. Access `ident` and `udata` at the alignment guaranteed by the packed layout. Use the separate layout and import signature if a profile selects `kevent64`. Capture thread-local `errno` through the target SDK accessor for APIs that report errors that way. `aio_error` supplies the per-request status directly. |

Use the existing structure model for these native records. Declare the
logical members in `STRUCTURES`, place target-specific representation
in `STRUCTURE_LAYOUTS`, and resolve through `STRUCTURE_TYPES` to the
exact `layout_hash`. Extend native ABI profiles and layout derivation
to validate the required packed records and selected native union
views. Preserve the recorded offsets, size, alignment, padding and
stride during lowering. Use the member's `layout_hash` for inline
records and where applicable for record array elements. Keep existing
layout, type and import identities stable. New ABI profiles and
representations have their own versioned identities. A selected
union view exposes only the arm used by the provider and reserves the
union's full storage with the SDK's alignment. A general source-level
union feature is unnecessary for these calls. Ordinary aligned scalar
borrows must be rejected when the field placement offers less
alignment. Lower field reads and writes with the guaranteed alignment
or use equivalent byte accesses in the target byte order.

Lower and verify typed pointers to layout-pinned aggregates, pointer
fields, nullable pointer outputs and contiguous arrays of records or
pointers. Preserve pointee type identity, mutability, nullability and
indirection at each syscall or system import, with array indexing based
on the selected stride. Store each in-flight record and buffer in
owned, address-stable storage with the required alignment. Check its
lease across suspension and any native retention after the call
returns. A raw pointer passed to an admitted OS call carries only the
authority specified by that call's native boundary contract.

Build and link Windows and Darwin providers through target-specific
system import support. Record the exact ABI profile and SDK used to
validate those imports, including the linker symbols selected by the
headers and deployment target. Include the exact layout and import
selections in the provider's build and verification inputs. Target
header fixtures verify ABI conformance in tests and stay outside the
provider artifact. The release
build must show a direct syscall or OS symbol import for each native
operation and no project-supplied native adapter on the provider path.

### OS implementations and binding eligibility

| Target | Completion mechanism and implementation |
| --- | --- |
| Linux `x86_64` first, then `aarch64` and `i686` | Use the native AIO context from `io_setup` with positional `IOCB_CMD_PREAD` and `IOCB_CMD_PWRITE` via `io_submit`. The latter counts accepted requests, while `io_event.res` reports each terminal result. Keep a single drain owner. On the Linux 6.12 path pass writable `io_event` scratch storage to `io_cancel` and rely on the matching completion record for settlement. The kernel can return `-EINPROGRESS` for an accepted cancellation. Run context setup and `io_destroy` at the host boundary. Qualify specific direct I/O paths with aligned storage and `RWF_NOWAIT` where supported. `O_DIRECT` alone does not exclude blocking in `io_submit`; qualify ring draining as well. A native no-progress `EAGAIN` produces `Busy` when it means the request would wait. |
| Windows `x86_64`, `aarch64` | At host setup, open a noninheritable regular-file handle with `CreateFileW` and `FILE_FLAG_OVERLAPPED`, then associate it with the runtime's IOCP via `CreateIoCompletionPort`. Use `ReadFile` or `WriteFile` with one stable `OVERLAPPED` and a checked explicit offset per request. Keep the default completion notification mode. Immediate success and `ERROR_IO_PENDING` each expect one packet; an immediate failure other than `ERROR_IO_PENDING` settles locally. A dequeued failed completion has a non-null `OVERLAPPED`. Poll the port without waiting while tasks are runnable. Use `CancelIoEx(handle, &overlapped)` and keep waiting for the matching terminal result even if cancellation reports `ERROR_NOT_FOUND`. Qualify the submission and cancellation paths because Windows can synchronously block even with the overlapped flag. `CreateFileW`, size queries and `CloseHandle` are synchronous host operations. |
| macOS `aarch64`, `x86_64` | Open and validate the regular file at the synchronous host boundary. Submit `aio_read` or `aio_write` with a stable positioned `aiocb`. On an SDK and OS that expose Darwin `SIGEV_KEVENT`, set `sigev_notify` to it and `sigev_signo` to the executor's `kqueue` descriptor. Consume the resulting `EVFILT_AIO` event, match the request, check `aio_error`, and collect the terminal result once with `aio_return`. An `aio_cancel` result does not replace collection. Use the existing `kevent` loop, without a blocking `aio_suspend` path or a `SIGEV_THREAD` callback. Qualify the Darwin AIO submission and reaping paths. XNU may use kernel AIO threads. Generic file readiness from `kqueue` does not report disk transfer completion. |

The Linux context interface covers transfers. A separate Linux
`io_uring` profile can qualify SQ/CQ submission and completion for
transfers and native `OPENAT`/`OPENAT2`, `STATX`, and `CLOSE` requests.
It would also need to track the terminal CQE of the original request
when an `ASYNC_CANCEL` request completes. Its kernel may use `io-wq`.
The presence of an opcode does not establish a portable async open or
close contract.

Providers normalize native errors in the context of the failing
operation. Examples include `ENOENT` or `ERROR_FILE_NOT_FOUND` to
`NotFound`, and `ENOSPC` or `ERROR_DISK_FULL` to `StorageFull`. On
Windows a confirmed `ERROR_HANDLE_EOF` on a read represents EOF. Native
codes remain in diagnostics.

Publish exact `(arch, os)` bindings for the package version and
interface revision only after qualification. Record the provider,
OS/ABI, runtime, native boundary contracts and backing. A missing
reachable binding fails the build. An admitted provider that lacks a
specific capability returns `Unsupported` before dispatching that
operation. None of these target profiles is enabled by this proposal
alone.

[Linux 6.12 native AIO](https://github.com/torvalds/linux/blob/v6.12/fs/aio.c)
· [Linux AIO UAPI records](https://github.com/torvalds/linux/blob/v6.12/include/uapi/linux/aio_abi.h)
· [Linux epoll UAPI record](https://github.com/torvalds/linux/blob/v6.12/include/uapi/linux/eventpoll.h)
· [LLMLang Linux syscall package](../packages/syscalls/README.md)
· [Linux AIO requests and flags](https://man7.org/linux/man-pages/man2/io_submit.2.html)
· [Windows synchronous and asynchronous I/O](https://learn.microsoft.com/en-us/windows/win32/fileio/synchronous-and-asynchronous-i-o)
· [Windows IOCP](https://learn.microsoft.com/en-us/windows/win32/fileio/i-o-completion-ports)
· [Windows OVERLAPPED layout](https://learn.microsoft.com/en-us/windows/win32/api/minwinbase/ns-minwinbase-overlapped)
· [Windows completion dequeue](https://learn.microsoft.com/en-us/windows/win32/api/ioapiset/nf-ioapiset-getqueuedcompletionstatus)
· [Windows CancelIoEx](https://learn.microsoft.com/en-us/windows/win32/api/ioapiset/nf-ioapiset-cancelioex)
· [Darwin SIGEV_KEVENT definition](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/sys/signal.h#L166-L169)
· [Darwin AIO queue registration](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/kern/kern_aio.c#L1502-L1540)

## Implementation and acceptance

1. Implement checked scope and capture lifetimes, tracked native requests,
   and completion dispatch in the existing event loop. Validate the host
   boundary for owner setup, release, and error cleanup.
2. Qualify the first Linux binding under the actual OS and filesystem
   restrictions. Add the Windows and macOS bindings after the same
   public contract and scheduling bounds pass on those targets.
3. Test through ordinary LLMLang calls, dependency import, verification,
   and native builds. Record exact package, runtime and OS revisions,
   backing restrictions, and commands for each admitted profile.

| Area | Release checks |
| --- | --- |
| File effects | Access and creation modes, regular-file validation, truncate, empty I/O, EOF, short success, failure after a prefix, offset bounds, and portable errors. Validate `Unsupported` before effects for append and a missing backing capability. |
| Scheduling | With one executor thread, keep an unrelated runnable task progressing during pending I/O. Exercise full native queues, immediate completions and shutdown. Check submission, polling and cancellation effects independently. Reject a provider path that can block the cooperative thread. |
| Settlement | Exercise completion before submit returns, immediate rejection, cancellation before and after acceptance, success racing cancellation, and repeated cancellation during cleanup. Confirm once-only settlement, stable buffers, prefix and cursor, and rejection of stale completion identities. |
| Ownership and bindings | Drop cold and active computations, retire a lease during cancellation and verify that synchronous release becomes available only after settlement. Check a missing target binding and verify exact provider selection. |
| Native boundary | Compare the exact layouts with target-header fixtures. Exercise record arrays, pointer outputs, selected union arms, and packed field access with address and stride checks. Reject aligned borrows of underaligned fields, incorrect aggregate layouts and early release of retained request storage. Check the build's direct syscall or system import path and absence of native adapters in the final provider dependency closure. |

## Alternatives and consequences

A background pool could wrap blocking filesystem calls on more targets,
including metadata operations. It introduces per-provider worker threads
and a second execution mechanism. Native completion uses the existing
executor loop and can be admitted per operation and backing, at the
cost of a narrower portable lifecycle and target-specific evidence for
both submission and completion.
