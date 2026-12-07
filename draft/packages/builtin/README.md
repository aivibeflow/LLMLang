# Built-in library

This SPG package is `builtin` version `0.4.32` for LLMLang `2.5.8.1.1`.
It defines five interfaces for Linux x86-64, including native F80 square root.
It is the package allowed to reference compiler primitives whose names start with
`builtin__`. [ADR-034](../../adr/034-built-in-function-prefix.md)

The Linux x86-64 interfaces include two current-context errno slot lookups.
Use the [libc pthread interfaces](../libc/README.md) for POSIX thread creation
and joining.
Use `libc::errno_location`, `libc::errno_get`, and `libc::errno_set`
for ordinary library access to the selected slot.

[`interfaces.json`](interfaces.json) lists the five interfaces. Use
[libm](../libm/README.md) for floating-point operations. Its F80 square-root
aliases call the native `builtin.sqrt_f80` primitive.

Function bodies appear as `canonicalBody` in [`functions.json`](functions.json).
Their signatures are in [`function_signatures.json`](function_signatures.json).
The server links primitive wrappers to exact [machine-readable primitive contracts](../../src/server/primitive_contracts.json)
and reports their conformance as scoped assumptions.

See [libm](../libm/README.md) for floating-point classification and
absolute value, and [stdlib](../stdlib/README.md) for the ASCII, sequence,
option, and result helpers.

The checked addition, subtraction, and multiplication interfaces are in
[`stdlib`](../stdlib/README.md).

`builtin` 0.4.4 moves unsigned magnitude to
[`stdlib::unsigned_abs`](../stdlib/README.md).

`builtin` 0.4.2 removes `builtin::position`. Iterator consumers use
[`stdlib::position_iter`](../stdlib/README.md#sequence-search).

`builtin` 0.4.27 moves the four F80 integral rounding operations to
[libm](../libm/README.md).

IPv4 users import [linux_net](../linux_net/README.md) for
`sockaddr_in_loopback` and `sockaddr_in_size`.

| Interface | Compiler primitive | Behavior |
| --- | --- | --- |
| `builtin.syscall` | `builtin__syscall` | Invokes the native Linux x86-64 ABI with six words. The caller supplies zero for unused words and must meet the chosen syscall's ABI requirements. The result is the raw signed return value, including negative errno. Calls requiring a dedicated continuation return `-ENOSYS`. |
| `builtin.trap` | `builtin__trap` | Aborts the process. |
| `builtin.sqrt_f80` | `builtin__sqrt_f80` | Computes an extended-precision square root. |
| `builtin.libc_task_errno_slot` | `builtin__libc_task_errno_slot` | Gets the errno slot for the active task, if available. |
| `builtin.libc_thread_errno_slot` | `builtin__libc_thread_errno_slot` | Gets the errno slot for the current host thread. |

The raw `builtin.syscall` and libc runtime bindings target Linux x86-64.
Import this package before its consumers.

Use `libm::from_<format>_f80` and `libm::to_<format>_f80` for conversions
between `F80` and other floating-point types.


For fixed-width integer formats, `libm::from_<integer>_f80` widens exactly.
Use `libm::to_<integer>_f80(libm::trunc_f80(value))` for a proven conversion
or `libm::try_to_<integer>_f80(libm::trunc_f80(value))` for an explicit runtime
check that returns an option. Suffixes are `i8`, `i16`, `i32`, `i64`,
`u8`, `u16`, `u32`, and `u64`.


Fixed-width SIMD operations are provided by the
[math library](../libm/README.md#fixed-width-simd).

`builtin` 0.4.1 removes `builtin.write`, `builtin.file_open`,
`builtin.file_read`, `builtin.file_write`, `builtin.file_seek`, and
`builtin.file_close`. File and standard-stream consumers use
[`stdlib.io`](../stdlib/README.md#synchronous-file-io).


Version `0.4.3` removes `builtin.next`. Use the ordinary
[`stdlib.next`](../stdlib/README.md#sequence-search) interface.

Use the language operation `slice::len(value)` for the element count of
an array, slice, vector, or launch argument list.
