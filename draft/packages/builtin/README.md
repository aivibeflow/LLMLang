# Built-in library

This SPG package is `builtin` version `0.4.27` for LLMLang `2.5.8.1.1`.
It defines 30 interfaces covering Linux x86-64 operations, floating-point
operations, and [source operations](../../docs/lang.md#native-source-operations).
It is the package allowed to reference compiler primitives whose names start with
`builtin__`. [ADR-034](../../adr/034-built-in-function-prefix.md)

The Linux x86-64 interfaces include two current-context errno slot lookups.
Use the [libc pthread interfaces](../libc/README.md) for POSIX thread creation
and joining.
Use `libc::errno_location`, `libc::errno_get`, and `libc::errno_set`
for ordinary library access to the selected slot.

The full interface list is in [`interfaces.json`](interfaces.json). Generic
signatures declare type variables and their bounds. Floating-point interfaces
include square root, bit reinterpretation, conversion, classification, and
absolute value.

The bit constructor and extractor interfaces are in
[libm](../libm/README.md).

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

The raw `builtin.syscall` and libc runtime bindings target Linux x86-64.
Import this package before its consumers.

The floating-point `F80` conversions in this package use `to_<format>_f80`.
Supported suffixes are `f64`, `f32`, `f16`, `e4m3fn`, and `e5m2`.
For example, `builtin::to_f32_f80(x)` rounds an `F80` directly to `F32`.
Use `libm::from_f64_f80(x)` and the corresponding `libm` functions to widen.


For fixed-width integer formats, `libm::from_<integer>_f80` widens exactly.
Use `to_<integer>_f80(libm::trunc_f80(value))` for a proven conversion
or `try_to_<integer>_f80(libm::trunc_f80(value))` for an explicit runtime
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
