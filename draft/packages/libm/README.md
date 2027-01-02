# LLMLang math library

`libm` has no package dependencies. Import this directory through MCP and
compare the returned `version_hash` with the
[current catalog](../../build/server/tests/fixtures/maintained_feature_profiles.json).
Its 121 functions comprise 110 portable implementations and 11 Linux
x86-64 SIMD implementations. Eight are private helpers. Aliases give
the package 143 public [bindings](bindings.dump).

## Scalar functions

Use `libm::sqrt_f64(9.0)` for `F64` or `libm::sqrt_f32(9.0)` for `F32`.
The C spellings in the table are LLMLang aliases sharing the corresponding
implementation and contract. The package has no C ABI exports and makes
no guarantees about C errno, exception flags or dynamic rounding modes.

Each scalar function below takes and returns the type in its column.
`copysign` takes two arguments, magnitude and sign. Each other function
takes one argument.

| `F64` name | `F32` name | Aliases for `F64`, `F32` | Behavior |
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

For square roots, `F32` and `F64` preserve an input NaN’s sign and payload
and set its quiet bit. Negative nonzero numeric inputs return the x86
indefinite NaN. `F80` returns its positive canonical quiet NaN for both cases.

All seven operations in the table also have `_f16`, `_e4m3fn`, `_e5m2`, and `_f80` names.
For example, `libm::sqrt_f16(x)` takes and returns `F16`, and
`libm::sqrt_e4m3fn(x)` takes and returns `F8E4M3FN`. They follow the behavior
in the table, rounded in their own format. `F16` has the additional
`_Float16` spellings `fabsf16`, `copysignf16`, `truncf16`, `floorf16`,
`ceilf16`, `roundevenf16`, and `sqrtf16`.
`F80` has the aliases `fabsl`, `copysignl`, `truncl`, `floorl`, `ceill`,
`roundevenl`, and `sqrtl`. Its square root and integral rounding run
at extended precision, and its sign operations preserve all other bits.

`libm::abs` and `libm::round_ties_even` also name the `F64` functions.
The four integral rounding functions retain the sign of zero and pass
infinities and NaNs through.

## Bit access and conversions

`libm::from_bits_*` and `libm::to_bits_*` use a typed `bitcast` to
reinterpret a fixed-width bit pattern without changing its bits.
The suffixes are `f64`, `f32`, `f16`, `e4m3fn` and `e5m2`.

Use `libm::to_f64_f16(value)`, `libm::to_f64_e4m3fn(value)`, and
`libm::to_f64_e5m2(value)` to widen small floats to binary64. These
ordinary LLMLang functions preserve finite values exactly, including
the sign of zero, and retain signed infinity for F16 and E5M2.
Each NaN maps to a binary64 quiet NaN with the same sign and canonical
payload.

For floating-point inputs, the `libm::from_<format>_f80` functions widen
`f64`, `f32`, `f16`, `e4m3fn`, and `e5m2` to `F80` in LLMLang.
Use `libm::from_<integer>_f80` for exact widening of signed and unsigned
8-, 16-, 32- and 64-bit integers. Integer zero widens to positive zero.
The `libm::to_<format>_f80` functions round once to the destination format,
as in `libm::to_f64_f80(libm::sqrtl(9.0f80))`.
Use `libm::to_<integer>_f80(libm::trunc_f80(x))` when verification can prove
the truncated value fits. The matching `libm::try_to_<integer>_f80` returns
`Some(value)` for a truncated value that fits and `None` otherwise.
Both accept `libm::truncl(x)` as the explicit truncation argument.

## F32 conversions for small formats

`from_f32_f16`, `from_f32_e4m3fn` and `from_f32_e5m2` widen the input to
`F64` before narrowing once to the destination format. The corresponding
`to_f32_*` functions also use `F64` as an exact intermediate for finite
values. The selected implementations require no F16C provider.
The `F16` and FP8 square roots round the integer root directly to the
destination format.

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

See the [floating-point contracts](../../docs/lang.md#floating-point-contracts)
and [format definitions](../../adr/043-versioned-binary-floating-point-formats.md)
for the rounding rules and representations.

## Verification and replay

The [current publication](../../build/server/tests/fixtures/libm_publication.json)
retains the verification and commit attempts for 388 distinct obligations.
They cover 132 body checks, 143 public contract refinements and 113 calls.
All have a final solver verdict of `VERIFIED`. This count describes the
selected source and contracts. Native execution and independent proof
checking are separate claims.

Run [the provider check](../../../tools/bootstrap/current_libm_provider.py)
from the repository root on Linux x86-64. Supply a
[conformance server](../../docs/server.md#author-a-unified-profile-package)
and set `work` to an existing scratch directory with neither of these
subdirectories. The first command checks the
archived files and original toolchain identity on both stores. The second
authors and verifies the package, measures the actual server and Z3 image
and checks the resulting obligations, bindings and native output.

```sh
python3 -B tools/bootstrap/current_libm_provider.py "$server" "$work/restore" restore
python3 -B tools/bootstrap/current_libm_provider.py "$server" "$work/verify" numbers
```

## Fixed-width SIMD

The 11 Linux x86-64 operations work on 128-bit vectors.

| Function | Inputs and result |
| --- | --- |
| `simd_splat_*` | Replicates one scalar into every lane. |
| `simd_load_*` | Loads a vector from an exact-size read block. |
| `simd_store_*` | Stores a vector to an exact-size write block. |
| `simd_shuffle_i32x4` | Selects four lanes from one vector using four two-bit fields of a `U8` control. |
| `simd_shufps_bits_i32x4` | Selects the first two lanes from the left vector and the last two from the right vector. |

The suffixes for splats, loads and stores are `u8x16`, `i16x8` and
`i32x4`. See [SIMD types and usage](../../docs/lang.md#fixed-width-simd).

The [native SIMD tests](../../build/server/tests/simd_native.py) also
exercise ten instruction providers in a temporary catalog, including
packed arithmetic, byte shuffle, bit extraction and CRC-32C. Their
instruction reviews are pending. These providers are absent from
the published bindings.
