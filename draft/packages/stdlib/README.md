# Standard library

The `stdlib` package exports `write_bytes(fd: I32, bytes: ByteSlice) -> IoResult`
for Linux x86-64. It writes opaque bytes through `linux.syscalls.write`,
retries interruption, and handles short writes until the entire slice is
written. An error returns a positive errno. The function leaves the
descriptor open. Import `builtin` versions `0.1.0` and `0.1.1`, then `linux.syscalls` before this package.
