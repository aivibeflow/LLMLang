# Standard library

The `stdlib` package exports `write_bytes(fd: I32, bytes: ByteSlice) -> IoResult`
for Linux x86-64. It writes opaque bytes through `linux.syscalls.write`,
retries interruption, and handles short writes until the entire slice is
written. An error returns a positive errno. The function leaves the
descriptor open. Import `builtin` version `0.3.1`, then `linux.syscalls` before this package.

The package also exports SIMD splats, exact-block reads and writes,
wrapping addition, saturating addition, and an `I32×4` shuffle. Each
function delegates to its typed `builtin` interface for Linux x86-64.
[SIMD types and usage](../../docs/lang.md#fixed-width-simd)

## Synchronous file I/O

Version `0.4.1` exports the [synchronous file interface](../../RFC.md#synchronous-file-io)
for hosted Linux x86-64. Call the operations as `stdlib::io::open`,
`stdlib::io::read`, `stdlib::io::write`, `stdlib::io::seek`,
`stdlib::io::close`, `stdlib::io::read_exact`, and `stdlib::io::write_all`.

`OpenOptions` is a record with `access`, `creation`, `truncate`, and
`append` fields. On Linux, pass a borrowed byte path. In canonical SPG signature text,
borrow types appear as quoted strings such as `"&mut File"` and
`"&mut [U8]"`. Match on `ReadOutcome` to distinguish progress, EOF, and an
empty request. A failed compound
operation returns a portable `IoError` in `cause` and the successful byte
count in `transferred`. Closing moves the `File` into the operation on
either outcome.

The SPG bodies for `read_exact` and `write_all` call the public primitive
bindings. The other five bodies call typed `builtin.file_*` interfaces
through ordinary SPG bindings. Those interfaces wrap registered
`builtin__file_*` operations backed by the Linux libc ABI.
Portable errors and progress counts are the only results exposed to
callers.

The compiler currently supplies a native representation for the opaque
`File` owner. Move checking and exclusive borrows are enforced by the Rust
lowering. A LLMLang class can replace this representation when it supports
private state, move-only ownership, and consuming cleanup. Keep the
seven public operation signatures and their ownership contracts when
moving the owner into LLMLang.

The [native integration suite](../../build/server/tests/native_build_e2e.py)
imports and builds `stdlib` and exercises its public I/O bindings. It also
injects short transfers and native failures to check progress and error
normalization, and checks that a caller cannot reuse a consumed owner.
