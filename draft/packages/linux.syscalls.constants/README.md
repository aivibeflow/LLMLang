# Linux syscall constants

`linux.syscalls.constants` version `1.0.0` supplies typed literals for the
hosted Linux x86-64 file backend. Import the package before importing a
consumer that pins this version. Consumers resolve the declarations by
exact constant hash. [Raw Linux syscall package](../linux.syscalls/README.md)

| Name | Type | Value |
| --- | --- | --- |
| `LINUX_AT_FDCWD` | `I32` | `-100` |
| `LINUX_O_CLOEXEC` | `I32` | `0o2000000` |
| `LINUX_O_NONBLOCK` | `I32` | `0o4000` |
| `LINUX_O_NOCTTY` | `I32` | `0o400` |
| `LINUX_CREATION_MODE` | `U16` | `0o666` |

The file backend uses `LINUX_CREATION_MODE` when creating a file, subject
to the process umask. The package is authored through MCP. [Source publisher](../../build/server/stdlib_io_packages.py)
