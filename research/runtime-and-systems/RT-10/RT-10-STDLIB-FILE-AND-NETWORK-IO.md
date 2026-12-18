# RT-10 — File and network I/O for LLMLang stdlib

**Status** — Candidate API and implementation strategy

**Updated** — 2026-12-01

**Baseline:** `07a9585bc839175fce0f51f21b91e0826656194e` (`work`)

**Evidence** — Source review and synthesis of existing bounded research. This report proposes interfaces for validation.

**Decision update, 2026-12-01** · [ADR-060](../../../draft/adr/060-stdlib-io-sync-files.md)
selects seven synchronous regular-file operations under `stdlib.io` for the
first Linux x86-64 profile. That decision uses a native path and a file-specific
API. The scoped directory interface, generic byte streams with operation
control, and separate sync and async namespaces below remain research proposals.
The decision uses fixed-width byte counts and portable error variants. The
optional platform error fields discussed below are a historical alternative.
Backends keep native diagnostics outside public I/O results. The legacy
raw-descriptor helper described below belongs to the research baseline.
The [synchronous file comparison](RT-10-SYNCHRONOUS-FILE-IO.md) maps the selected
operations to C, C++, and Rust.

## 1. Problem and scope

LLMLang programs need to transform local files, transfer data over the network, and serve requests. A caller and the Toolchain need to know what an operation can touch, what it transfers before failure, when it releases resources, and whether an implementation supports that contract on the selected host. A common API should cover those use cases while retaining platform-specific facilities through a separate provider boundary.

The candidate offers separately selectable synchronous and asynchronous surfaces for regular files and directory operations, DNS, IPv4/IPv6 TCP and UDP, TLS, and streaming HTTP. The staged plan starts with Linux x86-64 and extends to Windows, macOS/BSD, WASI, browser hosts, and freestanding targets with explicit providers. Filesystem guarantees depend on the backing filesystem as well as the operating system.

Three hypotheses guide the proposal.

- **H1.** One high-level contract can support the same bounded file and TCP workloads through Linux libc, raw Linux syscalls, and an independently implemented Win32/Winsock provider. A required observation that the second provider cannot preserve would narrow the shared profile.
- **H2.** Explicit authority, owned handles, and typed terminal progress are sufficient to express the negative cases in §8 without exposing native descriptors or adding I/O-specific language syntax. A case that requires observing an unrepresented side effect or lifetime would falsify this surface as specified.
- **H3.** For the same provider profile and ordered effects, sync and async operations can share result contracts while exposing distinct waiting and ownership rules. An async operation that blocks an executor worker on host I/O, or exposes a caller buffer before native settlement, fails the proposed async contract.

## 2. What the project already has

