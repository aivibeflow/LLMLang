# Standard library

Version `0.7.0` implements synchronous regular-file I/O for hosted Linux
x86-64 in LLMLang edition `2.5.8.1.1`. Import [builtin 0.3.1](../builtin/README.md)
and [linux.syscalls v6.12-2](../linux.syscalls/README.md) before importing this
package.

Call `stdlib::io::open`, `read`, `write`, `seek`, `close`,
`read_exact`, and `write_all` through the `stdlib::io` namespace. The
[public contract](../../RFC.md#synchronous-file-io) covers access modes,
progress, EOF, seek, and portable errors. Linux paths are byte slices.
The compound operations report the completed prefix when a transfer fails.

`stdlib.File` is a target-selected move-only record. A successful kernel
open yields the resource needed to construct it. Moving it transfers
ownership. Explicit `close` consumes it on either outcome. Destruction
invokes the package's cleanup through the same single-attempt release
protocol. The seven operation bodies call the existing Linux syscall
interfaces and translate their raw results.

The [source publisher](../../build/server/stdlib_io_packages.py) authors
the package through MCP. Publication metadata records the actual verification
run, so two publications can have different snapshot identifiers. The
[historical 0.6.0 snapshot](../stdlib-0.6.0/README.md) remains available for
clients pinned to that version.
