# LLMLang math library

`libm` version `0.5.9` is an SPG library for LLMLang `1.5.7.0.0`.
Import [`builtin` version `0.3.4`](../builtin/README.md) first.
Then import this directory with `import_package` and build the returned
snapshot with `build_package` for `linux-x86_64`.
A consuming package uses the same language version and depends on
release `0.5.9`. In an MCP Change Set, pass the imported package
version to `pin_dependency`. Native source can call `libm::sqrt_f64(9.0)`
for `F64` or `libm::sqrt_f32(9.0)` for `F32`.

The scalar exports below take and return the type in their column. `copysign` takes two
arguments, magnitude and sign. Each other function takes one argument.

| `F64` export | `F32` export | C names for `F64`, `F32` | Behavior |
| --- | --- | --- | --- |
| `abs_f64` | `abs_f32` | `fabs`, `fabsf` | Clear the sign bit and preserve all other bits. |
| `copysign_f64` | `copysign_f32` | `copysign`, `copysignf` | Replace the sign bit of `magnitude` with that of `sign`. |
| `trunc_f64` | `trunc_f32` | `trunc`, `truncf` | Round toward zero. |
| `floor_f64` | `floor_f32` | `floor`, `floorf` | Round toward negative infinity. |
| `ceil_f64` | `ceil_f32` | `ceil`, `ceilf` | Round toward positive infinity. |
| `round_ties_even_f64` | `round_ties_even_f32` | `roundeven`, `roundevenf` (C23) | Round to the nearest integer, choosing the even integer on a tie. |
| `sqrt_f64` | `sqrt_f32` | `sqrt`, `sqrtf` | Compute the correctly rounded square root in the argument's format. Preserve signed zero and positive infinity. Negative nonzero inputs and NaNs produce NaN. |

For `F32` and `F64`, `is_nan_f32` and `is_nan_f64` report whether the input
is a NaN. `is_finite_f32` and `is_finite_f64` report whether the input is
finite, including signed zeros and subnormal values.

All seven operations in the table also have `_f16`, `_e4m3fn`, `_e5m2`, and `_f80` exports.
For example, `libm::sqrt_f16(x)` takes and returns `F16`, and
`libm::sqrt_e4m3fn(x)` takes and returns `F8E4M3FN`. They follow the behavior
in the table, rounded in their own format. `F16` has the additional
`_Float16` spellings `fabsf16`, `copysignf16`, `truncf16`, `floorf16`,
`ceilf16`, `roundevenf16`, and `sqrtf16`.
`F80` has the aliases `fabsl`, `copysignl`, `truncl`, `floorl`, `ceill`,
`roundevenl`, and `sqrtl`. Its square root and integral rounding run
at extended precision, and its sign operations preserve all other bits.
Use the `builtin` interfaces for explicit conversions, such as
`builtin::to_f64_f80(libm::sqrtl(9.0f80))`.

These names are under the `libm` namespace. Each alias shares the
implementation and public contract of its corresponding function.
`libm::abs` and `libm::round_ties_even` remain available for `F64`.

The four integer-rounding functions retain the sign of zero and pass
infinities and NaNs through. Small formats widen finite operands exactly,
call the binary64 rounding implementation, and narrow the result. Sign
operations preserve the exponent and significand in each format. The
native end-to-end tests check the executable behavior.
The tests enumerate every input encoding of `F16`, `F8E4M3FN`, and `F8E5M2`
and every pair of encodings for the two eight-bit formats.
The [floating-point proof fragment](../../docs/lang.md#floating-point-contracts)
checks bit-level properties, explicit narrowing, and square roots.
The MCP tests verify the `abs` and `copysign` bodies with bit contracts
and follow `sqrt` calls to the registered `builtin` interfaces. Proofs for the wider
math API and transcendental functions such as `sin`, `cos`, `exp`, and
`log` remain open.
[Floating-point formats and standards](../../adr/043-versioned-binary-floating-point-formats.md)

C naming is supported for the operations listed above. The C ABI, dynamic
rounding modes, floating-point exception flags and C `errno` behavior
remain deferred.

## F32 conversions for small formats

`from_f32_f16`, `from_f32_e4m3fn`, and `from_f32_e5m2` first widen
the input to F64, then round it to the destination format. Widening a
finite F32 to F64 is exact. The matching `to_f32_*` functions decode
through F64 and preserve every finite value of the small format.

## Fixed-width SIMD

For Linux x86-64, `libm::simd_*` exports splats, exact-block loads and
stores, wrapping addition, saturating addition, an `I32×4` shuffle, and bit-field extraction through `libm::simd_extrq_u64`.
See [SIMD types and usage](../../docs/lang.md#fixed-width-simd).
