# 0004 — Syscall echo

Copy standard input to standard output byte for byte. EOF returns 0.
A failed transfer returns 1. The [Linux adapter](linux_main.c) owns an
8 KiB buffer and submits synchronous reads and writes.

The [local functions](functions.dump) check the returned prefix, advance
the write cursor and bound diagnostics. An interrupted call retries at the
same cursor. A zero-length write while data remains is a failure.

[Build and test](../README.md#linux-syscall-examples) on Linux x86-64.
The O0 and O3 cases cover empty input, boundary lengths, binary data
across multiple reads and failed writes to `/dev/full` or to a pipe
with no reader. Both write failures return 1 and report the kernel error.
