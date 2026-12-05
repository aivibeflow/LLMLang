# LLMLang libc for Linux x86-64

`libc` version `2.5.8.1.1-io.14` provides the file, descriptor, errno,
and pthread interfaces backed by the Linux x86-64 runtime and System V C ABI.
The file adapters call the standard `syscalls` package. They convert
Linux error words to `-1` and store the positive error in the active LLMLang
errno slot. Successful calls preserve that slot.

Import these directories through MCP using `import_package` in order.

1. [`draft/packages/builtin`](../builtin/README.md), version `0.3.5`.
2. [`draft/packages/syscalls`](../syscalls/README.md), version `v6.12-6`.
3. [`draft/packages/builtin.libc-runtime`](../builtin.libc-runtime/README.md), version `2.5.8.1.1-libc-runtime.1`.
4. `draft/packages/libc`, version `2.5.8.1.1-io.14`.

Pin `libc` at this version in LLMLang consumers. Use the imported snapshot ID
with `build_package`, target `linux-x86_64`, and artifact kind `c_shared` to
produce a shared object and its generated C header. The header exposes the
`llmlang_c_*` entry points.
