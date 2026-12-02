# Standard library

Version `0.7.0` implements synchronous regular-file I/O for hosted Linux
x86-64 in LLMLang edition `2.5.8.1.1`. Import [builtin 0.3.4](../builtin/README.md)
and [linux.syscalls v6.12-5](../linux.syscalls/README.md) before importing this
package.

## Source helpers

- `stdlib::is_ascii_digit` tests whether a byte is in the ASCII digit range.
- `stdlib::is_empty` borrows an array, slice, or vector and checks its length.
- `stdlib::ok` consumes a result and returns its success value as an option.
- `stdlib::and_then` invokes its callback once on `Some` and skips it on `None`.

## Synchronous file I/O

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
Existing clients pinned to [0.6.3](../stdlib-0.6.3/README.md) can import that exact snapshot.
The [0.6.0 archive](../stdlib-0.6.0/README.md) preserves the migration baseline.
The native suite runs the file I/O contract fixture against 0.6.3 and 0.7.0.
