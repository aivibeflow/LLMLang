# ADR-060 — Define synchronous file I/O in stdlib.io

- **Status** — Accepted
- **Accepted** — 2026-12-01
- **Date** — 2026-12-01
- **Scope** — First public interface for synchronous regular-file I/O
- **Related decisions** — [Native library interoperability](019-bidirectional-native-library-abi.md) · [Ownership and memory model proposal](052-ownership-and-memory-model.md) · [Linux syscall result domains](059-linux-syscall-result-domains.md)

## Context

The previous standard-library write helper accepted a raw descriptor. RT-10
documents a POSIX core and observed behavior for byte progress, EOF,
descriptor identity, and pre-progress interruption. A typed public interface
can carry the file owner's lifetime and the count after partial transfers.
POSIX compatibility callers need the native return and error conventions.
[POSIX runtime study](../../research/runtime-and-systems/RT-10/POSIX-RUNTIME-ARCHITECTURE.md#stage-1--posix-core) · [Regular-file slice](../../research/runtime-and-systems/RT-10/RT-10-POSIX-STARTUP-IO-SLICE-2026-11-25.md) · [Read continuation evidence](../../research/runtime-and-systems/RT-10/RT-10-POSIX-READ-CONTINUATION-PROOF-2026-11-25.md)

## Decision

`stdlib.io` is the LLMLang standard-library namespace for synchronous byte
I/O on regular files and inherited standard streams. Calls can block the
calling thread. The first target profile is hosted Linux x86-64. The POSIX compatibility interface has its own
contracts for numeric descriptors, flags, return values, and `errno`.
`stdlib.io` exposes typed results and owned handles. Public standard-library
I/O results use platform-independent types and meanings. Backends translate
native outcomes to those results, including errors nested in compound
operations. Byte counts and absolute offsets use `U64` on every target.

### Public operations

The signatures below describe the source-level interface. `&` denotes a
shared borrow, `&mut` an exclusive borrow, and `[U8]` a byte slice.
These forms express the required access and leave concrete syntax and
canonical SPG signature encoding to the relevant language components.

| Name | Signature |
| --- | --- |
| `open` | `open(path: &Path, options: OpenOptions) -> Result<File, IoError>` |
| `stdin` | `stdin() -> Result<File, IoError>` |
| `stdout` | `stdout() -> Result<File, IoError>` |
| `stderr` | `stderr() -> Result<File, IoError>` |
| `read` | `read(file: &mut File, dst: &mut [U8]) -> Result<ReadOutcome, IoError>` |
| `write` | `write(file: &mut File, src: &[U8]) -> Result<U64, IoError>` |
| `seek` | `seek(file: &mut File, from: SeekFrom) -> Result<U64, IoError>` |
| `close` | `close(file: File) -> Result<Unit, IoError>` |
| `read_exact` | `read_exact(file: &mut File, dst: &mut [U8]) -> Result<Unit, TransferError>` |
| `write_all` | `write_all(file: &mut File, src: &[U8]) -> Result<Unit, TransferError>` |

| Type | Definition |
| --- | --- |
| `Path` | A path in the target's native representation. The initial Linux profile accepts byte paths, with no embedded NUL. |
| `File` | Opaque, noncopyable owner of one regular-file or standard-stream handle. Borrowing uses the handle without transferring ownership. Closing consumes the owner. |
| `OpenOptions` | Required fields `access: FileAccess`, `creation: FileCreation`, `truncate: Bool`, and `append: Bool`. |
| `FileAccess` | `ReadOnly`, `WriteOnly`, or `ReadWrite`. |
| `FileCreation` | `OpenExisting`, `OpenOrCreate`, or `CreateNew`. |
| `ReadOutcome` | `Bytes(U64)`, `Eof`, or `EmptyRequest`. The `Bytes` count is positive and at most the destination length. |
| `SeekFrom` | `Start(U64)`, `Current(I64)`, or `End(I64)`. Each payload is a byte offset. |
| `IoError` | A portable error enum. Its variants carry no payload. See the error categories below. |
| `TransferError` | Required fields `cause: IoError` and `transferred: U64`. The count is the total successful progress in the current call and is less than the requested length. |

### Opening, seeking, and ownership

- `open` uses normal target path resolution, including the process working directory for a relative path. `OpenExisting` requires an existing entry. `OpenOrCreate` may create a missing entry. `CreateNew` atomically requires a new entry and fails if the name exists. Creation, truncation, and append require writable access. Invalid path representations or option combinations return `InvalidInput`. A successful open yields a regular-file handle with offset zero. Truncation sets the file length to zero during open. In append mode, the operating system selects the end of the file for each underlying write, including each step of `write_all`. New files follow target permission rules. The initial Linux profile requests mode `0666` subject to the process umask and filesystem policy and opens with close-on-exec.
- `stdin()`, `stdout()`, and `stderr()` return owned handles for standard input, output, and error, including pipe redirections. The input handle permits reading. The output and error handles permit writing. Linux duplicates the current descriptor 0, 1, or 2 with `fcntl(F_DUPFD_CLOEXEC, 3)` and uses `F_GETFL` on the duplicate to check access. A missing descriptor, incompatible access mode, or `O_PATH` descriptor returns `InvalidAccess`. A hosted runtime can fill a closed descriptor during process startup. The duplicate shares the underlying open file description, position, and status flags. Closing or dropping the handle closes the duplicate. A pipe does not support seeking and returns `Unsupported`. A write to a pipe with no readers follows the process's `SIGPIPE` policy.
- `seek` sets the current offset from the requested origin and returns the resulting absolute offset. It allows positions past EOF when the target supports them. It does not extend the file. A negative resulting position or an offset outside the target's representable range returns `InvalidInput`.
- `close` consumes the owner on every outcome. The Linux backend makes a single close attempt. A failed close supplies the error and the descriptor number cannot be retried through this interface. The exclusive borrow restricts access through one `File` value. Other handles or processes can still change the underlying file.

### Transfers and errors

- An empty `read` returns `EmptyRequest`, an empty `write` returns zero, and an empty `read_exact` or `write_all` succeeds. These cases perform no transfer and do not move the cursor.
- A nonempty `read` or `write` checks the required access and returns `InvalidAccess` if it is absent. A successful `Bytes(n)` read stores the `n` bytes supplied by the underlying read in `dst[0..n]` and preserves `dst[n..]`. `Eof` and `EmptyRequest` preserve the entire destination. A native zero count on a nonempty read returns `Eof` and consumes no bytes. A positive write count reports the accepted source prefix. Zero progress on a successful native write of a nonempty buffer returns `WriteZero`. A native interruption reported before progress returns `Interrupted`. Short success returns the count so the caller can continue from the correct position.
- `read_exact` and `write_all` repeat the corresponding primitive on the remaining slice and retry `Interrupted`. They stop successfully when the slice is exhausted. An early EOF returns `UnexpectedEof` as the cause. Any other error stops the loop and returns its cause and the cumulative count. `read_exact` preserves the previously read prefix. `write_all` does not roll back earlier writes. The count describes reported progress and supplies no atomicity or crash-durability guarantee.
- Successful writes and closes provide no persistence guarantee.

The `read` interface records `read_writes_prefix(dst)` as an `ensures`
rule in SPG. For the Linux x86-64 adapter, the verifier checks the native
wrapper's use of the exact `syscalls.read` and slice-length implementations,
including the branches translating the result to `Bytes`, `Eof`, or
`EmptyRequest`. The proof uses the pinned Linux `read` boundary's
successful byte-count and destination effects as assumptions. The
condition compares destination bytes before and after the call.
[Exact read continuation evidence](../../research/runtime-and-systems/RT-10/RT-10-POSIX-READ-CONTINUATION-PROOF-2026-11-25.md)

For the exact synchronous Linux provider, ADR-059 supplies an assumed
all-return boundary in addition to the success-only public rule. With
the ADR-052 caller obligations, a prefix of length `p` survives even
on errno. Retry `Interrupted` at exactly the same address and extent
after release. Only positive reported counts extend the prefix. A failed
attempt can change any byte in the unreported suffix. The ordered
concatenation of reported bytes need not cover consecutive stream positions.
That stronger claim needs separate open-file-description position and
content isolation, since different descriptor numbers can share an offset.
No eventual return, finite interruption sequence or retry bound follows.

Only a closed verified process satisfying ADR-052 can use the separate
**ASSUMED** absence of external interference with the descriptor table
and relevant mode flags. Bind this dependency to the acquisition, exact
process graph and provider selections through cleanup. Verify internal
non-interference independently, including every interruption and error
edge. Neither this premise nor owning File isolates offsets or contents,
guarantees progress or durability, or strengthens portable read contracts.

### Portable errors

| Variant | Meaning |
| --- | --- |
| `InvalidInput` | The path representation, option combination, or requested position is invalid or outside the supported range. |
| `InvalidAccess` | A standard descriptor is missing or lacks the requested access, or a transfer requires an access mode the handle does not permit. |
| `NotFound` | A required path entry does not exist. |
| `AlreadyExists` | An exclusive creation request found an existing entry. |
| `PermissionDenied` | Host access policy denies the operation. |
| `NotRegularFile` | Opening the requested entry failed because it is not a regular file. |
| `Interrupted` | The host interrupted the operation. On a transfer this variant means interruption before progress. |
| `UnexpectedEof` | `read_exact` reached EOF with bytes still requested. |
| `WriteZero` | A nonempty write returned zero progress. |
| `StorageFull` | Storage space or the applicable storage quota was exhausted. |
| `Unsupported` | The target or backing filesystem lacks a capability required by the operation. |
| `Other` | The failure has no portable category above. |

The backend captures native failure information at the failing call and
classifies it using the operation and its outcome. On Linux, a missing
required entry (`ENOENT`) maps to `NotFound`, an exclusive-create collision
(`EEXIST`) maps to `AlreadyExists`, and space or quota exhaustion (`ENOSPC`
or `EDQUOT`) maps to `StorageFull`. Unclassified failures map to `Other`,
including when the host gives too little information for a more specific
category. Native domains, error numbers, and host-generated messages are
backend diagnostics kept outside the public result. Callers handle the same
portable category for the same classified failure across backends.

### File handle lifecycle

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

Use `stdlib.io.write` to report the byte count from one write and
`stdlib.io.write_all` to write the entire source slice or report a failure
with its completed prefix length. Both operations borrow an owned writable handle.

## Implementation and validation

The hosted Linux x86-64 source implementation in `stdlib` 0.7.0 binds all
seven operations to LLMLang bodies. It uses `syscalls` for opening,
metadata, transfer, seeking, and closing. The raw syscall return is decoded
at the library boundary. A target-bound `stdlib.File` structure owns
the live descriptor. Its resource declaration controls construction and
release, and automatic cleanup covers early exits after acquisition.
Explicit close consumes the owner and attempts the syscall once, including
when the syscall reports an error. Version 0.9.0 declares its tagged I/O
value types as package enums in the constants table. Earlier structure-backed enum declarations remain readable under their original profile.
Historical `stdlib` 0.6.0 uses the
original five typed builtin interfaces and its native owner.

The release gate includes end-to-end coverage for file access and creation
modes, empty transfers and EOF, short progress and interruption, failure after
a successful prefix, seek and append behavior, and owner consumption after
both close outcomes. Exercise error normalization with known and unmapped
native failures, including errors returned through `TransferError`. The
first slice leaves buffer adapters, positional and vectored operations,
namespace mutations, and persistence calls for later decisions.
