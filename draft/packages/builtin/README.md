# Built-in library

`builtin` is a dependency-free SPG package. Import it before
[syscalls](../syscalls/README.md), [libc](../libc/README.md) and
[stdlib](../stdlib/README.md). The
[current catalog](../../build/server/tests/fixtures/maintained_feature_profiles.json)
records the exact versions.

The [reference configuration](../../build/server/README.md#primitive-provider-policy)
authorizes `builtin` as the sole provider of raw `builtin__` primitives.
The operator grants this role independently of the package name.
Consumers use its five [bound interfaces](bindings.dump). The
[primitive contracts](../../spec/primitive-review/primitive_contracts.json) record
the assumptions behind these wrappers. See
[ADR-034](../../adr/034-built-in-function-prefix.md) for the ownership rule.

| Interface | Target | Behavior |
| --- | --- | --- |
| `builtin.len` | Portable | Borrows a `Sequence<T>` and returns the element count as `USize`. The native model is reviewed for Linux x86-64. |
| `builtin.trap` | Portable | Aborts the process. Its return type is `Never`. |
| `builtin.syscall` | Linux x86-64 | Accepts the syscall number and six `USize` arguments. Returns the raw signed `I64` result, including negative errno. |
| `builtin.libc_task_errno_slot` | Linux x86-64 | Returns the active task's errno pointer, or a null pointer when there is no task slot. |
| `builtin.libc_thread_errno_slot` | Linux x86-64 | Returns the current host thread's errno pointer. |

A raw system call requires the caller to satisfy the chosen Linux ABI,
including the buffer and lifetime requirements. Supply zero for unused
argument words. For the reviewed argument and result contracts, use the
[typed syscall wrappers](../syscalls/README.md). For ordinary errno access,
use `libc::errno_get` and `libc::errno_set`, which select the task slot
when present and the thread slot otherwise.
