# 0009 — Hello, World! using a syscall

The syscall variant of [Hello World](../../../examples/0001-hello-world.md) uses the unified Linux x86-64
[entry](functions.dump). Follow the [import order and replay instructions](../README.md#linux-x86-64-example-selection).

The body in [`functions.dump`](functions.dump) calls `syscalls.write` with file
descriptor 1, the remaining bytes, and their length. It retries interrupted
writes, advances after short writes, and returns 1 if output fails.

The replay checks the exact greeting, failed output and injected write results.
