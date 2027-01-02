# 0007 — Child exit status

The [Linux adapter](linux_main.c) forks a child to run
`/bin/sh -c 'exit 23'` with an empty environment. If exec fails, the
child exits with 127. The parent waits for that specific child.

The [local functions](functions.dump) validate the PID, retry an interrupted
wait and decode the status only after a successful wait. The parent returns
the child's normal exit code or 1 for a wait failure or abnormal exit.

[Build and test](../README.md#linux-syscall-examples) on Linux x86-64.
The [status check](../../../tools/bootstrap/check_syscall_examples.py)
compares the published decoder with the Linux exit-status bit fields for
all signed 32-bit status words after a successful wait for the right child.
The O0 and O3 cases require the parent to return 23 without writing output.
