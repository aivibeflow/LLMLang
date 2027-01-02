# Linux x86-64 libc

Import [builtin](../builtin/README.md), [syscalls](../syscalls/README.md)
and then this directory with `import_package`. The
[current catalog](../../build/server/tests/fixtures/maintained_feature_profiles.json)
lists the exact versions. The package provides 11 Linux x86-64 bindings
and stores three private, target-independent pthread policy functions.

## Descriptor operations

The seven descriptor functions delegate to the corresponding
[syscall wrappers](../syscalls/README.md). For a raw Linux error in the
range `-4095` through `-1`, they store the positive error in the current
errno slot and return `-1`. Success leaves errno unchanged.

| Function | Action | Success result |
| --- | --- | --- |
| `libc::close(fd)` | Close the descriptor. | Zero |
| `libc::dup(fd)` | Duplicate the descriptor. | New descriptor |
| `libc::dup3(oldfd, newfd, flags)` | Duplicate onto the requested descriptor with the specified flags. | `newfd` |
| `libc::fchmod(fd, mode)` | Set file permissions. | Zero |
| `libc::fsync(fd)` | Synchronize file data and metadata. | Zero |
| `libc::ftruncate(fd, length)` | Set the file length. | Zero |
| `libc::lseek(fd, offset, whence)` | Change the file offset. | New offset as `I64` |

## Errno

`libc::errno_location()` selects the active task's errno slot when present
and falls back to the host thread's slot. Use `libc::errno_get()` and
`libc::errno_set(value)` to read and write the selected `I32` safely.

`libc::errno_message(errno, dst)` writes `Error: Kernel(Errno(n))` followed
by a newline, with `n` the signed decimal value of its `I64` argument.
It returns the byte count as `USize`. If the buffer is too small, the
function returns zero and leaves it unchanged.

## Thread decisions and C ABI tests

The [three private functions](../../../tools/bootstrap/check_libc_decisions.py)
check creation arguments, choose the error for a failed thread lookup
and decide when a successful join should write its output. They have no
public bindings and cannot create or join threads.

The [descriptor tests](../../../tools/bootstrap/check_linux_descriptor_transfer.py)
exercise the published functions. The hosted [pthread](../../build/server/tests/pthread_target.py)
and [I/O](../../build/server/tests/libc_io_target.py) tests use
[temporary providers](../../build/server/tests/libc_fixtures.py) to exercise
the System V C ABI. Those providers and their C exports exist only in the
test catalog. This package has no C exports.
