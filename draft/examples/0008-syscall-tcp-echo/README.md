# 0008 — TCP loopback echo

The [Linux adapter](linux_main.c) listens on IPv4 loopback at a port
assigned by the kernel. A client and the accepted connection exchange
the same 19-byte message in both directions, including NUL and `0xff`.

The [local functions](functions.dump) check endpoint fields, transfer
bounds, descriptor identities and cleanup results. The adapter compares
the received bytes before echoing them and prints the final reply.
The program closes the server, client and listener in that order.
An exchange, output or cleanup error returns 1.

[Build and test](../README.md#linux-syscall-examples) on Linux x86-64.
At O0 and O3, the checks require the exact reply on success and status 1
when stdout points to `/dev/full` or to a pipe with no reader.
