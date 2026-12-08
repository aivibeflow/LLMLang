# LLMLang libc for Linux x86-64

`libc` binding version `51` provides the file, descriptor, errno,
and pthread interfaces backed by the Linux x86-64 runtime and System V C ABI.
The file adapters call the standard `syscalls` package. They convert
Linux error words to `-1` and store the positive error in the active LLMLang
errno slot. Successful calls preserve that slot.

Import these directories through MCP using `import_package` in order.

1. [`draft/packages/builtin`](../builtin/README.md), binding version `0.4.32`.
2. [`draft/packages/syscalls`](../syscalls/README.md), binding version `39`.
3. [`draft/packages/stdlib`](../stdlib/README.md), binding version `0.9.40`.
4. `draft/packages/libc`, binding version `51`.

Pin `libc` at this version in LLMLang consumers. Use the imported snapshot ID
with `build_package`, target `linux-x86_64`, and artifact kind `c_shared` to
produce a shared object and its generated C header. The header exposes the
`llmlang_c_*` entry points.

`libc::errno_message(errno)` returns diagnostic bytes with a trailing line
feed. It uses the checked unsigned magnitude and decimal helpers in `stdlib`.
