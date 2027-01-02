# Linux x86-64 system calls

The unified `syscalls` package provides 14 callable wrappers. Each binding
selects a Linux x86-64 implementation that calls the exact
[`builtin.syscall`](../builtin/README.md) imported by this package. Each
wrapper returns the raw `I64` result. Callers handle Linux errors in the
inclusive range `-4095` through `-1`.

| Operation | Callable names in `syscalls` |
| --- | --- |
| Byte transfer | `read`, `write` |
| Descriptor access and control | `open`, `openat`, `close`, `fcntl` |
| Descriptor duplication and updates | `dup`, `dup3`, `fchmod`, `fsync`, `ftruncate` |
| File offset | `lseek` |
| File metadata | `stat`, `fstat` |

`read` takes an exclusive `WriteBuffer<count>`. `write` takes a shared,
initialized `ReadBuffer<count>`. Both use `count: USize`. Verification
reports `ASSUMPTIONS_RECORDED` for this package. Each of the 14 calls to
the primitive is conditional on the corresponding
[reviewed Linux rule](../../src/server/syscall_contracts) and the
[ABI assumptions in ADR-059](../../adr/059-linux-syscall-result-domains.md).

The [scoped ABI declarations](../../src/library/canonical_ast/scoped_syscall.rs)
give each operation its argument types in call order and its contract
family. The author and the wire reader resolve the same declaration.
For a buffer, they map the declared length argument to a caller binding
and then to its position in the seven native words. A binding number
is independent of the register position. The reader also checks unused
loans, extension modes and zero padding. The
[provider check](../../src/server/dependent_syscall.rs) separately ties
the selected implementation and its obligation to the approved rule.

## Stored declarations

The interface table contains the 14 bound interfaces, the imported
`builtin.syscall` requirement and 341 additional `unsafe` prototypes.
These declarations preserve parameter names, types and ordering.
They have no implementation, binding, verification obligation or native
export. They cannot be called. For example, the x86-64 `clone` prototype
places `child_tidptr` before `tls`. It grants no permission to create a
thread. The dedicated continuations `rt_sigreturn`, `uretprobe` and
`vfork` have no ordinary interface.

Five package-local literals are stored under the `syscalls` namespace.

| Constant | Type | Value |
| --- | --- | ---: |
| `LINUX_AT_FDCWD` | `I32` | -100 |
| `LINUX_CREATION_MODE` | `U16` | 438 |
| `LINUX_O_CLOEXEC` | `I32` | 524288 |
| `LINUX_O_NOCTTY` | `I32` | 256 |
| `LINUX_O_NONBLOCK` | `I32` | 2048 |

The selected wrappers do not reference these literals. The literals and
unbound interfaces are outside the selected `VersionHash`. The package
checks validate their content independently.

## Declared buffer lengths

Eight unbound interfaces use `I32` or `U64` lengths. Each signature
preserves the exact parameter type and the buffer's named length.
For example, `readlink` takes a signed `I32` length and `getcwd`
takes an unsigned `U64` length.

The [architecture RFC](../../RFC.md#unified-imports-and-content-addressed-versions-accepted-new-profile)
requires proof at a call that the length is nonnegative, fits the index
range without loss and stays within the buffer. The caller must also
prove shared access to initialized bytes for a read or exclusive access
for a write. The [current executable profile](../../spec/unified-spg-profile.md#513-system-call-adapters-in-canonical-comparisons)
supports these checks only for `USize` lengths. None of the eight
interfaces below has a binding or a native export.

| Interface | Stored prototype |
| --- | --- |
| `syscalls.getcwd` | `unsafe (buf: WriteBuffer<size>, size: U64) -> I64` |
| `syscalls.init_module` | `unsafe (umod: ReadBuffer<len>, len: U64, uargs: CString) -> I64` |
| `syscalls.kexec_file_load` | `unsafe (kernel_fd: I32, initrd_fd: I32, cmdline_len: U64, cmdline_ptr: ReadBuffer<cmdline_len>, flags: U64) -> I64` |
| `syscalls.readlink` | `unsafe (path: CString, buf: WriteBuffer<bufsiz>, bufsiz: I32) -> I64` |
| `syscalls.readlinkat` | `unsafe (dfd: I32, pathname: CString, buf: WriteBuffer<bufsiz>, bufsiz: I32) -> I64` |
| `syscalls.setdomainname` | `unsafe (name: ReadBuffer<len>, len: I32) -> I64` |
| `syscalls.sethostname` | `unsafe (name: ReadBuffer<len>, len: I32) -> I64` |
| `syscalls.setsockopt` | `unsafe (fd: I32, level: I32, optname: I32, optval: ReadBuffer<optlen>, optlen: I32) -> I64` |

## Recreate the package

Run from the repository root on Linux x86-64 with the
[conformance server](../../docs/server.md#author-a-unified-profile-package).
The publisher reads the current `builtin` and `syscalls` tables in a
temporary catalog. It creates a separate publication in the destination
catalog, checks the selected implementation pins and conditional proof
records, then compares every package file with this directory. Both
commands leave the checked-in packages unchanged.

```sh
server=draft/build/server/target/conformance/debug/llmlang-server
work=$(mktemp -d)
python3 -B draft/build/server/syscalls_package.py --server "$server" --state-dir "$work/publish"
python3 -B draft/build/server/syscalls_package.py --server "$server" --state-dir "$work/check" --check
```

The second command imports the two packages, verifies the selected
wrappers and builds the pinned Linux exports. Each new state directory
uses the [MCP daemon manager](../../build/server/mcp_client.py).

## Checks

Run the identity and review checks from the repository root with `liblz4`
installed. The second command uses the
[conformance server](../../docs/server.md#author-a-unified-profile-package)
to reconstruct the package in Memory, compare every publication file and
check discovery and Linux builds. The fourteen adapters expose the fixed
64-bit unsigned registers and signed return through `lang.type.u64` and
`lang.type.i64`. These features describe the ABI at the call site. Primitive
selection and conditional transfer evidence remain separate. The test
rejects a stale feature index and replays the build inputs on File and
SQLite after restart.

```sh
python3 -B tools/check_syscall_projections.py
python3 -B draft/build/server/tests/unified_usize_projection_e2e.py \
  draft/build/server/target/conformance/debug/llmlang-server
```
