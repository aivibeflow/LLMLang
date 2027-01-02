# 0006 — Pipe readiness

The [Linux adapter](linux_main.c) opens a close-on-exec pipe and polls the
reader for 10 ms. The empty pipe must time out. After writing one byte,
a second poll allows up to one second for the reader to become ready.

The [local checks](functions.dump) validate the descriptor pair, poll
fields and returned events. Success requires reading the byte `x` and
closing both ends. Success returns 0 and failure returns 1.

[Build and test](../README.md#linux-syscall-examples) on Linux x86-64.
The example exercises both polls at O0 and O3. The operating system
supplies the pipe and readiness observations.
