# Linux syscalls SPG package

The merged Linux x86-64 syscall package combines the historical
`linux.syscalls` wrappers and the `linux.syscalls.constants` literals
into one package, `syscalls`, first released as `v6.12-6` at language edition
`2.5.8.1.1` and stored in repository profile `llmlang.spg.tables.v15`. The
superseded historical package directories were removed; their snapshots
remain recoverable from Git history.

Interfaces are named `syscalls.<op>` and constants `syscalls.LINUX_*`; the
package name is the namespace owner of every declaration. The wrapper
bodies, signatures, and the empty provided function contract transfer
unchanged from the historical packages; their content hashes differ because
the edition participates in the contract, signature, and implementation
identities. Each implementation carries `arch: "x86_64", os: "linux"` and
every binding references version `v6.12-39` with the same target.

The function table contains the same 358 native declarations as the
historical package, from the pinned
[archived provider source](https://github.com/aivibeflow/LLMLang/blob/744aaf3f98e357a5375b55a67a538d7295d3608c/packages/linux.syscalls/provider/src/native.llmlang),
each `canonicalBody` a call to `builtin::syscall`.
Version `v6.12-39` pins [builtin](../builtin/README.md) `0.4.32`. The `stackless`,
`restorer`, and `kernel` entries remain unbound because they use dedicated
continuation profiles. The 355 unsafe interfaces bind directly to those
implementations; during lowering, the server converts typed operands to ABI
words and fills unused slots with zeros.

## Constants

| Name | Type | Value |
| --- | --- | --- |
| `syscalls.LINUX_AT_FDCWD` | `I32` | `-100` |
| `syscalls.LINUX_O_CLOEXEC` | `I32` | `0o2000000` |
| `syscalls.LINUX_O_NONBLOCK` | `I32` | `0o4000` |
| `syscalls.LINUX_O_NOCTTY` | `I32` | `0o400` |
| `syscalls.LINUX_CREATION_MODE` | `U16` | `0o666` |

`LINUX_CREATION_MODE` applies when a consumer creates a file, subject to
the process umask.

Import `builtin` before importing or building this package through MCP.
Imports and builds report `unchecked`. Open a workspace and use
`verify_workspace` for the reachable call and assumption evidence. The
recorded syscall boundaries are stored in the standard SPG
`contracts` and `contract_rules` tables. Each `syscall_boundary` rule
pins its wrapper implementation and records the kernel ABI, outcome,
errors, effects and source references. The verifier admits the model
when the package catalog matches an approved digest.

## Recorded syscall boundaries

The registry contains 358 records for the exact Linux v6.12 x86-64 wrapper
and primitive pins. Each declaration describes the raw ABI, applicable
conditions, ordinary and exceptional results, and observable effects. Its
clauses link to immutable source sections or lines. The registry uses
native dispatch with no tracing, emulation, or filtering that substitutes
arguments or results. Where a syscall has separate libc or POSIX
semantics, the recorded contract describes the Linux syscall.

| Result and control class | Wrappers | Examples |
| --- | ---: | --- |
| Value ranges | 328 | Status, identities, descriptors, addresses, signed time and I/O counts |
| Dependent byte counts | 5 | `read`, `write`, `pread64`, `pwrite64`, `getrandom` |
| Command profiles | 11 | `fcntl`, `ioctl`, `futex`, `seccomp`, `io_uring_register` |
| Context-dependent transfer | 4 | `clone`, `clone3`, `reboot`, `restart_syscall` |
| Dedicated continuation modes | 3 | `rt_sigreturn`, `vfork`, `uretprobe` |
| Error-only normal returns | 2 | `pause`, `rt_sigsuspend` |
| Successful image replacement | 2 | `execve`, `execveat` |
| Thread or process termination | 2 | `exit`, `exit_group` |
| Parent and child continuations | 1 | `fork` |
| **Total** | **358** | |

The primary sources are [Linux man-pages 5.13](https://github.com/mkerrisk/man-pages/tree/091fbf1fef4808f0ccfe0ff8c333aedf833b8782),
[6.12](https://git.kernel.org/pub/scm/docs/man-pages/man-pages.git/tree/?id=0b390e80034f9e134560309840fc4053196523f9)
and [6.18](https://git.kernel.org/pub/scm/docs/man-pages/man-pages.git/tree/?id=66d786852379759d22c891d70ff9311d9f193fdc),
and the [v6.12 kernel documentation and UAPI](https://github.com/torvalds/linux/tree/adc218676eef25575469234709c2d87185ca223a).
The newer manual is used with v6.12 availability and ABI constraints.
The async I/O entries also use
[libaio 0.3.113-8](https://sources.debian.org/src/libaio/0.3.113-8/man/io_getevents.3/#L64)
and [liburing 2.8](https://github.com/axboe/liburing/tree/80272cbeb42bcd0b39a75685a50b0009b77cd380/man).
The accepted upstream declaration for `process_mrelease` is in its
[introduction commit](https://github.com/torvalds/linux/commit/884a7e5964e06ed93c7771c0d7cf19c09a8946f1#:~:text=DESCRIPTION).
The registry records source discrepancies, including the
`io_cancel` completion path, `brk` interruption, and `move_mount`
automount flags. The historical `v6.12-38` clone declaration retained the
32-bit x86 ordering for the last two words. Publish the corrected
`v6.12-39-clone-x86-64` selection through MCP when using the native x86-64
clone declaration.

```sh
python -B draft/build/server/syscalls_package.py --url http://127.0.0.1:8765/mcp --clone-x86-64
```

Pin the returned version for new callers. The corrected declaration takes
`child_tidptr` before `tls`. Native Linux x86-64 passes those words in
`r10` and `r8` respectively. The historical selection is still
importable, and its private inherited-stack calls with unchanged TLS
remain valid when neither optional argument is used. Managed worker
startup with a new stack and TLS still requires a dedicated continuation.
[Linux v6.12 x86 configuration](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/Kconfig#L3-L16) ·
[Linux v6.12 clone entry](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/kernel/fork.c#L2895-L2927)

Check the current package and registry with:

```sh
python -B draft/build/server/tests/syscall_coverage.py
```

The inventory check rejects missing records, duplicates, invalid
continuation profiles and stale wrapper or primitive pins. The
[native MCP test](../../build/server/tests/native_build_e2e.py) also
resolves the actual SPG dumps, checks that all 358 report `ASSUMED`
and compares the returned entries to the registry. Revocation and
wrong-mode controls check that a bad record cannot authorize proof.

The report links each syscall declaration to the exact resolved raw
primitive. Normal-return interval checks can establish compatibility
under that assumption, including the ordinary errno interval where
applicable. They do not establish caller argument premises, prove
observable effects, or establish liveness. Command profiles apply to the
listed object and command combinations. Other combinations are
unsupported for verification. The dedicated continuation declarations
record the native kernel behavior and the generic adapter's lack of
dispatch support. Kernel, compiler and adapter conformance remain
assumptions. See [ADR-059](../../adr/059-linux-syscall-result-domains.md).

The package is authored through MCP.
[Original merge publisher](../../build/server/syscalls_package.py)
