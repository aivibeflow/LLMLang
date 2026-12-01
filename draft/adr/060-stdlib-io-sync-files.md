# ADR-060 — Define synchronous file I/O in stdlib.io

- **Status** — Accepted
- **Accepted** — 2026-12-01
- **Date** — 2026-12-01
- **Scope** — First public interface for synchronous regular-file I/O
- **Related decisions** — [Native library interoperability](019-bidirectional-native-library-abi.md) · [Ownership and memory model proposal](052-ownership-and-memory-model.md) · [Linux syscall result domains](059-linux-syscall-result-domains.md)

## Context

The current standard library has a raw-descriptor write helper. RT-10
documents a POSIX core and observed behavior for byte progress, EOF,
descriptor identity, and pre-progress interruption. A typed public interface
can carry the file owner's lifetime and the count after partial transfers.
POSIX compatibility callers need the native return and error conventions.
[POSIX runtime study](../../research/runtime-and-systems/RT-10/POSIX-RUNTIME-ARCHITECTURE.md#stage-1--posix-core) · [Regular-file slice](../../research/runtime-and-systems/RT-10/RT-10-POSIX-STARTUP-IO-SLICE-2026-11-25.md) · [Read continuation evidence](../../research/runtime-and-systems/RT-10/RT-10-POSIX-READ-CONTINUATION-PROOF-2026-11-25.md)

## Decision

`stdlib.io` is the LLMLang standard-library namespace for synchronous byte
I/O on regular files. Calls can block the calling thread. The first target
profile is hosted Linux x86-64. The POSIX compatibility interface has its own
contracts for numeric descriptors, flags, return values, and `errno`.
`stdlib.io` exposes typed results and owned handles. It leaves no public
dependency on a particular syscall or libc entry point.

### Public operations

The signatures below describe the source-level interface. `&` denotes a
shared borrow, `&mut` an exclusive borrow, and `[U8]` a byte slice.
These forms express the required access and leave concrete syntax and
canonical SPG signature encoding to the relevant language components.

| Name | Signature |
| --- | --- |
| `open` | `open(path: &Path, options: OpenOptions) -> Result<File, IoError>` |
| `read` | `read(file: &mut File, dst: &mut [U8]) -> Result<ReadOutcome, IoError>` |
| `write` | `write(file: &mut File, src: &[U8]) -> Result<Usize, IoError>` |
| `seek` | `seek(file: &mut File, from: SeekFrom) -> Result<U64, IoError>` |
| `close` | `close(file: File) -> Result<Unit, IoError>` |
| `read_exact` | `read_exact(file: &mut File, dst: &mut [U8]) -> Result<Unit, TransferError>` |
| `write_all` | `write_all(file: &mut File, src: &[U8]) -> Result<Unit, TransferError>` |

| Type | Definition |
| --- | --- |
| `Path` | A path in the target's native representation. The initial Linux profile accepts byte paths, with no embedded NUL. |
| `File` | Opaque, noncopyable owner of one live file handle. Opening creates the owner. Borrowing uses the handle without transferring ownership. Closing consumes the owner. |
| `OpenOptions` | Required fields `access: FileAccess`, `creation: FileCreation`, `truncate: Bool`, and `append: Bool`. |
| `FileAccess` | `ReadOnly`, `WriteOnly`, or `ReadWrite`. |
| `FileCreation` | `OpenExisting`, `OpenOrCreate`, or `CreateNew`. |
| `ReadOutcome` | `Bytes(Usize)`, `Eof`, or `EmptyRequest`. The `Bytes` count is positive and at most the destination length. |
| `SeekFrom` | `Start(U64)`, `Current(I64)`, or `End(I64)`. Each payload is a byte offset. |
| `IoError` | `InvalidInput`, `InvalidAccess`, `Interrupted`, `UnexpectedEof`, `WriteZero`, or `Native(I32)`. On Linux, `Native` carries a positive errno for other operating-system failures. |
| `TransferError` | Required fields `cause: IoError` and `transferred: Usize`. The count is the total successful progress in the current call and is less than the requested length. |

### Opening, seeking, and ownership

- `open` uses normal target path resolution, including the process working directory for a relative path. `OpenExisting` requires an existing entry. `OpenOrCreate` may create a missing entry. `CreateNew` atomically requires a new entry and fails if the name exists. Creation, truncation, and append require writable access. Invalid path representations or option combinations return `InvalidInput`. A successful open yields a regular-file handle with offset zero. Truncation sets the file length to zero during open. In append mode, the operating system selects the end of the file for each underlying write, including each step of `write_all`. New files follow target permission rules. The initial Linux profile requests mode `0666` subject to the process umask and filesystem policy and opens with close-on-exec.
- `seek` sets the current offset from the requested origin and returns the resulting absolute offset. It allows positions past EOF when the target supports them. It does not extend the file. A negative resulting position or an offset outside the target's representable range returns `InvalidInput`.
- `close` consumes the owner on every outcome. The Linux backend makes a single close attempt. A failed close supplies the error and the descriptor number cannot be retried through this interface. The exclusive borrow restricts access through one `File` value. Other handles or processes can still change the underlying file.

### Transfers and errors

- An empty `read` returns `EmptyRequest`, an empty `write` returns zero, and an empty `read_exact` or `write_all` succeeds. These cases perform no transfer and do not move the cursor.
- A nonempty `read` or `write` checks the required access and returns `InvalidAccess` if it is absent. A successful `read` modifies exactly the returned prefix of the destination. A native zero count on a nonempty read returns `Eof` and consumes no bytes. A positive write count reports the accepted source prefix. Zero progress on a successful native write of a nonempty buffer returns `WriteZero`. A native interruption reported before progress returns `Interrupted`. Short success returns the count so the caller can continue from the correct position.
- `read_exact` and `write_all` repeat the corresponding primitive on the remaining slice and retry `Interrupted`. They stop successfully when the slice is exhausted. An early EOF returns `UnexpectedEof` as the cause. Any other error stops the loop and returns its cause and the cumulative count. `read_exact` preserves the previously read prefix. `write_all` does not roll back earlier writes. The count describes reported progress and supplies no atomicity or crash-durability guarantee.
- The backend captures an operating-system error at the failing call and carries it in the returned result. The public contract does not use ambient `errno`. Successful writes and closes provide no persistence guarantee.

```mermaid
flowchart LR
  Open["open succeeds"] --> Owned["Owned File"]
  Owned -->|"read, write, seek, read_exact, write_all"| Owned
  Owned -->|"close consumes File"| Closed["No File returned"]
  Closed --> Success["Success"]
  Closed --> Error["IoError"]
```

The loop on the owned handle represents a temporary exclusive borrow in each
operation. Both close outcomes leave the caller without the handle.

The existing `stdlib.write_bytes(fd: I32, bytes: ByteSlice) -> IoResult`
continues to use its raw-descriptor contract. It retries interruption, leaves
the descriptor open, and returns a positive errno on failure without a progress
count. The seven `stdlib.io` operations define the interface for future package
bindings. Package implementation and end-to-end conformance evidence are
pending.

## Implementation and validation

The initial backend can use the existing typed calls into `linux.syscalls`.
The release gate includes end-to-end coverage for file access and creation
modes, empty transfers and EOF, short progress and interruption, failure after
a successful prefix, seek and append behavior, and owner consumption after
both close outcomes. The accepted interface defines borrowing and ownership
requirements for `File`. General ownership syntax and checking, safe cleanup
integration, and target bindings require their own implementation work. The
first slice leaves buffer adapters, positional and vectored operations,
namespace mutations, and persistence calls for later decisions.
