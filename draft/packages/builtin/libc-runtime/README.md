# Builtin runtime for libc

This directory contains version `2.5.8.1.1-libc-runtime.1` of the `builtin`
package. It provides the three errno slot operations and the two pthread
entry points used by the checked-in [libc package](../../libc/README.md).

`syscalls` separately pins `builtin` version `0.3.5` for its native
syscall primitive. Import both builtin snapshots into the same catalog with
`import_package` before importing their consumers.
