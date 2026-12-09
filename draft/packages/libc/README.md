# LLMLang libc for Linux x86-64

`libc` binding version `58` provides the file, descriptor, errno,
and pthread interfaces backed by the Linux x86-64 runtime and System V C ABI.
The file adapters call the standard `syscalls` package. They convert
Linux error words to `-1` and store the positive error in the active LLMLang
errno slot. Successful calls preserve that slot.

Import these directories through MCP using `import_package` in order.

1. [`draft/packages/builtin`](../builtin/README.md), binding version `0.4.32`.
2. [`draft/packages/syscalls`](../syscalls/README.md), binding version `39`.
3. `draft/packages/darwin_io`, binding version `0.3.0`.
4. [`draft/packages/stdlib/0.9.42`](../stdlib/README.md), binding version `0.9.42`.
5. `draft/packages/libc`, binding version `58`.

Pin `libc` at this version in LLMLang consumers. Use the imported snapshot ID
with `build_package`, target `linux-x86_64`, and artifact kind `c_shared` to
produce a shared object and its generated C header. The header exposes the
`llmlang_c_*` entry points.

`libc::fchmod(fd: I32, mode: U32)` and `llmlang_c_fchmod(int, mode_t)`
set the permissions of the file referred to by an open descriptor. They
return zero on success and leave the file offset unchanged. The
[Linux x86-64 C fixture](../../build/server/tests/fixtures/libc_fchmod.c)
checks the permission change and the two providers' errno behavior at
`O0` and `O3`.

`libc::pread` and `llmlang_c_pread(int, void *, size_t, off_t)` read
from a seekable descriptor at a signed 64-bit offset and preserve its
current offset. The [C fixture](../../build/server/tests/fixtures/libc_pread.c)
checks a short read above 4 GiB, EOF, and error reporting at `O0` and `O3`.

`libc::pwrite` and `llmlang_c_pwrite(int, const void *, size_t, off_t)`
write at a signed 64-bit offset and preserve the shared file offset.
On Linux, an `O_APPEND` descriptor writes at the end of the file.
The [C fixture](../../build/server/tests/fixtures/libc_pwrite.c) checks
a short write above 4 GiB, append placement, and errno at `O0` and `O3`.

`libc::pipe2` and `llmlang_c_pipe2(int *, int)` create a pipe using the
Linux flags and write the read and write descriptors to two consecutive
`int`s. The adapter preserves errno on success and leaves the output
pair untouched on error. The [C fixture](../../build/server/tests/fixtures/libc_pipe2.c)
checks nonblocking and close-on-exec on both ends, then verifies error
handling and cleanup when only one descriptor is available.

`libc::fsync` and `llmlang_c_fsync(int)` request synchronization of an
open file's data and metadata. The caller keeps ownership of the
descriptor. The [C fixture](../../build/server/tests/fixtures/libc_fsync.c)
checks the return value, shared file offset, and errno at `O0` and `O3`.

`libc::errno_message(errno)` returns diagnostic bytes with a trailing line
feed. It uses the checked unsigned magnitude and decimal helpers in `stdlib`.
