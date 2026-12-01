# Standard library

The `stdlib` package exports `write_bytes(fd: I32, bytes: ByteSlice) -> IoResult`
for Linux x86-64. It writes opaque bytes through `linux.syscalls.write`,
retries interruption, and handles short writes until the entire slice is
written. An error returns a positive errno. The function leaves the
descriptor open. Import `builtin` version `0.3.0`, then `linux.syscalls` before this package.

The [accepted synchronous file interface](../../RFC.md#synchronous-file-io)
defines seven operations under `stdlib.io`. Their package bindings are pending.

Version `0.3.0` also exports SIMD splats, exact-block reads and writes,
wrapping addition, saturating addition, and an `I32×4` shuffle. Each
function delegates to its typed `builtin` interface for Linux x86-64.
[SIMD types and usage](../../docs/lang.md#fixed-width-simd)
