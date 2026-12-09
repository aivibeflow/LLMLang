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
with the default C compiler (or `CC`), `nm`, and `readelf`. This is the
functional check used by repository-structure discovery. It compiles both
translation units at O0 and O3, links them with the compiler's default
linker, and runs the resulting executable.
It checks argument zero exclusion, empty and non-UTF-8 arguments, bounded
short input, EOF, stdout and stderr bytes, actual `EBADF` and `ENOSPC`, and
distinct normal exit statuses. The host object may refer only to its program
entry and libc's `__errno_location`, `read`, `strlen` and `write`. The linked ELF lists only `libc.so.6`
as a dynamic dependency. The host toolchain's startup objects still need exact pins before
an adopted bootstrap. Both modes passed with GCC 14.2.0 and GNU Binutils 2.44.

## Link evidence for the C11 probe

Run `python3 -B tools/bootstrap/check_counted_host_link.py` explicitly
with the supported Linux x86-64 GCC and GNU ld.bfd glibc profile. This
check is outside default Python discovery. It forces GNU ld.bfd PIE
linking with LTO and the linker plugin disabled. It adopts the trace-and-hash
principle from the [RT-10 libc probe](../../../research/runtime-and-systems/RT-10/POSIX-CROSS-LIBC-01/run.py).
The separate caller is a direct object. The host object is the one member
of a project archive. The gate matches the distinct paths in the doubled
GNU ld trace against the map's `LOAD` entries. It checks the member trace
against the map's inclusion list and hashes the uniquely named member
against the original object bytes. Group rescans may repeat trace entries.

The declaration covers the project inputs, five startup objects, the
glibc and libgcc linker scripts, their two runtime archives and their
three shared objects. External scripts are accepted only in the two
observed `GROUP` forms with the exact resolved operands. GNU ld's internal
PIE script is covered by the linker executable identity rather than
parsed as a separate input. Regular archives are required. Thin archives
and ambiguous trace or map records fail the check.

To retain the exact artifacts and machine-readable receipts, use a new
directory:

```sh
LLMLANG_HOST_LINK_EVIDENCE_DIR=/tmp/llmlang-host-link-example \
  python3 -B tools/bootstrap/check_counted_host_link.py
```

Each optimization directory retains the two actual ELFs, the project
objects and archives, both trace/map pairs, and `evidence.json`. The
receipt records compiler and linker identities, input hashes and roles,
selected member identities, and hashes of the trace, map and same ELF
that the probe executed. Both O0 and O3 passed with GCC 14.2.0 and GNU
ld 2.44. The negative caller executes `kept_static_call` from an extra
archive and returns 66. It still lists only `libc.so.6` in `NEEDED`,
but the undeclared archive is refused. The positive link is also
refused if its declaration requires an additional direct object.

The declaration is resolved on the selected test machine. This evidence
does not adopt a production toolchain or prove the full static closure
of an arbitrary link. Startup-object pins, other linker formats, and
proof over runtime-loaded files are outside this probe.

## Authored LLMLang interoperability

Run `python3 -B tools/bootstrap/test_counted_host_mcp.py /path/to/llmlang-server`
from the repository root with `RUSTC` selecting a native Rust compiler.
The fixture uses ordinary MCP authoring, commit, and `build_package`.
The existing Linux C import profile admits `CMutPtr<U8>, U64` and
`I32, CConstPtr<U8>, U64`. The caller borrows one initialized local
byte for each synchronous call and supplies a count of one. There is
no allocation, retry, or new foreign effect declaration. The same
fixture requests automatic expansion of an explicitly unsafe
`"&mut [U8]"` parameter and checks
`ValidationFailed: unsupported C import type "&mut [U8]"` on Linux.

The recorded run used GCC 14.2.0, Rust 1.85.1, and daemon artifact
`16284330111` from frozen #1046 head
`9126b4f564bb7efcc5e92bb188806a69ca2a87f1` (ZIP SHA-256
`61e9e64bead36647034fa4d2ed815c3539f6be1e6aaf420defccfb8fcb9a9bac`).
The C compile and archive commands ran once with each of `-O0` and
`-O3`. Only temporary paths are shown symbolically below.

```sh
cc -std=c11 -D_POSIX_C_SOURCE=200809L -DLLMLANG_BOOTSTRAP_HOST_NO_ENTRY \
  -pedantic-errors -Wall -Wextra -Werror -fPIC -O0 \
  -c tools/bootstrap/host-boundary/counted_host.c -o "$work/counted_host.o"
ar rcs "$work/libcounted_host.a" "$work/counted_host.o"
```

MCP selected `linux-x86_64`, `optimize: false` and `optimize: true`,
and passed the corresponding archive by digest. The captured native
invocations were:

