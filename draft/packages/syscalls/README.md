# Linux syscalls SPG package

The merged Linux x86-64 syscall package combines the historical
[linux.syscalls](../linux.syscalls/README.md) wrappers and the
[linux.syscalls.constants](../linux.syscalls.constants/README.md) literals
into one package: `syscalls` `v6.12-6`, authored at language edition
`2.5.8.1.1` with repository profile `llmlang.spg.tables.v14`. The historical
package directories stay until all consumers migrate.

Interfaces are named `syscalls.<op>` and constants `syscalls.LINUX_*`; the
package name is the namespace owner of every declaration. The wrapper
bodies, signatures, and the empty provided function contract transfer
unchanged from the historical packages; their content hashes differ because
the edition participates in the contract, signature, and implementation
identities. Each implementation carries `arch: "x86_64", os: "linux"` and
every binding references version `v6.12-6` with the same target.

The function table contains the same 358 native declarations as the
historical package, each `canonicalBody` a call to `builtin::syscall`. The
manifest pins [builtin](../builtin/README.md) `0.3.5`. The `stackless`,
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
recorded syscall boundaries live in the
[toolchain registry](../../src/server/syscall_contracts.json), re-keyed to
this package's edition 2.5.8.1.1 implementation and contract hashes; the
boundary inventory and its sources are described in the
[raw syscall package](../linux.syscalls/README.md#recorded-syscall-boundaries).

The package is authored through MCP.
[Source publisher](../../build/server/syscalls_package.py)
