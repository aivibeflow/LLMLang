# RT-10 — Synchronous file I/O for the standard library

**Status** · Analytical synthesis and candidate API · 2026-12-01

**Baseline** · `07a9585bc839175fce0f51f21b91e0826656194e`

**Tracking** · [LL-014, public API shape](../../../PLAN.md#ll-014--choose-the-llmlang-facing-posix-api-shape) and [LL-015, first runtime slice](../../../PLAN.md#ll-015--define-the-first-portable-and-native-runtime-vertical-slices)

**Decision update, 2026-12-01** · [ADR-060](../../../draft/adr/060-stdlib-io-sync-files.md) adopts the seven-operation regular-file interface as `stdlib.io`. The public results use fixed-width byte counts and portable error variants. Backend diagnostics carry any native error details separately. The comparison and evidence below describe the research baseline. Additional operations remain research candidates.

## Question and scope

The question is which blocking regular-file operations LLMLang could expose through a small, typed standard library. The initial comparison assumes local regular files on hosted Linux and byte buffers supplied by the caller. A synchronous call returns after its operation reports an outcome and may block the calling thread. Persistence requires a separate operation. Asynchronous tasks, readiness, pipes, sockets, memory mapping and file locking fall outside the candidate surface. Pipe experiments inform the transfer contract where their premises apply.

### Implementation findings

At the research baseline, `stdlib.write_bytes(fd: I32, bytes: ByteSlice) -> IoResult` is a Linux x86-64 write-all wrapper. It leaves the borrowed descriptor open, retries `EINTR`, continues on short writes, and maps a zero result on a nonempty request to error 5 (`EIO`). An empty slice succeeds without a syscall. An error carries a positive errno and can follow a written prefix whose length the result does not report. The low-level package already has raw wrappers for `openat`, `read`, `write`, `lseek`, `close`, and the Linux equivalents of other native operations below. ADR-059 accepts Linux syscall result domains. The POSIX façade and the ownership model used to express this candidate remain open. [Baseline stdlib](https://github.com/aivibeflow/LLMLang/blob/07a9585bc839175fce0f51f21b91e0826656194e/draft/packages/stdlib/README.md) · [Baseline body](https://github.com/aivibeflow/LLMLang/blob/07a9585bc839175fce0f51f21b91e0826656194e/draft/packages/stdlib/functions.json) · [Linux interfaces](https://github.com/aivibeflow/LLMLang/blob/07a9585bc839175fce0f51f21b91e0826656194e/draft/packages/linux.syscalls/interfaces.json) · [Decision status](../../../draft/ARCHITECTURE-DECISIONS.md)

## Candidate API and prior art

The LLMLang names below describe operations. Method syntax, exact result encodings, option types and package placement are open. ISO C denotes the C23 library, using binary streams for byte I/O. POSIX denotes Issue 8 APIs callable from C. C++ denotes C++23, and the Rust comparison uses Rust 1.91. A dash means no direct operation in that library. Entries are the closest behavioral matches and can differ in error reporting, buffering and ownership.

| Operation | LLMLang candidate | ISO C | POSIX C | C++23 | Rust |
|---|---|---|---|---|---|
| Open, create, truncate or append according to options | `open(path, options)` | `fopen` with modes such as `rb`, `wb`, `ab` or `wbx` | `open`, `openat` with flags | `fstream::open` with open modes | `File::open`, `File::create`, `OpenOptions::open` |
| Read up to the requested byte count | `read(file, buf)` | `fread(buf, 1, n, stream)` plus `feof` and `ferror` | `read` | `streambuf::sgetn` is closest for a count, with different error reporting. `istream::readsome` can return zero based on buffer availability | `Read::read` |
| Write and report possible short progress | `write(file, bytes)` | `fwrite(buf, 1, n, stream)` | `write` | `streambuf::sputn` returns the count accepted by the buffer | `Write::write` |
| Set or query the current offset | `seek(file, from)` | `fseek`, `ftell` | `lseek` | `seekg`/ `tellg` and `seekp`/ `tellp` | `Seek::seek`, `Seek::stream_position` |
| Release the handle with an observable error | `close(file)` | `fclose` | `close` | `fstream::close` sets stream failure state on failure | `File` closes on drop and discards close errors |
| Read the whole requested buffer | `read_exact(file, buf)` | Check byte count, EOF and error from `fread` | Loop over `read` | `istream::read` with stream state and `gcount` | `Read::read_exact` |
| Write the entire input | `write_all(file, bytes)` | Check the byte count from `fwrite` and stream error state | Loop over `write` | `ostream::write` reports stream failure | `Write::write_all` |

The first five rows correspond to the [RT-10 POSIX core](POSIX-RUNTIME-ARCHITECTURE.md#stage-1--posix-core). The last two are derived operations. The baseline `write_bytes` matches the control flow of `write_all` and retains its own raw-descriptor and error contract.

| Additional operation | LLMLang candidate | ISO C | POSIX C | C++23 | Rust |
|---|---|---|---|---|---|
| Read or write at an explicit offset while preserving the current cursor | `read_at`, `write_at` | — | `pread`, `pwrite` | — | Unix `FileExt::read_at`, `FileExt::write_at` |
| Read or write a vector of buffers | `read_vectored`, `write_vectored` | — | `readv`, `writev` | — | `Read::read_vectored`, `Write::write_vectored` |
| Open a name relative to a directory handle | `open_at(dir, path, options)` | — | `openat` | — | — |
| Duplicate a handle with shared cursor state | `try_clone(file)` | — | `dup` | — | `File::try_clone` |
| Query metadata or resize an open file | `metadata(file)`, `set_len(file, size)` | — | `fstat`, `ftruncate` | Path-based `std::filesystem::status`, `file_size`, `resize_file` | `File::metadata`, `File::set_len` |
| Rename or remove a name | `rename`, `remove_file` | `rename`, `remove` | `rename`, `unlink`, plus directory-relative forms | `std::filesystem::rename`, `std::filesystem::remove` | `std::fs::rename`, `std::fs::remove_file` |
| Drain a user-space buffer | `flush` on a buffered writer | `fflush` | `fflush` on a stream | `ostream::flush` | `Write::flush` on `BufWriter` |
| Request file persistence | `sync_data`, `sync_all` | — | `fdatasync`, `fsync` | — | `File::sync_data`, `File::sync_all` |
| Read a whole file into allocated storage | `read_to_end(file, out)`, optional `read_file(path)` | Loop over `fread` | Loop over `read` | Read loop or stream-buffer iterator | `Read::read_to_end`, `std::fs::read` |

C and C++ standard streams can buffer, translate text, or record failure in stream state. POSIX descriptor calls report counts or an operation-specific failure sentinel with `errno`. Rust generally returns `io::Result`. In particular, `read_exact` returns an error on premature EOF and leaves buffer contents unspecified on error. Rust also documents the Linux append caveat for Unix `FileExt::write_at`. An explicit durability request for a file and synchronization of its enclosing directory are distinct on Linux. A completed write, buffer flush, or close alone supplies no crash-durability guarantee. [C23 draft N3096, §7.23](https://www.open-std.org/jtc1/sc22/wg14/www/docs/n3096.pdf) · [POSIX Issue 8](https://pubs.opengroup.org/onlinepubs/9799919799/functions/contents.html) · [C++23 file streams](https://timsong-cpp.github.io/cppwp/n4950/file.streams) · [C++23 stream buffers](https://timsong-cpp.github.io/cppwp/n4950/streambuf) · [C++23 filesystem](https://timsong-cpp.github.io/cppwp/n4950/fs.op.funcs) · [Rust File](https://doc.rust-lang.org/1.91.0/std/fs/struct.File.html) · [Rust OpenOptions](https://doc.rust-lang.org/1.91.0/std/fs/struct.OpenOptions.html) · [Rust Read](https://doc.rust-lang.org/1.91.0/std/io/trait.Read.html) · [Rust Write](https://doc.rust-lang.org/1.91.0/std/io/trait.Write.html) · [Rust Unix FileExt](https://doc.rust-lang.org/1.91.0/std/os/unix/fs/trait.FileExt.html) · [Linux fsync](https://man7.org/linux/man-pages/man2/fsync.2.html)

## Candidate contract and supporting evidence

An owned file handle represents one live descriptor. The descriptor refers to an open file description, which carries the current offset and open status flags. Duplicates share those attributes. Independent opens can reach the same file while keeping independent offsets. Path lookup, live descriptor identity and the underlying file object therefore participate in different contracts. Borrow the handle for transfers and consume it on explicit close. On Linux, retrying a failed close can affect another file after numeric descriptor reuse. A cross-target API must specify the handle disposition on failure and account for platform differences. [File identity study](RT-10-POSIX-FILE-IDENTITY-2026-11-25.md) · [Linux close](https://man7.org/linux/man-pages/man2/close.2.html)

```mermaid
flowchart TD
  Start["Derived transfer has a remaining byte range"] --> Empty{"Range exhausted?"}
  Empty -->|Yes| Done["Return success"]
  Empty -->|No| Call["Issue one read or write on the remaining range"]
  Call -->|"Positive progress"| Advance["Preserve completed prefix and advance by returned count"]
  Advance --> Empty
  Call -->|"Pre-progress interruption"| Retry["Apply retry policy to the same remaining range"]
  Retry -->|Retry| Call
  Retry -->|Report| Error["Return error with progress so far"]
  Call -->|"EOF before read_exact completes, zero write progress, or other error"| Error
```

The diagram shows the proposed loop for `read_exact` and `write_all`. An empty range finishes immediately. A one-call read on a nonempty request distinguishes positive progress from EOF, and a one-call adapter exposes interruption if the backend reports it. A derived operation can retry an interruption before progress. It advances only by the actual count and preserves the completed prefix if a later call fails. The candidate reports cumulative progress with that failure. This would give callers a recovery option beyond the baseline `write_bytes` result. Recovery still depends on stable handle, buffer and file-position assumptions. The loop gives no bound on completion time.

- **Bounded observations.** Regular-file startup reads include counts `2, 2, 1, 0` and observe the resulting shared cursor. A signal handler can run while a restarted read still blocks. At a libc boundary, capture `errno` immediately after the documented failure result. On success it can still contain an older error. [Startup and file I/O](RT-10-POSIX-STARTUP-IO-SLICE-2026-11-25.md) · [Read interruption](RT-10-POSIX-READ-INTERRUPTION.md) · [Libc error carriers](RT-10-LIBC-ERROR-CARRIERS-2026-11-25.md)
- **Bounded observations and conditional proof.** A full-vector read retry overwrites the accepted prefix, and a full-vector write retry can duplicate it. An offset-aware continuation preserves the prefix in both fixtures. The read proof depends on exact bytes and stable observation of the prefix. Counts alone cannot establish that property. [Readv](RT-10-POSIX-READV-TYPED-PROGRESS-2026-11-25.md) · [Writev](RT-10-POSIX-WRITEV-TYPED-PROGRESS-2026-11-25.md) · [Read continuation proof](RT-10-POSIX-READ-CONTINUATION-PROOF-2026-11-25.md)
- **Bounded observations.** An explicit directory handle pins the starting directory across `cwd` changes and rename in the fixture. Symlink traversal and containment require their own contract. A per-call creation mode avoids temporarily changing the process umask in the tested schedules. Linux `pwrite` on an append-enabled description appended in the fixture even with an explicit position. The per-call `RWF_NOAPPEND` control worked on the memory-backed file and failed to enforce placement on the tested overlayfs. A candidate `write_at` can require append to be disabled for the operation or require backend evidence for exact placement. [Directory-relative lookup](RT-10-DIRECTORY-RELATIVE-POSIX-2026-11-25.md) · [Scoped file creation](RT-10-POSIX-UMASK-CONTEXT-2026-11-25.md) · [Append and positioned writes](RT-10-POSIX-APPEND-WRITES-2026-11-25.md)

## Alternatives and trade-offs

A direct POSIX façade offers familiar flags and return conventions to compatibility callers. A typed byte API can express ownership, borrow the destination or source, and carry the operation error without exposing ambient `errno`. C++-style implicit stream buffering offers convenience and adds stream state and deferred error points. A separate buffered adapter keeps those effects explicit. The candidate first slice is `open`, `read`, `write`, `seek`, `close`, `read_exact` and `write_all`. Later features need specific contracts for offset sharing, append placement, namespace authority, allocation limits, or persistence.

## Limitations and decision boundary

The API shape, error taxonomy, retry default, exact reporting of progress on failure, ownership syntax, initial POSIX edition and cross-platform behavior remain design questions. The syscall registry and archived fixtures supply bounded evidence. The proposed public API has no end-to-end conformance result.

### Draft impact

This comparison adds no draft requirements or runtime behavior. The API sketch informs the open work on LL-014 and LL-015.

### Method

This study inspected repository sources and published library contracts and links the original reports for runnable evidence and provenance. The local links and Mermaid syntax were checked. GitHub rendering, native probe replays, proof rechecks and independent review remain unverified. The study contains no new measurements.