```sh
rustc --edition=2021 --target x86_64-unknown-linux-gnu --crate-name llmlang_native \
  --crate-type bin -C overflow-checks=yes -C target-cpu=x86-64 -L "$build" \
  -l static=llmlang_import_5a5c97e2ea8febfb62a63783f3b7e3ade87318fa7d5e3127a7e37813051ee7de \
  -C debuginfo=2 -o "$output" "$build/package.rs"
rustc --edition=2021 --target x86_64-unknown-linux-gnu --crate-name llmlang_native \
  --crate-type bin -C overflow-checks=yes -C target-cpu=x86-64 -L "$build" \
  -l static=llmlang_import_aaf9fe698b90981f7218edc799b4aa1b241916aba61af2253cee7179429458bd \
  -C debuginfo=2 -C opt-level=3 -o "$output" "$build/package.rs"
```

Both runs produced the following results. Bytes are shown in hexadecimal.

| stdin | stdout | stderr | Status |
| --- | --- | --- | ---: |
| Empty | Empty | Empty | 47 |
| `00` | `00` | Empty | 37 |
| `ff` | `ff` | Empty | 37 |
| `ff` | `/dev/full` reports `ENOSPC` | Empty | 49 |

The fixture exercises one-byte borrowing through the real C read and write
symbols. Borrowed argv, larger LLMLang buffer extents, and a Rust-free
bootstrap remain outside this evidence. The generated executable uses
the existing hosted Rust route.

## Bounded package-file reads

The [v24 directory transport](../v24_own_directory_io.rs) constructs paths
from native argv bytes and an optional `LLMLANG_BOOTSTRAP_DEPENDENCIES`
value. It requires absolute package and dependency roots. It reads the
exact `package.json` declaration before selecting the directory route.
It then reads the frozen table inventory using the prepared lengths,
prefixes each input with its little-endian length, and authenticates the
bundle before projecting source. The [preparation tool](../v24_own_directory.py)
caps each file at 1 MiB. The [snapshot staging tool](../v24_own_package.py)
checks the inventory and copies matching bytes into a prepared bundle.

| Directory transport operation | Existing Linux x86-64 boundary |
| --- | --- |
| Byte paths and path resolution | [stdlib open](../../../draft/packages/stdlib/README.md) accepts native byte slices and rejects embedded NUL. It opens with `syscalls::openat` and keeps the returned descriptor within its affine `File`. Absolute-root and environment selection remain launcher policy. |
| Regular-file admission | stdlib uses nonblocking open and checks the opened descriptor with `syscalls::fstat`. The Rust transport also uses `O_NOFOLLOW` for the final component. Public stdlib open follows a final symlink to a regular file. |
| Exact, bounded input | Use `read_exact` on a caller-provided slice, then a one-byte `read_exact` on the same owner. EOF on the first read is short input. EOF on the one-byte probe confirms the declared extent. Both calls reuse the stdlib interruption policy. No size query or second path lookup is needed. |
| Release and publication | Ordinary scope cleanup releases the file on every exit. The caller may publish the filled slice only after success. A failed read can already have modified the prefix. Digest, inventory, identity, and framing checks remain with the authored reader. |

Run the focused evidence via ordinary MCP:

```sh
RUSTC=/path/to/rustc Z3=/path/to/z3 \
  python3 -B tools/bootstrap/check_directory_read_mcp.py /path/to/llmlang-server
```

The fixture imports the checked-in `builtin` 0.4.32, `syscalls` 39, and
`stdlib` 0.9.41 in that order. It passed at O0 and O3 with frozen #1049
daemon artifact `16286471996` from `cc2da6cb00f76db952e324f9984ac60af3027c63`,
Rust 1.85.1, and Z3 4.13.3. It preserves all 165 bytes of the current v24
package declaration through a non-UTF-8 filename. The generated program
rejects embedded NUL, missing input, a directory, a FIFO, and short and
long regular files. A final symlink to the same bytes succeeds, which
exposes the difference from the Rust transport.

The same authored extent helper can serve both future emitters once
they can lower its checked stdlib calls and supply bounded writable
storage. For exact v24 directory behavior, the remaining file boundary
is an owned read-only open with atomic final-component no-follow and
same-descriptor regular-file validation. Existing Linux `openat`,
`fstat`, and `close` supply the primitives. The public stdlib interface
does not expose that open policy or a constructor for turning a raw
descriptor into `File`. The current test does not adopt an ownership
boundary or protect a mutable package namespace. Use a private,
prepared workspace for this subset. Keep the manifest and file-length
pins, frame bounds, and bundle authentication checks for any integration.
