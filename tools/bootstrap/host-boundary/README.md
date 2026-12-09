# Counted bootstrap host prototype

This isolated Linux x86-64 System V LP64 prototype exercises a C ABI that a
future emitter can call. No compiler route uses it. The proof compiles the host
and a separate C11 caller and enters through the ordinary C process startup.

## What v24 takes from the host

| Area | Actual v24 support | Existing equivalent or prerequisite |
| --- | --- | --- |
| Process entry | The Rust launcher collects `args_os().skip(1)` into `Vec<Vec<u8>>`, dispatches, and passes an integer to `std::process::exit`. | The generated [hosted LaunchArgs entry](../../../draft/src/server/native/hosted_main.rs) already exercises LLMLang's byte-oriented caller behavior. The prototype exercises the corresponding borrowed C boundary. |
| Streams | The [fixed host primitives](../v24_host_primitives.rs) wrap Rust stdin and stdout, implement `write_all` with retry, progress and flush, and map Rust error kinds. The [directory transport](../v24_own_directory_io.rs) also bounds whole-frame reads and writes complete output. | Linux [syscalls](../../../draft/packages/syscalls/README.md) and [libc](../../../draft/packages/libc/README.md) already expose transfers. [stdlib I/O](../../../draft/packages/stdlib/README.md) owns typed results and retry/progress policy. The prototype forwards one native transfer at a time. |
| Byte storage and framing | `Vec` allocation, copying, append, slice/views, little-endian lengths, and escaping assemble authenticated requests and Rust output. | [Authored framing](../../../draft/packages/bootstrap_spg_framing/README.md) already implements a bounded framing slice. Allocation and owned buffers need a separate exact lifetime and failure contract. |
| Package files and dependency root | Rust `Path`, `var_os`, `OpenOptions`, metadata, and bounded reads select files and assemble their bytes. The directory reader checks regular-file metadata and uses `O_NOFOLLOW` and `O_NONBLOCK`. | Existing ordinary file I/O supplies several primitives. The exact path, metadata and environment policy remains with the compiler route. |
| Hashing | The [link runner](../v24_link_row_policy.py) imports a pinned C `SHA256` implementation and frames the data before admission. | That pinned C boundary already supplies hashing for this route. No hash API is introduced here. |

## Boundary

```mermaid
flowchart LR
    CRT["C startup and native argv"] --> Host["Counted host adapter"]
    Host --> Program["Separately linked program"]
    Program --> Host
    Host --> Libc["libc read and write"]
```

The [header](counted_host.h) uses fixed-width scalars and pointers. CRT startup
supplies NUL-terminated arguments. The program receives a count and a borrowed
vector with `argv[0]` skipped. The checked accessor returns a borrowed byte
pointer and a length without the terminator, or a negative errno with the output
unchanged. The program owns neither the vector nor the strings. It must keep
the count paired with that vector and treat the bytes as read-only.

The transfer caller supplies a live buffer of at least the declared extent.
Empty slices may use a null pointer and return zero without I/O. Oversized
counts, null nonempty buffers, and invalid output stream numbers are refused.
A nonempty input may return zero for EOF. Positive counts report progress.
Failures return negative host errno while preserving the caller's host errno.
The program controls retry, framing, cumulative progress, diagnostics and exit
status. The adapter borrows existing descriptors and uses the process's signal
policy. It does not provide buffering, SIGPIPE handling, or a linker allowlist
for an adopted runtime.

## Reproduction

Run `python3 -B tools/bootstrap/test_counted_host.py` from the repository root
with a C11 compiler, the Linux C toolchain, `nm` and `readelf`. The test separately
compiles both translation units at O0 and O3, then runs the linked executable.
It checks argument zero exclusion, empty and non-UTF-8 arguments, bounded
short input, EOF, stdout and stderr bytes, actual `EBADF` and `ENOSPC`, and
distinct normal exit statuses. The host object may refer only to its program
entry and libc's `__errno_location`, `read`, `strlen` and `write`. The linked ELF lists only `libc.so.6`
as a dynamic dependency. The host toolchain's startup objects still need exact pins before
an adopted bootstrap. Both modes passed with GCC 14.2.0 and GNU Binutils 2.44.