| Project material | Existing boundary and consequence for the candidate |
| --- | --- |
| [Baseline stdlib 0.3.0](https://github.com/aivibeflow/LLMLang/blob/07a9585bc839175fce0f51f21b91e0826656194e/draft/packages/stdlib/README.md) and its [public signatures](https://github.com/aivibeflow/LLMLang/blob/07a9585bc839175fce0f51f21b91e0826656194e/draft/packages/stdlib/function_signatures.json) | `write_bytes(fd: I32, bytes: ByteSlice) -> IoResult` was the baseline I/O entry point. It loops over short Linux writes, retries interruption, returns a positive errno on failure, and leaves the descriptor open. The proposal at that baseline called for keeping the binding while introducing distinct owned-handle APIs. Its result gives callers no byte count on failure. |
| [Linux syscall package](https://github.com/aivibeflow/LLMLang/blob/07a9585bc839175fce0f51f21b91e0826656194e/draft/packages/linux.syscalls/README.md) and [RFC target bindings](../../../draft/RFC.md#platform-specific-bindings) | The checked-in package pins Linux v6.12 x86-64. ABI structure, errno, and native assumptions belong below the facade. The current SPG binding key selects by architecture and OS. It cannot itself distinguish libc from raw providers on the same pair or express backing-filesystem semantics. |
| [RT-10 architecture](POSIX-RUNTIME-ARCHITECTURE.md), [startup and file slice](RT-10-POSIX-STARTUP-IO-SLICE-2026-11-25.md), and [read continuation](RT-10-POSIX-READ-CONTINUATION-PROOF-2026-11-25.md) | The earlier proposal compares portable libc and direct Linux implementations of a shared contract. Native regular-file and pipe evidence establishes bounded progress and EOF behavior. The abstract read proof has separate native premises. |
| [Native byte and text values](RT-10-NATIVE-BYTE-AND-TEXT-VALUES-2026-11-25.md), [file identity](RT-10-POSIX-FILE-IDENTITY-2026-11-25.md), [directory-relative access](RT-10-DIRECTORY-RELATIVE-POSIX-2026-11-25.md), [append](RT-10-POSIX-APPEND-WRITES-2026-11-25.md), and [umask](RT-10-POSIX-UMASK-CONTEXT-2026-11-25.md) | Length-delimited bytes, native strings, and strict UTF-8 have distinct contracts. Linux probes distinguish paths, handles and shared cursors. The append profile observed different placement for an identical per-call request on overlayfs and memfd. Scoped creation avoids the fixture's cross-thread umask effects. |
| [RT-04 type/effect alternatives](../../language-design/RT-04/RT-04-TYPE-EFFECT-OWNERSHIP-AND-CAPABILITY-ALTERNATIVES.md), [mediated descriptors](RT-10-MEDIATED-DESCRIPTORS-2026-11-25.md), and [RT-16 worker isolation](../../security/RT-16/RT-16-ISOLATION-AND-MEDIATED-EFFECTS-2026-11-25.md) | Authority, ownership, and effect descriptions are independent choices. The mediated fixture checks a grant against a live object and shows why releasing a raw descriptor weakens application-level revocation. |
| [Libc and raw cancellation](RT-10-LIBC-SYSCALL-CANCELLATION-2026-11-25.md), [terminal resource settlement](RT-10-ASYNC-TERMINAL-SETTLEMENT-2026-11-25.md), and [RT-26 reservations](../RT-26/RT-26-CANCELLATION-ACCOUNTING.md) | A cancelled join can coexist with byte consumption. Adapters need an exact operation identity and a terminal settlement before reusing borrowed storage or returning a pending reservation. |

These observations motivate contracts. The cited Linux and CPython fixtures cover specific environments and do not establish portable filesystem, network, or ownership semantics.

## 3. Prior art and alternatives

The comparison uses primary API documentation, read on 2026-12-01. It compares abstraction and observable contracts. It makes no performance comparison.

| Language or host | File and network interfaces | Implication for LLMLang |
| --- | --- | --- |
| Rust | `std::path` and `std::fs` distinguish paths, open files and options. `std::io` provides partial reads and writes plus composition helpers. `std::net` has TCP and UDP types. [Filesystem](https://doc.rust-lang.org/std/fs/index.html), [I/O](https://doc.rust-lang.org/std/io/index.html), [network](https://doc.rust-lang.org/std/net/index.html) | Adopt separate byte transport and resource types. Keep HTTP and TLS above socket primitives. |
| Go | `os.Root` (introduced in Go 1.24) scopes operations to an opened root with documented platform caveats. `net.Conn` exposes deadlines, `DialContext` scopes connection establishment, and `net/http` owns response body and transport lifetimes. [Root](https://go.dev/blog/osroot), [net](https://pkg.go.dev/net), [net/http](https://pkg.go.dev/net/http) | Keep a reusable HTTP client and explicit ownership of bodies. Treat confinement as a provider guarantee. Put deadlines on individual operations so concurrent callers need not mutate a shared timeout. |
| Python | `pathlib` separates computational path operations from filesystem access. `asyncio` streams expose buffering, `drain()` and explicit close settlement. [pathlib](https://docs.python.org/3/library/pathlib.html), [asyncio streams](https://docs.python.org/3/library/asyncio-stream.html) | Give lexical operations pure interfaces and make buffering/backpressure explicit. |
| JavaScript, Node.js and Deno | Node separates descriptor-based files and datagrams from web APIs. Node's `writeFile` cancellation is best-effort. Deno supplies runtime policy for filesystem and network access. Fetch uses a request/response model with browser-specific restrictions. [Node fs](https://nodejs.org/api/fs.html), [Node dgram](https://nodejs.org/api/dgram.html), [Deno permissions](https://docs.deno.com/runtime/fundamentals/security/), [Fetch Standard](https://fetch.spec.whatwg.org/) | Separate HTTP and low-level networking and distinguish cancellation requests from settled effects. Pass scoped authority per call or via an owned object. |
| .NET | `FileStream` combines stream I/O with access/sharing options and async methods. `HttpClient` owns a handler with connection reuse. [FileStream](https://learn.microsoft.com/en-us/dotnet/api/system.io.filestream), [HttpClient](https://learn.microsoft.com/en-us/dotnet/api/system.net.http.httpclient) | Keep platform sharing details in an explicit profile. Treat client shutdown and response disposal as independent lifecycle operations. |
| WASI | Component interfaces separate filesystem descriptors, network/socket resources, and HTTP. Hosts choose which interfaces and resources to provide. [Filesystem](https://github.com/WebAssembly/wasi-filesystem), [sockets](https://github.com/WebAssembly/wasi-sockets), [HTTP](https://github.com/WebAssembly/wasi-http) | Model optional features independently. A guest can use host HTTP with no socket capability. |

A close POSIX mirror offers familiar syscalls and simpler initial native wrappers. It also exposes ambient process state and ABI concepts that do not carry to Windows or component hosts. An ambient path API reduces arguments in trivial scripts but makes authority harder to audit and confines poorly. A uniform byte stream over every transport gives concise code for copying, but loses UDP message boundaries and HTTP metadata. A host-equivalent API for each platform preserves that platform's full functionality at the expense of reusable caller contracts. The proposed facade uses common streams only where byte-stream semantics apply and retains explicit, typed platform extensions for other operations.

## 4. Execution modes and shared contracts

The signatures are pseudocode for public SPG interfaces. `&T` borrows, `&mut T` borrows exclusively, an unadorned resource parameter transfers ownership, and `Result<T, E>` has a value or a typed error. These are contract concepts for evaluating RT-04 alternatives. The notation makes no claim that the current language accepts these declarations. `Bytes` owns length-delimited data, `ByteSlice` and `MutBytes` borrow byte buffers, and `Text` is validated Unicode text encoded as UTF-8 at text I/O boundaries. `U64` offsets and counts are measured in bytes. Native ranges are checked before dispatch. The module names are illustrative SPG namespaces. `stdlib.sync.{io,fs,net,tcp,udp,tls,http}` and `stdlib.async.{io,fs,net,tcp,udp,tls,http}` have distinct public interface identities and target bindings. Sections 4–6 show both sets of signatures. Path and address parsing/formatting, request metadata and options construction, and immutable snapshots already stored on a handle use ordinary synchronous value operations shared by both modes.

| Boundary | Sync | Async |
| --- | --- | --- |
| Calling | An ordinary call starts work immediately and returns a settled result. It may block the calling thread. | An `async` call creates a dormant operation. The first drive by `await` or an explicit structured task checks admission and starts work. Awaiting can suspend the task. |
| Scheduling | The provider can block the caller or wait for readiness on its behalf. A deadline on blocking foreign work can be cooperative. | The provider uses nonblocking readiness, native completion, or an explicitly bounded worker facility. Pending host work must allow the executor to run other tasks. Awaiting one operation alone spawns no independent task and promises no parallelism. |
| Operation control | `SyncOp` carries an optional absolute monotonic deadline and explicit cancellation token. It observes no implicit task scope. | `AsyncOp` carries the same optional inputs. A running operation also observes cancellation of its owning scope and the earliest applicable deadline. |
| Ownership | `SyncFile`, `SyncTcpStream` and other sync handles and readers are owned sync resources. | Async resources have distinct types. An operation captures its moved values and borrows at construction. Borrowed buffers and handles remain leased until settlement. |
| Cleanup | A consuming `close` blocks until local cleanup settles. | A consuming `close` is awaited. Once close has been adopted by a scope, cancellation cannot skip cleanup. The scope retains responsibility for close even if the caller stops awaiting. |

A dormant operation can be abandoned without submitting its requested effect. Its borrows are released and moved resources are disposed of by their owning scope. An activated operation stays attached to its scope until cancellation or completion settles, including cleanup. A cleanup deferred by scope exit must finish before the scope exposes its leases as reusable. This proposal assumes structured tasks and does not settle the language-wide representation of dormant computations. [Async types and scheduling](RESEARCH-SCENARIO-58-ASYNC-FUNCTION-TYPES-AND-SCHEDULING.md), [structured scope settlement](RT-10-STRUCTURED-SCOPE-JOIN.md)

Alternatives include one sync-looking API with implicit scheduling, and one async API used by a blocking wrapper. A distinct surface lets the caller and Toolchain see whether the operation can block the calling thread or suspend a task. It costs two binding and conformance sets. A provider may share internal implementation. There is no implicit handle coercion or nested executor run. Where only a blocking host API is available, a native async provider can use bounded offload with retained loans and exact completion tracking. Calls made on an executor worker must satisfy the static check below.


### Static verification of blocking effects in coroutines

**Requirement.** Before admitting a coroutine entry to an executor, the Toolchain must statically establish that every reachable path running on that executor's OS thread is free of thread-blocking operations. The rule covers stackless coroutines and stackful fibers, including synchronous helpers called by either. Suspending a task or parking a fiber through the runtime releases the worker to run other tasks. A blocking system call or lock wait holds that worker. The initial async I/O provider targets stackless execution. A stackful adapter can use the same provider completion through a verified fiber park. [Proposed coroutine architecture](../../../draft/adr/053-threads-coroutines-and-local-storage.md), [threads plan T07](../../../plan-threads.md#t07-check-suspension-and-foreign-call-boundaries)

A candidate checker tracks a `may_block_thread` effect independently of suspension. Propagate it through direct calls, recursion, callable values, callbacks and interface dispatch, including initialization and cleanup on failure or cancellation. Infer local effects and check callable effect bounds at public and indirect boundaries, including after selection of the exact SPG binding for the build target. A synchronous helper can run in a coroutine when its reachable effects satisfy the same check. Direct calls to blocking file or socket APIs, foreign functions that may block, and blocking synchronization fail admission. An unresolved call target or unverified effect summary prevents admission unless a verified callable bound covers every possible target or the selected native boundary has a reviewed, target-specific contract. Diagnostics should identify the callee and the reachable call path, or the boundary where evidence is missing. [RT-04 effect checking](../../language-design/RT-04/RT-04-TYPE-EFFECT-OWNERSHIP-AND-CAPABILITY-ALTERNATIVES.md#33-checking-and-handling)

Blocking provider work can execute on a separate, bounded blocking pool. On the coroutine side, submitting work and waiting for queue capacity, completion, cancellation or cleanup must themselves satisfy the static requirement. Admission or waiting can suspend the task or return a typed error. The pool must never run the blocking body inline on the executor worker, including when its queue is full. An `async` wrapper alone provides no evidence of where its callees run.

The check concerns blocking operations under the selected provider contracts. It establishes absence of a particular callable effect under those assumptions. CPU-bound loops, scheduling fairness, OS preemption and page faults have separate performance and liveness questions.

```text
ReadStep  = EmptyRequest | Data(count: U64) | End
WriteStep = EmptyRequest | Written(count: U64)

TransferFailure = { error: IoError, transferred: U64, certainty: Exact | LowerBound }
ReadFailure = { transfer: TransferFailure, initialized: U64 }
FileReadFailure = { phase: Open | Read | Decode | Close, error: IoError,
                    consumed: U64, certainty: Exact | LowerBound, cleanup: Option<IoError> }
```

### Byte streams — sync

The module is `stdlib.sync.io`.

```text
io.read_some(&mut SyncByteReader, dst: MutBytes, op: SyncOp) -> Result<ReadStep, ReadFailure>
io.write_some(&mut SyncByteWriter, src: ByteSlice, op: SyncOp) -> Result<WriteStep, TransferFailure>
io.read_exact(&mut SyncByteReader, dst: MutBytes, op: SyncOp) -> Result<Unit, ReadFailure>
io.write_all(&mut SyncByteWriter, src: ByteSlice, op: SyncOp) -> Result<Unit, TransferFailure>
io.read_to_end(&mut SyncByteReader, max_bytes: U64, op: SyncOp) -> Result<Bytes, TransferFailure>
io.copy(&mut SyncByteReader, &mut SyncByteWriter, max_bytes: U64, op: SyncOp)
  -> Result<{ consumed: U64, written: U64, end: Eof | Limit }, CopyFailure>
io.flush(&mut SyncBufferedWriter, op: SyncOp) -> Result<Unit, TransferFailure>
```

### Byte streams — async

The module is `stdlib.async.io`.

```text
async io.read_some(&mut AsyncByteReader, dst: MutBytes, op: AsyncOp) -> Result<ReadStep, ReadFailure>
async io.write_some(&mut AsyncByteWriter, src: ByteSlice, op: AsyncOp) -> Result<WriteStep, TransferFailure>
async io.read_exact(&mut AsyncByteReader, dst: MutBytes, op: AsyncOp) -> Result<Unit, ReadFailure>
async io.write_all(&mut AsyncByteWriter, src: ByteSlice, op: AsyncOp) -> Result<Unit, TransferFailure>
async io.read_to_end(&mut AsyncByteReader, max_bytes: U64, op: AsyncOp) -> Result<Bytes, TransferFailure>
async io.copy(&mut AsyncByteReader, &mut AsyncByteWriter, max_bytes: U64, op: AsyncOp)
  -> Result<{ consumed: U64, written: U64, end: Eof | Limit }, CopyFailure>
async io.flush(&mut AsyncBufferedWriter, op: AsyncOp) -> Result<Unit, TransferFailure>
```

- A valid, live stream with an empty buffer returns `EmptyRequest` without submitting a transfer. For nonempty operations, success reports positive progress in the requested range. A read initializes precisely that prefix of the destination. EOF is distinct from an empty request, interruption, or a temporarily unavailable operation. A regular file can grow after an EOF observation.
- An exact transfer consumes or commits the reported prefix. A lower-bound count reports the known prefix and signals that additional external effects may have occurred. On a read failure, `initialized` identifies the usable destination prefix, which can be shorter than the consumed source prefix. The rest of the caller buffer is unchanged. An adapter that cannot preserve that boundary directly needs staging or a more limited binding. Retry an interruption only when it is safe to resume from an exact known position. Helpers advance the remaining slice and stop on error, cancellation, or zero progress from a provider that promised a nonempty write. The original slice is never implicitly replayed.
- `read_exact` reports `UnexpectedEnd` with the accumulated prefix if EOF precedes the requested size. `read_to_end` accumulates at most the specified bound and can consume one extra byte to detect overflow, included in the failure count. It discards its private buffer on failure. A caller needing incremental recovery uses `read_some`. `copy` reads no more than its bound, distinguishes reaching the bound from observing EOF, and reports independent source and sink counts with their certainty on failure. Buffered bytes can remain undelivered to the sink.
- Unbuffered operations and buffered adapters return the same shapes. Acceptance by a buffer and delivery to the underlying writer are separate observations. `flush` drains the buffer to its underlying writer. It conveys no persistence or peer receipt guarantee. A nonblocking extension can surface `WouldBlock`. The async facade retries readiness races internally while respecting the same deadline and progress rules.
- `IoError` contains a stable kind and operation, optional phase, and optional platform domain/code for diagnostics. Core kinds include `InvalidArgument`, `NotFound`, `AlreadyExists`, `PermissionDenied`, `AuthorityDenied`, `Unsupported`, `Closed`, `Interrupted`, `WouldBlock`, `UnexpectedEnd`, `TimedOut`, `Cancelled`, `LimitExceeded`, `ResourceExhausted`, `NoSpace`, `TypeMismatch`, `CrossDevice`, `Busy`, `NameResolution`, `ConnectionRefused`, `ConnectionReset`, `AddressInUse`, `BrokenPipe`, `TlsVerification`, `Protocol`, `InvalidEncoding`, and `Other`. Native errors without a reliable portable classification use `Other`. Error precedence is specified at the relevant validation or dispatch boundary. Diagnostics omit sensitive path, header, and payload values by default.
- A resource is an opaque, owned handle. One sequential cursor or direction has one active operation. TCP and TLS can support one active reader and one active writer concurrently through a coordinated duplex owner. Close consumes the public handle even if cleanup reports an error. Scoped helpers close after the body settles, preserve its primary failure with a separate cleanup diagnostic, and report a close failure as primary if the body succeeded. Handle slots, invocation IDs, and buffer leases remain private to the provider.
- One deadline covers every phase of a composed operation, including retries. It triggers cancellation when the allowed wait elapses. Return may wait longer for native settlement. An API promising a strict return deadline needs a separately admitted provider contract. A cancelled connect closes all candidate sockets and settles them before reporting cancellation. Cancellation or timeout conveys no rollback. If the operation finishes before the winning cancellation decision, report the completed outcome. Buffer and handle reuse follows the provider's final outcome.

The proposed lifecycle below covers both modes from admission. Sync enters admission on call. Async first captures an operation and enters admission when driven. Abandoning a dormant operation releases its borrows and leaves moved-value cleanup with its scope. After submission, either cancellation or completion can win. Release follows terminal settlement.

```mermaid
stateDiagram-v2
    state Start <<choice>>
    [*] --> Start
    Start --> Admitted: sync call
    Start --> Dormant: async call
    Dormant --> Admitted: first drive
    Dormant --> Abandoned: discard before drive
    Abandoned --> [*]
    Admitted --> Submitted
    Admitted --> Settled: cancel before submission
    Submitted --> CancelRequested: cancel or deadline
    Submitted --> Settled: native completion
    CancelRequested --> Settled: final completion and progress
    Settled --> Released: release invocation leases and publish result
    Released --> [*]
```

A **capability** is an unforgeable runtime grant to act on a resource. The host gives the application a scoped directory, resolver, dialer, or listener permit. Resource operations use the authority attached to the handle and the native rights of the underlying object. A grant can be narrowed at derivation. Policy checks identify the operation, rights, object or endpoint, current grant and limits. Typed effect descriptions tell the Toolchain what may happen. OS containment or a trusted host enforces confinement when untrusted code can otherwise invoke raw providers. Revocation for mediated resources is an admission boundary for new submissions. Already submitted invocations settle under the agreed cancellation policy. Logical byte and handle budgets attach to the operation owner and are settled from the terminal result, with conservative charging where exact accounting is unavailable.

## 5. Files and directories

`Path` is a host-flavoured name representation. It round-trips native components using opaque bytes on POSIX and native UTF-16 code units on Windows, with fallible text conversion and no automatic Unicode normalization or case folding. Pure `path.parse`, `join`, `parent`, `file_name`, `extension`, and `display` do no lookup. Explicit flavour selection permits parsing foreign paths. `RelPath` represents a sequence of strict relative components and rejects roots, drive-relative forms, parent traversal and embedded NUL. The Windows adapter must also distinguish reserved names, device/stream syntax and namespace prefixes. The empty relative path names the capability root where supported by the operation. Native `Path` conversion is independent of parsing a restricted `RelPath`.

### Files and directories — sync

The module is `stdlib.sync.fs`.

```text
fs.open_dir(&SyncDir, path: RelPath, op: SyncOp) -> Result<SyncDir, IoError>
fs.open_file(&SyncDir, path: RelPath, options: OpenOptions, op: SyncOp) -> Result<SyncFile, OpenFailure>
fs.stat(&SyncDir, path: RelPath, op: SyncOp) -> Result<Metadata, IoError>
fs.metadata(&SyncFile, op: SyncOp) -> Result<Metadata, IoError>
fs.read_dir(&SyncDir, op: SyncOp) -> Result<SyncDirEntries, IoError>
SyncDirEntries.next(&mut self, op: SyncOp) -> Result<Option<DirEntry>, IoError>
fs.create_dir(&SyncDir, name: RelPath, op: SyncOp) -> Result<Unit, MutationFailure>
fs.create_dirs(&SyncDir, path: RelPath, op: SyncOp) -> Result<Unit, MutationFailure>
fs.remove_file(&SyncDir, path: RelPath, op: SyncOp) -> Result<Unit, MutationFailure>
fs.remove_empty_dir(&SyncDir, path: RelPath, op: SyncOp) -> Result<Unit, MutationFailure>
fs.rename(&SyncDir, from: RelPath, &SyncDir, to: RelPath, mode: RenameMode, op: SyncOp)
  -> Result<Unit, MutationFailure>
fs.temp_file(&SyncDir, op: SyncOp) -> Result<{ file: SyncFile, path: RelPath }, MutationFailure>
fs.read_bytes(&SyncDir, path: RelPath, max_bytes: U64, op: SyncOp) -> Result<Bytes, FileReadFailure>
fs.read_text_utf8(&SyncDir, path: RelPath, max_bytes: U64, op: SyncOp) -> Result<Text, FileReadFailure>
fs.write_bytes(&SyncDir, path: RelPath, bytes: ByteSlice, options: WriteOptions, op: SyncOp)
  -> Result<Unit, FileWriteFailure>
fs.write_text_utf8(&SyncDir, path: RelPath, text: Text, options: WriteOptions, op: SyncOp)
  -> Result<Unit, FileWriteFailure>
fs.replace_file(&SyncDir, path: RelPath, contents: ByteSlice, durability: Durability, op: SyncOp)
  -> Result<Unit, ReplaceFailure>

SyncFile.seek(&mut self, from: SeekFrom, op: SyncOp) -> Result<U64, IoError>
SyncFile.read_at(&self, offset: U64, dst: MutBytes, op: SyncOp) -> Result<ReadStep, ReadFailure>
SyncFile.write_at(&self, offset: U64, src: ByteSlice, op: SyncOp) -> Result<WriteStep, TransferFailure>
SyncFile.set_len(&mut self, length: U64, op: SyncOp) -> Result<Unit, MutationFailure>
SyncFile.sync_storage(&self, mode: Data | DataAndMetadata, op: SyncOp) -> Result<Unit, IoError>
SyncFile.close(self) -> Result<Unit, IoError>
SyncDir.close(self) -> Result<Unit, IoError>
SyncDirEntries.close(self) -> Result<Unit, IoError>
```

### Files and directories — async

The module is `stdlib.async.fs`.

```text
async fs.open_dir(&AsyncDir, path: RelPath, op: AsyncOp) -> Result<AsyncDir, IoError>
async fs.open_file(&AsyncDir, path: RelPath, options: OpenOptions, op: AsyncOp) -> Result<AsyncFile, OpenFailure>
async fs.stat(&AsyncDir, path: RelPath, op: AsyncOp) -> Result<Metadata, IoError>
async fs.metadata(&AsyncFile, op: AsyncOp) -> Result<Metadata, IoError>
async fs.read_dir(&AsyncDir, op: AsyncOp) -> Result<AsyncDirEntries, IoError>
async AsyncDirEntries.next(&mut self, op: AsyncOp) -> Result<Option<DirEntry>, IoError>
async fs.create_dir(&AsyncDir, name: RelPath, op: AsyncOp) -> Result<Unit, MutationFailure>
async fs.create_dirs(&AsyncDir, path: RelPath, op: AsyncOp) -> Result<Unit, MutationFailure>
async fs.remove_file(&AsyncDir, path: RelPath, op: AsyncOp) -> Result<Unit, MutationFailure>
async fs.remove_empty_dir(&AsyncDir, path: RelPath, op: AsyncOp) -> Result<Unit, MutationFailure>
async fs.rename(&AsyncDir, from: RelPath, &AsyncDir, to: RelPath, mode: RenameMode, op: AsyncOp)
  -> Result<Unit, MutationFailure>
async fs.temp_file(&AsyncDir, op: AsyncOp) -> Result<{ file: AsyncFile, path: RelPath }, MutationFailure>
async fs.read_bytes(&AsyncDir, path: RelPath, max_bytes: U64, op: AsyncOp) -> Result<Bytes, FileReadFailure>
async fs.read_text_utf8(&AsyncDir, path: RelPath, max_bytes: U64, op: AsyncOp) -> Result<Text, FileReadFailure>
async fs.write_bytes(&AsyncDir, path: RelPath, bytes: ByteSlice, options: WriteOptions, op: AsyncOp)
  -> Result<Unit, FileWriteFailure>
async fs.write_text_utf8(&AsyncDir, path: RelPath, text: Text, options: WriteOptions, op: AsyncOp)
  -> Result<Unit, FileWriteFailure>
async fs.replace_file(&AsyncDir, path: RelPath, contents: ByteSlice, durability: Durability, op: AsyncOp)
  -> Result<Unit, ReplaceFailure>

async AsyncFile.seek(&mut self, from: SeekFrom, op: AsyncOp) -> Result<U64, IoError>
async AsyncFile.read_at(&self, offset: U64, dst: MutBytes, op: AsyncOp) -> Result<ReadStep, ReadFailure>
async AsyncFile.write_at(&self, offset: U64, src: ByteSlice, op: AsyncOp) -> Result<WriteStep, TransferFailure>
async AsyncFile.set_len(&mut self, length: U64, op: AsyncOp) -> Result<Unit, MutationFailure>
async AsyncFile.sync_storage(&self, mode: Data | DataAndMetadata, op: AsyncOp) -> Result<Unit, IoError>
async AsyncFile.close(self) -> Result<Unit, IoError>
async AsyncDir.close(self) -> Result<Unit, IoError>
async AsyncDirEntries.close(self) -> Result<Unit, IoError>
```

The path-based `stdlib.sync.fs.write_bytes` and `stdlib.async.fs.write_bytes` are distinct from the baseline descriptor-based `stdlib.write_bytes`. Each file type supplies sequential transfers through its matching `io` module. `sync_storage` requests file persistence in either mode, even when called with `await`. `SeekFrom` uses `Start(U64)`, `Current(I64)`, or `End(I64)`. A result below zero or beyond the provider range fails without changing the cursor.

- **Open and permissions.** `OpenOptions` selects `Read`, `Write`, `ReadWrite`, or `Append` access, plus one creation disposition from `OpenExisting`, `CreateNew`, `OpenOrCreate`, `TruncateExisting`, and `CreateOrTruncate`. Validate combinations before dispatch. Append excludes truncation and positioned writes. Creation uses restrictive permissions by default for temporary files, with explicit portable policy and native extension fields for further control. Keep process cwd, umask and inheritable handles outside the helpers. A truncate-on-open is already a mutation at successful open, even if a later transfer fails. `OpenFailure` includes the error, known or unknown creation/truncation effects, and any cleanup failure after an acquired native handle. On failure it returns no live file. Temporary files have exclusive creation and a name under the supplied directory. The caller owns removing the name or transferring it through publication.
- **Namespace.** Every component is traversed relative to a retained directory under the requested confinement policy. Default content lookup refuses symlinks and Windows name-surrogate reparse points along the path. Entry operations such as `stat` without following and removal may inspect or remove a final link as an entry if the profile supports it. A policy that follows links or crosses mount boundaries has an explicit, separately verified guarantee. Define whether a grant is tied to directory identity or to the current namespace ancestry. This proposal grants a live directory object even when it is renamed. Providers must validate intermediate traversal under their supported race model. A stale cached absolute path and a prefix test cannot implement that promise.
- **Metadata and enumeration.** `Metadata` carries an entry kind, optional logical size and optional timestamps with precision. A directory entry carries a lossless component name and optional type information. Listing is lazy, unordered and may observe concurrent changes, with per-step errors. Identity tests use live handles and a provider-backed comparison when needed. A metadata lookup observes a point in time and grants no right to use the same name later. A regular-file open validates the opened object under the provider profile.
- **Writes and positioning.** Sequential operations advance the owned cursor by accepted bytes. Positioned operations preserve it, and `write_at` checks the open mode and range. Truncation does not reposition the handle. Append makes one admitted native append operation per reported partial write. A multi-call `write_all` can interleave with other writers. Positioned and concurrent mutation guarantees depend on the provider and object class. A read-to-end bound applies even when metadata changes. Text adapters use strict UTF-8 with no implicit newline conversion or BOM handling. Whole-file readers close the file before returning, preserving the read/decode error and known progress if cleanup also fails.
- **Publication and persistence.** `rename` has explicit `NoReplace` and `Replace` modes. A profile admitting either mode guarantees its namespace operation at a single visibility point within the supported filesystem. On independent filesystems report `CrossDevice`. A separately named copy/remove workflow can then expose its own partial effects. `replace_file` creates a temporary file in the destination directory, writes all bytes and publishes by same-directory replacement. `Durability` selects namespace visibility or a supported crash-durable publication policy. The latter requires the provider's data and directory persistence steps and reviewed storage assumptions. If a namespace commit happens and later synchronization fails, `ReplaceFailure` reports publication separately as `Unpublished`, `Published` or `Unknown`, plus phase, error and cleanup diagnostic. `MutationFailure` likewise distinguishes unchanged, changed, partial or unknown effects. `FileWriteFailure` carries open/write/close phase, transfer progress, possible creation or truncation effects and a cleanup diagnostic. Automatic retries stop at unknown or partially applied namespace mutations.
- **Later file extensions.** Plan both modes for `copy_file`, recursive tree operations, link operations, lock acquisition, vectored I/O, mapping/unmapping, and native attribute queries when a provider can preserve their contracts. Keep traversal limits, symlink behavior and partial effects explicit. For watches, the sync iterator waits in `next` and the async stream suspends in `next`. Both report overflow and the need to rescan. Access to an established memory mapping uses ordinary memory operations. The async provider must account for potentially blocking page faults before offering a nonblocking mapped access abstraction. A native zero-copy optimization must preserve the observable copy contract.

## 6. Network

Typed `IpAddr`, `SocketAddr` (IP with port, and IPv6 zone where applicable), `HostName` and `Url` have pure parsing and formatting operations. Preserve a normalized hostname separately from the IP actually connected. `Resolver`, `Dialer`, `ListenPermit`, and `DatagramPermit` are host-issued resources. A host policy grants DNS queries, destination connection, local bind, and datagram send/receive independently. A listener's scope limits local bind and accepted connections. A datagram socket retains endpoint policy for each send and for delivery to the caller. Capability and endpoint checks continue after resolution, including alternate addresses and redirects. A name match alone does not grant every resolved address. A provider with hidden address selection can admit address-based policies only if it can enforce them itself.

### Network — sync

The `stdlib.sync` namespace supplies `net`, `tcp`, `udp`, `tls`, and `http`.

```text
net.resolve(&Resolver, name: HostName, family: Any | V4 | V6, op: SyncOp)
  -> Result<List<IpAddr>, IoError>
tcp.connect(&Dialer, target: Endpoint, op: SyncOp) -> Result<SyncTcpStream, IoError>
tcp.listen(&ListenPermit, address: SocketAddr, options: ListenOptions, op: SyncOp)
  -> Result<SyncTcpListener, IoError>
SyncTcpListener.accept(&mut self, op: SyncOp) -> Result<{ stream: SyncTcpStream, peer: SocketAddr }, IoError>
SyncTcpStream.shutdown_write(&mut self, op: SyncOp) -> Result<Unit, IoError>
SyncTcpStream.local_addr(&self) -> SocketAddr
SyncTcpStream.peer_addr(&self) -> SocketAddr

udp.bind(&DatagramPermit, address: SocketAddr, op: SyncOp) -> Result<SyncUdpSocket, IoError>
SyncUdpSocket.send_to(&mut self, dst: SocketAddr, packet: ByteSlice, op: SyncOp)
  -> Result<Unit, DatagramFailure>
SyncUdpSocket.recv_from(&mut self, dst: MutBytes, op: SyncOp)
  -> Result<{ peer: SocketAddr, copied: U64, truncated: Bool }, DatagramFailure>

tls.connect(SyncTcpStream, identity: ServerIdentity, config: &ClientTlsConfig, op: SyncOp)
  -> Result<SyncTlsStream, IoError>
tls.accept(SyncTcpStream, config: &ServerTlsConfig, op: SyncOp) -> Result<SyncTlsStream, IoError>
SyncTlsStream.finish_write(&mut self, op: SyncOp) -> Result<Unit, IoError>

http.client(&HttpPermit, config: ClientConfig) -> Result<SyncHttpClient, IoError>
SyncHttpClient.send(&self, request: SyncRequest, op: SyncOp) -> Result<SyncResponse, HttpFailure>
http.serve(SyncHttpListener, handler: SyncHandler, limits: ServerLimits, op: SyncOp)
  -> Result<Unit, IoError>
SyncTcpStream.close(self) -> Result<Unit, IoError>
SyncTcpListener.close(self) -> Result<Unit, IoError>
SyncUdpSocket.close(self) -> Result<Unit, IoError>
SyncTlsStream.close(self) -> Result<Unit, IoError>
SyncHttpListener.close(self) -> Result<Unit, IoError>
SyncHttpClient.close(self) -> Result<Unit, IoError>
SyncHttpBody.close(self) -> Result<Unit, IoError>
```

### Network — async

The `stdlib.async` namespace supplies `net`, `tcp`, `udp`, `tls`, and `http`.

```text
async net.resolve(&Resolver, name: HostName, family: Any | V4 | V6, op: AsyncOp)
  -> Result<List<IpAddr>, IoError>
async tcp.connect(&Dialer, target: Endpoint, op: AsyncOp) -> Result<AsyncTcpStream, IoError>
async tcp.listen(&ListenPermit, address: SocketAddr, options: ListenOptions, op: AsyncOp)
  -> Result<AsyncTcpListener, IoError>
async AsyncTcpListener.accept(&mut self, op: AsyncOp) -> Result<{ stream: AsyncTcpStream, peer: SocketAddr }, IoError>
async AsyncTcpStream.shutdown_write(&mut self, op: AsyncOp) -> Result<Unit, IoError>
AsyncTcpStream.local_addr(&self) -> SocketAddr
AsyncTcpStream.peer_addr(&self) -> SocketAddr

async udp.bind(&DatagramPermit, address: SocketAddr, op: AsyncOp) -> Result<AsyncUdpSocket, IoError>
async AsyncUdpSocket.send_to(&mut self, dst: SocketAddr, packet: ByteSlice, op: AsyncOp)
  -> Result<Unit, DatagramFailure>
async AsyncUdpSocket.recv_from(&mut self, dst: MutBytes, op: AsyncOp)
  -> Result<{ peer: SocketAddr, copied: U64, truncated: Bool }, DatagramFailure>

async tls.connect(AsyncTcpStream, identity: ServerIdentity, config: &ClientTlsConfig, op: AsyncOp)
  -> Result<AsyncTlsStream, IoError>
async tls.accept(AsyncTcpStream, config: &ServerTlsConfig, op: AsyncOp) -> Result<AsyncTlsStream, IoError>
async AsyncTlsStream.finish_write(&mut self, op: AsyncOp) -> Result<Unit, IoError>

http.client(&HttpPermit, config: ClientConfig) -> Result<AsyncHttpClient, IoError>
async AsyncHttpClient.send(&self, request: AsyncRequest, op: AsyncOp) -> Result<AsyncResponse, HttpFailure>
async http.serve(AsyncHttpListener, handler: AsyncHandler, limits: ServerLimits, op: AsyncOp)
  -> Result<Unit, IoError>
async AsyncTcpStream.close(self) -> Result<Unit, IoError>
async AsyncTcpListener.close(self) -> Result<Unit, IoError>
async AsyncUdpSocket.close(self) -> Result<Unit, IoError>
async AsyncTlsStream.close(self) -> Result<Unit, IoError>
async AsyncHttpListener.close(self) -> Result<Unit, IoError>
async AsyncHttpClient.close(self) -> Result<Unit, IoError>
async AsyncHttpBody.close(self) -> Result<Unit, IoError>
```

`http.client` is an ordinary constructor in each namespace. It checks local configuration and grant availability. DNS, proxy discovery if supported, and dialing take place during `send`. The two TCP address accessors return immutable snapshots recorded when the stream is created. These immediate operations retain mode-specific handle types.

`SyncRequest` and `AsyncRequest` share method, URL, and header values. Their streaming bodies implement the corresponding byte reader. `SyncResponse` and `AsyncResponse` own a `SyncHttpBody` and `AsyncHttpBody`, respectively. Consume, drain, or close a body using its mode. A `SyncHandler` runs synchronously on the server's calling thread or configured request workers. An `AsyncHandler` can suspend and runs in a bounded child task of the serving scope. Serving waits for admitted requests and cleanup to settle according to the configured shutdown policy.

- **DNS and TCP.** A hostname endpoint uses a resolver attached to the dialer, can stagger IPv6 and IPv4 candidates, shares one operation deadline and closes losing attempts. A successful connect owns one stream. TCP is an ordered byte stream with no message boundaries. Positive-size read returning EOF means peer write-side closure after queued bytes drain. Local write shutdown leaves reading possible. Close consumes the local handle, and completion of a write alone gives no application-level delivery receipt. Listener accept returns a new owned stream. Closing the listener leaves accepted streams owned by their callers. Bind options expose address family explicitly and use a documented backlog policy. Dual-stack behavior needs an explicit profile.
- **UDP.** An empty packet is a valid datagram. Each successful receive consumes one admitted message and each successful send dispatches one message. A scoped receiver can discard a denied packet internally before delivering an admitted one. Its deadline and resource policy still apply to this work. Receive into too small a buffer returns the copied prefix and `truncated = true` and discards the rest of that message. A provider that cannot reliably detect truncation must decline this contract. Sending an oversized packet fails and never becomes a stream-style partial write. `DatagramFailure` carries the error and the known, absent or unknown dispatch/consumption effect. Successful send is local acceptance without delivery or ordering guarantees. Publish optional connected UDP, multicast and ancillary metadata as explicit extensions.
- **TLS.** TLS is a separate wrapper over an owned TCP stream. It consumes that stream even if the handshake fails and settles its cleanup. Use a maintained host/library provider, explicit trust source, verified server identity, and ALPN (application-layer protocol negotiation). Keep client certificates and server key material optional and scoped to the provider. Report verified closure with `close_notify` separately from an unexpected transport EOF, and separate authenticated shutdown from transport release. Enable protocol versions and trust capabilities through the provider profile. [Happy Eyeballs v2, RFC 8305](https://www.rfc-editor.org/rfc/rfc8305), [TLS 1.3, RFC 8446](https://www.rfc-editor.org/rfc/rfc8446)
- **HTTP.** A request carries method, typed URL, ordered multi-valued headers and a streaming body. A response carries status, headers and an owned body reader, with optional trailers after body completion. HTTP error statuses remain valid responses. The client owns pooling and closes its pool on shutdown under an explicit active-body policy. The caller drains or closes each body. Limits control headers, body buffering, deadlines, pool size and server concurrency. The initial native client starts with HTTP/1.1 over TCP/TLS. The send deadline covers response headers. Body reads have their own operations, and a caller can reuse the same absolute deadline across both phases for an end-to-end budget. Make proxy selection, redirects, cookies and decompression explicit policies. Default to direct connections, no redirect following and no implicit replay after possible request transmission. Implementations report request failure side effects as known absent, possible, or known submitted, together with error phase. Explicit redirect/retry policies recheck authority and need a replayable body and clear method and attempt rules. Servers own their listening endpoint and dispatch a streamed request to a handler. `HttpListener` is a host-provided request endpoint or an adapter over a permitted TCP listener and optional TLS configuration. The server contract must define response commitment, per-request cleanup and graceful shutdown before server support is published. [HTTP semantics, RFC 9110](https://www.rfc-editor.org/rfc/rfc9110), [Fetch Standard](https://fetch.spec.whatwg.org/)

Unix-domain sockets and Windows named pipes can expose mode-specific streams via separate native endpoint types and authority. Connected UDP, multicast and ancillary metadata use the matching datagram surface. WebSocket, HTTP/2, HTTP/3 and QUIC, service discovery and raw sockets have separate profiles. Native implementations can offer sync calls or async operations if the provider can meet the corresponding contract. Browser WebSocket and HTTP host imports belong to the async surface. HTTP client support is independently deployable from raw networking and server support.

## 7. Providers and target profiles

A **provider** implements public operation contracts for an exact target and runtime environment. One provider may use libc, direct syscalls, Win32/Winsock, or host imports. At build time, the Toolchain selects an eligible SPG binding for every reached operation. At startup, the selected adapter obtains resources and validates the host facilities it needs. Per-operation checks handle additional restrictions of a backing filesystem, endpoint, or grant.

```mermaid
flowchart TD
    App["Application"] --> Sync["Sync interface and caller wait"]
    App --> Check{"Coroutine call closure verified for the target binding?"}
    Check -->|Blocking or unresolved| Rejected["Reject coroutine admission"]
    Check -->|Verified| Async["Async interface and task suspension"]
    Sync --> Gate["Runtime provider, live grant and budget"]
    Async --> Gate
    Gate --> Posix["POSIX libc or native Linux ABI"]
    Gate --> Win["Win32 and Winsock"]
    Gate --> Host["WASI or browser imports"]
    Gate --> Other["Explicit firmware or memory provider"]
    Posix --> Done["Settle native result and normalize progress"]
    Win --> Done
    Host --> Done
    Other --> Done
    Done --> Sync
    Done --> Async
```

For a coroutine entry, the proposed Toolchain check evaluates the selected binding and its reachable effects before execution. At runtime, either mode checks the live grant and budget and maps provider completion to its shared result types. A provider and a grant are both necessary. For example, an adapter can implement TCP while a particular invocation lacks a permitted route.

| Target or host | Files and directories | Network and execution | Guarantee to validate or condition on |
| --- | --- | --- | --- |
| Linux x86-64, then other registered Linux targets | Start with libc `openat`, `fstatat`, directory enumeration, `pread`/`pwrite`, `fsync` and relative rename. Use an admitted resolution mechanism such as `openat2` for operations requiring stronger confinement, with exact flags and backing recorded. Raw x86-64 equivalents can reuse the existing syscall catalog for its exact ABI. | libc sockets and `getaddrinfo` initially. Use nonblocking sockets with `epoll` when adding async, plus bounded workers for regular files and blocking DNS. Consider `io_uring` only with validated operation and cancellation support. Raw transport can share the higher-level resolver and TLS providers. | Distinguish readiness from completion, capture errno at the ABI boundary, and establish an explicit SIGPIPE policy. Match append placement, confined lookup, rename modes and persistence to the backing. Test each architecture's actual layouts and calling convention. [Linux syscall package](https://github.com/aivibeflow/LLMLang/blob/07a9585bc839175fce0f51f21b91e0826656194e/draft/packages/linux.syscalls/README.md), [openat2](https://man7.org/linux/man-pages/man2/openat2.2.html), [epoll](https://man7.org/linux/man-pages/man7/epoll.7.html) |
| macOS / BSD | libc relative calls, plus platform-specific rename and sync facilities where their required guarantees are available. | BSD sockets and `kqueue` for socket readiness where supported. Bounded workers for blocking file and resolver calls. | Validate the actual OS/filesystem pair, including case behavior, retained-root resolution, durability semantics and socket signal handling. FreeBSD research or support would require an eligible target in the toolchain. [BSD kqueue](https://man.freebsd.org/cgi/man.cgi?query=kqueue&sektion=2), [RFC target bindings](../../../draft/RFC.md#platform-specific-bindings) |
| Windows x86-64 / AArch64 | Use wide Win32 names and handle I/O such as `CreateFileW`, `ReadFile`/`WriteFile` and `FlushFileBuffers`. Implement rooted grants through a reviewed handle-relative mechanism or a broker whose namespace guarantees match the profile. | Winsock for TCP/UDP. Use bounded workers early or overlapped I/O with IOCP. Retain the operation and buffer until completion, including after `CancelIoEx`. | Account for drive and UNC paths, reparse points, share modes, delete/rename after open, and separate Win32 and Winsock error domains. Prove publication per volume and filesystem. [Windows paths](https://learn.microsoft.com/en-us/windows/win32/fileio/naming-a-file), [CreateFileW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew), [IOCP](https://learn.microsoft.com/en-us/windows/win32/fileio/i-o-completion-ports), [CancelIoEx](https://learn.microsoft.com/en-us/windows/win32/api/ioapiset/nf-ioapiset-cancelioex) |
| Android / iOS | Reuse the supported POSIX subset within app containers or implement a provider for user-approved document handles. Treat platform document URIs as separate resource identifiers. | Use system resolver and socket APIs when the app has the relevant access, and use platform TLS/HTTP services where they can satisfy the selected contract. | Validate application entitlements and permissions, foreground/background lifecycle, and security-scoped resources independently of the registered target pair. [RFC target bindings](../../../draft/RFC.md#platform-specific-bindings) |
| WASI component host | Use descriptor resources from host preopens for relative operations. Implement only compatible path, metadata and mutation semantics. | Import versioned socket and resolver interfaces when exposed, or HTTP directly as a separate host interface. Map host polling and stream completion. | Check the selected WIT version, host policy, rights and supported features at instantiation. Availability varies by host even for the same Wasm artifact. [WASI releases](https://wasi.dev/releases), [filesystem](https://github.com/WebAssembly/wasi-filesystem), [sockets](https://github.com/WebAssembly/wasi-sockets), [HTTP](https://github.com/WebAssembly/wasi-http) |
| Browser | Use origin-private storage or explicitly delivered file/directory handles. Publish the exact subset supported by the browser and the user grant. | Fetch with streams and abort for HTTP. Browser JavaScript has no general TCP/UDP or listening socket API. | Publish a separate web HTTP profile for CORS, credentials, forbidden headers, restricted redirects, implicit transport behavior and inaccessible peer addresses. If the browser cannot meet redirect visibility or address-policy requirements, decline the stricter HTTP profile. [MDN File System API](https://developer.mozilla.org/en-US/docs/Web/API/File_System_API), [Fetch Standard](https://fetch.spec.whatwg.org/) |
| Freestanding / RTOS | Supply an explicit board or RTOS provider, for example a filesystem on flash, with documented path and persistence semantics. Memory-only implementations expose their own storage scope. | Integrate a board or RTOS network stack through an explicit provider. Declare storage and socket availability independently. | Bound memory and pending work. Validate power-loss behavior and scheduling per target. Include only components granted or linked in the application profile. [LLMLang embedded studies](../embedded-and-kernels/README.md) |

Each profile advertises its modes per operation and backing. For Linux and macOS/BSD, sync can wait on the calling thread and async can use socket readiness plus bounded workers for blocking filesystem and resolver work. On Windows, sync can use blocking Win32 and Winsock calls, while async can combine overlapped I/O and IOCP with bounded workers for calls without a suitable completion API. Mobile sync uses the compatible native facilities and mobile async can use platform callbacks or bounded workers. WASI sync requires a host that admits a blocking wait, while WASI async requires pollable or asynchronous host resources and an integrated executor. Browser Fetch and asynchronous file handles are async bindings. A restricted synchronous origin-private file provider may be evaluated separately for a browser worker. A freestanding target can publish sync bindings directly and add async bindings when its interrupt or RTOS integration can settle operations without blocking its executor. These are candidate mappings, not claims of present support.

Use the same interface revision within a mode across providers that implement the same contract. The first Linux libc and raw implementations can be built in **separate package versions or compositions**. Each publishes one binding per interface and target under the existing SPG key, along with exact dependency and runtime pins. A future selection scheme for multiple providers in one version would need a separate design. Tests and evidence name the mode, package version, selected provider implementation, ABI/host version, facility set and backing. A runtime facility check returns `Unsupported` before an effect when an already linked operation lacks the requested guarantee. Missing reachable target bindings follow the existing build error. Provider feature descriptions are part of this proposal and do not require new SPG columns for the first slice.

## 8. Implementation order and validation method

1. **Sync file slice on Linux x86-64.** Start with a host-supplied root, single-component regular-file opens, bounded sequential I/O, metadata on open handles and close. Expose open/create/truncate effects and write prefixes. Use the existing libc and raw Linux evidence to design two adapters with identical public outcomes. A bootstrap adapter and the reference fixtures may use C or Rust. Connect new LLMLang interfaces through the project's SPG authoring and native build paths once the necessary types and provider calls are expressible. Preserve the legacy descriptor helper.
2. **Sync namespace and positional I/O.** Add confined multi-component traversal, enumeration, creation and removal, positional operations, and visibility-only replacement within a qualified filesystem. Add durability as an independent claim. Port the small file slice to Windows before enlarging the shared filesystem contract, then exercise a macOS/BSD provider.
3. **Sync transport.** Add numeric-address IPv4/IPv6 TCP connect/listen/accept, byte transfer, half-close and deadlines. Validate localhost on Linux and Windows before releasing shared support. Add DNS, dual-stack selection and UDP message operations. The sync adapter can use nonblocking sockets and bounded waits without language-level async.
4. **Async file and transport slices.** Once task scopes and retained buffer leases are available, implement the same core operations with bounded file-worker dispatch and readiness or completion-based sockets. Require the static blocking check before admitting the async slice. Verify that queued and in-flight cancellation settle correctly while unrelated tasks can progress. Expand the remaining async file and datagram operations after the core cases agree with sync.
5. **Protocol layers and hosts.** Add TLS using a maintained provider, then streaming HTTP clients and servers, with separate bindings for each admitted mode and bounded server concurrency and shutdown. Port independent subsets to WASI, browser and optional freestanding providers. Introduce optimizations against observed contracts and workload measurements when available.

For a bounded local copy, open the source with `Read + OpenExisting` and the target with `Write + CreateNew` under independently scoped directories. Invoke `stdlib.sync.io.copy` and close both sync files, or await `stdlib.async.io.copy` and both closes in the async scope. A sink failure can leave a newly created partial destination and more bytes consumed than written. To publish replacement bytes as one namespace change, use `fs.replace_file` with the required durability level. For a TCP request terminated by write-side EOF, connect using a dialer, write the request, close the write half, then read the response to a bound and close in the selected mode. Await each async I/O operation. A timeout after request transmission leaves its delivery and processing uncertain, so the caller needs an application-level retry rule.

The table describes future conformance tests. Each test compares public outcomes and independently observed bytes, namespace state, message boundaries or resource lifetime. Native errno and message strings are diagnostic data. Use gated schedules for cancellation and local fixtures for networking.

| Boundary | Positive and negative controls |
| --- | --- |
| Files and paths | Compare empty request, short transfer, EOF and unexpected EOF, invalid UTF-8, text with NUL, fail-after-prefix writes, size and offset overflow, cursor preservation and append rejection. Check read/write rights independently of file ownership. |
| Directory capability | Change ambient cwd, rename the granted root, and exercise intermediate symlink or reparse-point refusal, sibling-prefix names, native name round-trip, stale handle reuse and permission revocation before submission. |
| Publication | Exercise concurrent no-replace writers, cross-device refusal, an open destination, and errors before and after the visibility point. For durability claims use filesystem-specific crash/recovery controls and record whether only process exit or device power failure was exercised. |
| TCP and UDP | Use local IPv4 and IPv6. Check partial stream progress, half-close with queued bytes, refusal, cancellation of a pending accept, connection candidate cleanup, empty UDP packet, oversize send and truncation with the next datagram still independent. |
| DNS, TLS and HTTP | Use a controlled resolver and certificates. Check denied resolved endpoints, TLS identity mismatch and abrupt transport EOF, non-2xx streaming responses, rejected redirects, body limits, and cancellation before and after request transmission. |
| Sync and async separation | Run the same ordered file and transport cases in each admitted mode and compare terminal results and effects. Check that constructing a dormant operation performs no requested I/O, that a pending async read leaves another executor task able to run, and that async cancellation cannot release a lease before final settlement. Verify mode-mismatched handles and missing bindings are rejected, and test a sync provider without initializing an executor. |
| Static coroutine admission | Exercise both coroutine kinds. Accept verified synchronous value helpers and bounded offload with suspending waits. Reject direct and transitive blocking calls, a blocking callback or cleanup path, unresolved foreign effects, and target bindings that violate their declared bounds. Exercise a full blocking pool and check that submission neither waits on the worker nor executes the body inline. |
| Adapter settlement and build | Use a controllable provider to deliver completion during and after cancellation. Check exact invocation matching, one terminal outcome, retained leases, cleanup diagnostics and resource limits. Compare eligible and missing bindings and exact provider pins in built artifacts. |

A test run should preserve exact source and provider revisions, platform and backing, commands, parameters and machine-readable outcomes. Fixture replays provide native evidence only for their declared profile. A contract proof needs separate source-to-implementation correspondence and reviewed host assumptions. Run a reference fixture and two providers before claiming the shared profile, and add another profile wherever operations depend on a filesystem or host facility.

## 9. Findings, limits and decision boundary

| Claim | Class | Basis and remaining test |
| --- | --- | --- |
| IO-01. The checked-in stdlib has one descriptor-based I/O interface and target-specific SPG bindings. | Source observation | Inspect §2, the public package records and the RFC at the baseline. Presence of an additional public I/O interface at that revision would change the inventory. |
| IO-02. The Linux studies distinguish zero-length input, terminal progress, open-object identity and cancellation from completed effects. | Bounded experimental result | Use the ledgers and commands linked in §2. Generalization needs independent platform, filesystem and scheduling cases. |
| IO-03. Existing libraries distinguish ordinary streams, datagrams, names, HTTP and scoped host access. | Prior-art claim | Inspect §3 primary documentation for the named operations. The comparison covers semantic interfaces, with no workload or speed claims. |
| IO-04. The proposed facade and provider boundary can preserve the required portable outcomes. | Hypothesis | Exercise H1–H3 using §8. One provider failing partial-effect, confinement, or lifecycle preservation narrows the shared profile. |

Open questions include language-level handle ownership and borrows, generic stream composition, error representation in SPG, representation and scheduling of dormant operations, provider support negotiation per mode, directory confinement under concurrent renames and mount changes, resolver policy, trust-store selection, and cancellation latency in blocking foreign calls. The complete HTTP server, crash durability and general POSIX conformance require separate evidence. Initial Linux scope and backend sequence are proposed priorities.

## 10. Decision traceability and draft impact

The source review can be repeated by inspecting the named repository revision and §3/§7 primary documentation. Executable-report fields and chart generation are inapplicable because this report adds no measured results. Existing numeric observations retain their linked provenance. The existing [terminal settlement fixture](ASYNC-TERMINAL-SETTLEMENT-01/run.py) reproduced its [archived ledger](ASYNC-TERMINAL-SETTLEMENT-01/evidence.json) byte for byte on Linux 6.18.64 x86-64 with CPython 3.12.14 at this report's baseline, using the command in the [settlement report](RT-10-ASYNC-TERMINAL-SETTLEMENT-2026-11-25.md). This replay exercises the earlier CPython fixture. Both diagrams parse with Mermaid 11.12.2. The static check is a design requirement. Compiler integration and the acceptance cases in §8 remain to be implemented. GitHub rendering, independent evidence review and cross-platform execution of the proposed API remain pending.

**Recommendation** — Evaluate the scoped typed facade with the file and TCP slices before standardizing it. Trace the design to [PLAN §5.2](../../../PLAN.md#52-execution-semantics-and-runtime-architecture), [§5.3](../../../PLAN.md#53-posix-architecture-and-conformance), [LL-014](../../../PLAN.md#ll-014--choose-the-llmlang-facing-posix-api-shape), [LL-015](../../../PLAN.md#ll-015--define-the-first-portable-and-native-runtime-vertical-slices) and [LL-017–LL-019](../../../PLAN.md#ll-017--define-the-trusted-low-level-runtime-boundary). This is an exploratory report with no draft specification change, accepted decision or conformance claim. Under the [quality review protocol](../../research-management/QUALITY-REVIEW-PROTOCOL.md), traceability, inspectable method, evidence classification, falsifiers and decision status are documented for Q1–Q5. Independent gate review is pending.
