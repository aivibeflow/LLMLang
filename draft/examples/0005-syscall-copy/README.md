# 0005 — Exclusive file copy

Pass the source path and a new destination path. The program returns 2
for incorrect arity and 1 for an I/O failure. Successful copies return 0.

The [Linux adapter](linux_main.c) opens the destination with `O_EXCL` and
mode 0600, subject to umask. The [local transfer functions](functions.dump)
bound reads and partial writes. Close the output before the input. A transfer
error takes precedence over either close error, and an output close error
takes precedence over an input close error.

[Build and test](../README.md#linux-syscall-examples) on Linux x86-64.
The O0 and O3 cases check empty and binary files, access permissions,
a missing source file, a missing destination directory, exclusive creation
and incorrect arity. With a 4096-byte file size limit, a short write leaves
exactly the first 4096 source bytes in the destination. The next write
reports `EFBIG`.
