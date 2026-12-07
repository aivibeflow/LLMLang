# LLMLang math library

`libm` version `0.6.32` is an SPG library for LLMLang `2.5.8.1.1`.
Import [`builtin` version `0.4.32`](../builtin/README.md) first.
Then import this directory with `import_package` and build the returned
snapshot with `build_package` for `linux-x86_64`.
A consuming package uses the same language version and depends on
release `0.6.32`. In an MCP Change Set, pass the imported package
version to `pin_dependency`. Native source can call `libm::sqrt_f64(9.0)`
for `F64` or `libm::sqrt_f32(9.0)` for `F32`.

The math package provides `libm::from_bits_*` and `libm::to_bits_*` as ordinary
package functions. Where callers previously imported these names from
`builtin`, pin `libm` and import the names from that package.
The suffixes are `f64`, `f32`, `f16`, `e4m3fn`, and `e5m2`. Each
function reinterprets one fixed-width bit pattern with a typed `bitcast`
and verifies that the output preserves the input bits.

Use `libm::to_f64_f16(value)`, `libm::to_f64_e4m3fn(value)`, and
`libm::to_f64_e5m2(value)` to widen small floats to binary64. These
ordinary LLMLang functions preserve finite values exactly, including
the sign of zero, and retain signed infinity for F16 and E5M2.
Each NaN maps to a binary64 quiet NaN with the same sign and canonical
payload. The corresponding `builtin` interfaces have moved to `libm`.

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

The binary32 and binary64 aliases share verified LLMLang bodies for their
respective formats. On Linux x86-64, both preserve an input NaN’s sign and
payload and set its quiet bit. Negative nonzero numeric inputs return the x86
indefinite NaN. The F80 aliases share the native extended-precision square root,
which returns the positive canonical quiet NaN for both cases.

All seven operations in the table also have `_f16`, `_e4m3fn`, `_e5m2`, and `_f80` exports.
For example, `libm::sqrt_f16(x)` takes and returns `F16`, and
`libm::sqrt_e4m3fn(x)` takes and returns `F8E4M3FN`. They follow the behavior
in the table, rounded in their own format. `F16` has the additional
`_Float16` spellings `fabsf16`, `copysignf16`, `truncf16`, `floorf16`,
`ceilf16`, `roundevenf16`, and `sqrtf16`.
`F80` has the aliases `fabsl`, `copysignl`, `truncl`, `floorl`, `ceill`,
`roundevenl`, and `sqrtl`. Its square root and integral rounding run
at extended precision, and its sign operations preserve all other bits.
Each F80 integral rounding alias shares a verified LLMLang body with
its `_f80` counterpart. The functions preserve signed zero, infinity,
and the exact input encoding of a NaN.
Use `libm::copysign_f80(magnitude, sign)` or its alias `libm::copysignl`
to copy the sign of any canonical F80 encoding, including signed zeros
and NaNs. Both names share a verified LLMLang body.
For floating-point inputs, the `libm::from_<format>_f80` functions widen
`f64`, `f32`, `f16`, `e4m3fn`, and `e5m2` to `F80` in verified LLMLang.
Use `libm::from_<integer>_f80` to widen any fixed-width integer exactly,
including all values of `I64` and `U64`. Integer zero widens to positive zero.
The `libm::to_<format>_f80` functions round once to the destination format,
as in `libm::to_f64_f80(libm::sqrtl(9.0f80))`.
Use `libm::to_<integer>_f80(libm::trunc_f80(x))` when verification can prove
the truncated value fits. The matching `libm::try_to_<integer>_f80` returns
`Some(value)` for a truncated value that fits and `None` otherwise.
Both accept `libm::truncl(x)` as the explicit truncation argument.

These names are under the `libm` namespace. Each alias shares the
implementation and public contract of its corresponding function.
`libm::abs` and `libm::round_ties_even` remain available for `F64`.

The four integer-rounding functions retain the sign of zero and pass
infinities and NaNs through. Small formats widen finite operands exactly,
call the binary64 rounding implementation, and narrow the result. Sign
operations preserve the exponent and significand in each format. The
native end-to-end tests check target float operations and rounding wrappers.
The [floating-point proof fragment](../../docs/lang.md#floating-point-contracts)
checks bit-level properties, explicit narrowing, and square roots. The MCP
tests verify the FP8 narrowing and square-root bodies and require the commit
endpoint to reject variants that violate their contracts. Proofs for the wider
math API and transcendental functions such as `sin`, `cos`, `exp`, and
`log` remain open.
[Floating-point formats and standards](../../adr/043-versioned-binary-floating-point-formats.md)

C naming is supported for the operations listed above. The C ABI, dynamic
rounding modes, floating-point exception flags and C `errno` behavior
remain deferred.

## F32 conversions for small formats

On Linux x86-64, `from_f32_f16`, `to_f32_f16`, and `sqrt_f16`
use F16C when the CPU and operating system enable it. The F32-to-F16
provider admits the F16C proof assumption for the exact audited hardware
body and its selected, verified `libm::from_f64_f16` fallback.
The conversion saves and restores MXCSR and uses nearest-even, gradual
underflow and masked exceptions inside the instruction template. The square root
uses binary32 arithmetic between the two conversions. The LLMLang
bodies preserve the library's NaN encodings and signed zeros. Narrowing
and square root run with nearest-even rounding and restore MXCSR.
Widening handles binary16 zero and subnormal encodings in software so
the result is independent of the host denormal-input mode.

The F16 conversion fallback and the FP8 conversions use F64 as an exact
intermediate for finite F32 and small-format inputs. The F16 square-root
fallback calls the exact, verified ordinary binary16 square-root provider.
Software square roots for both
FP8 formats and F16 round an integer root directly to the target
format. Software narrowing from F64 rounds the source significand
once at the destination spacing.

## Fixed-width SIMD

For Linux x86-64, `libm::simd_*` exports splats, exact-block loads and
stores, wrapping addition, saturating addition, an `I32×4` shuffle, and bit-field extraction through `libm::simd_extrq_u64`.
Byte shuffle, packed wrapping multiplication, and CRC-32C use explicit
CPU feature checks and LLMLang fallbacks. `simd_shufps_bits_i32x4`
selects lanes across two vectors, and `simd_haddpd_bits_i32x4` adds
the two packed binary64 inputs horizontally while preserving MXCSR.
See [SIMD types and usage](../../docs/lang.md#fixed-width-simd).

`libm::sqrt_e4m3fn` computes the E4M3FN square root with exact midpoint
rounding. Both signs of zero are preserved. NaN and negative nonzero inputs
produce the canonical positive NaN.

Use `libm::from_f64_e5m2` to narrow binary64 directly to E5M2. It rounds
exact dyadic midpoint ties to even, preserves signed zeros and infinities,
and emits the canonical positive NaN for any NaN input.

Use `libm::from_f64_e4m3fn` to narrow binary64 directly to E4M3FN. It
preserves signed zero and rounds dyadic midpoint ties to even. Both signs
of 464 round to the corresponding signed 448. Greater magnitudes,
infinities and NaNs produce the canonical positive NaN.
