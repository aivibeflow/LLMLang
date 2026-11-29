# ADR-043 — Specify versioned binary floating-point formats

- **Status** — Accepted
- **Accepted** — 2026-11-29
- **Date** — 2026-11-29
- **Scope** — Native floating-point types, encoding, arithmetic, conversions, and the corresponding `libm` operations
- **Related decisions** — [Language component versions](038-composite-language-version.md) · [Unified compilation and verification](039-unified-compilation-and-contract-verification.md) · [Fixed-width integer conversions](042-fixed-width-integer-conversions.md)
- **Design source** — [RT-03 floating-point reproducibility and IEEE edge cases](../../research/language-design/RT-03/RESEARCH-SCENARIO-78-FLOATING-POINT-REPRODUCIBILITY-AND-IEEE-EDGES.md)

## Context

A canonical signature must identify the value set and encoding independently
of the compilation target. In particular, two eight-bit formats can differ in
both range and special values. Native code, tests and future proof backends
need the same rules for each format, including where rounding occurs and which
details of NaN encodings are observable.

## Decision

### Standards and language versions

Use [IEEE Std 754-2019](https://standards.ieee.org/ieee/754/6210/)
(DOI `10.1109/IEEESTD.2019.8766229`) for the binary16, binary32 and
binary64 interchange formats and the IEEE operations specified below.
Use [OCP 8-bit Floating Point Specification (OFP8), revision 1.1](https://www.opencompute.org/documents/ocp-8-bit-floating-point-specification-ofp8-revision-1-1-final-pdf/),
effective June 22, 2026, §5.1 for the E4M3 and E5M2 encodings and §5.2.1
for the non-saturating conversion rule. Appendix A gives the overflow
midpoints. LLMLang names the types `F8E4M3FN` and `F8E5M2`. The `F8`
prefix identifies the width. The suffixes match the encoding names
`E4M3FN` and `E5M2` used by [ONNX](https://onnx.ai/onnx/technical/float8.html).
The LLMLang version fixes these editions. A later edition requires a
separate compatibility decision.

| LLMLang type | Standard format | Sign / exponent / fraction bits | Exponent bias | Smallest positive subnormal | Largest finite magnitude | Bit type | First supported language version |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `F64` | IEEE binary64 | 1 / 11 / 52 | 1023 | 2⁻¹⁰⁷⁴ | (2 − 2⁻⁵²) × 2¹⁰²³ | `UI64` | `0.2.1.0.0` |
| `F32` | IEEE binary32 | 1 / 8 / 23 | 127 | 2⁻¹⁴⁹ | (2 − 2⁻²³) × 2¹²⁷ | `UI32` | `0.3.2.0.0` |
| `F16` | IEEE binary16 | 1 / 5 / 10 | 15 | 2⁻²⁴ | 65504 | `UI16` | `0.4.3.0.0` |
| `F8E4M3FN` | OFP8 E4M3 | 1 / 4 / 3 | 7 | 2⁻⁹ | 448 | `UI8` | `0.4.4.0.0` |
| `F8E5M2` | OFP8 E5M2 | 1 / 5 / 2 | 15 | 2⁻¹⁶ | 57344 | `UI8` | `0.4.4.0.0` |

The listed tuples are exact supported package language definitions.
`0.3.2.0.0` includes `F64` and `F32`. Version `0.4.3.0.0` introduced
`F16` and the two FP8 encodings with the spellings `E4M3FN` and `E5M2`.
Version `0.4.4.0.0` retains the same encodings and uses the prefixed
names. The unprefixed type spellings apply only to `0.4.3.0.0`. The
package manifest selects which names are valid in canonical signatures.
Function signatures and existing SPG tables carry the type
names. The floating-point formats require no new table or column.

### Encodings and interpretation

Interpret bits as a sign bit in the most significant position, followed
by the biased exponent and the fraction in the least significant bits.
Let `s` be the sign bit, `e` the stored exponent, `f` the unsigned
fraction field, `m` its width and `b` the exponent bias.

- A finite normal encodes `(-1)^s × (1 + f × 2^(-m)) × 2^(e-b)`.
- With `e = 0`, a nonzero fraction encodes the subnormal
  `(-1)^s × f × 2^(1-b-m)`. A zero fraction encodes signed zero.
- In `F16`, `F32`, `F64` and `F8E5M2`, an all-ones exponent and zero
  fraction encode signed infinity. An all-ones exponent and nonzero
  fraction encode NaN.
- In `F8E4M3FN`, `0x7f` and `0xff` encode NaN. The remaining all-ones
  exponent encodings are finite normals. `F8E4M3FN` has no infinities.

The typed `builtin` bit constructors and extractors are inverses for every
pattern of the corresponding unsigned bit type. They preserve the NaN
payload and signed zero. They operate on a bit word. Wire byte order
belongs to the caller's serialization format.

### Arithmetic and numeric conversion

Use IEEE value semantics for same-type addition, subtraction,
multiplication, division and comparisons. Apply round to nearest, ties
to even (`roundTiesToEven`) at each result in its destination precision.
For example, multiplication followed by addition has two rounding
steps. Retain gradual underflow and signed zero. Signed zeros compare
equal. A NaN compares unequal to every value, including itself, and
ordered comparisons with a NaN are false. Unary negation flips the
sign bit and keeps all other bits.

OFP8 specifies interchange and conversions. LLMLang defines arithmetic
for the two FP8 types by applying the same value rules and encoding the
result in the destination format with the overflow behavior below.
The floating-point environment exposed here uses a fixed rounding
mode. Dynamic rounding, floating-point exception flags and traps
remain open.

For a destination `F16`, `F8E4M3FN` or `F8E5M2`, use the corresponding `builtin::from_f32_*` interface
or `builtin::from_f64_*` to round directly to that format. Every finite
value in those three destination formats widens exactly through
`builtin::to_f32_*` and `builtin::to_f64_*`. Widening also retains signed zero
and infinities where present. Widening NaN guarantees a NaN result.

| Destination | Overflow boundary for a finite input rounded to nearest | Infinite source or result |
| --- | --- | --- |
| `F16` | Magnitudes at or above 65520 become signed infinity. | Signed infinity. |
| `F8E4M3FN` | Magnitudes above 464 become NaN. Exactly 464 rounds to 448 with the input sign. | NaN. |
| `F8E5M2` | Magnitudes at or above 61440 become signed infinity. | Signed infinity. |

OFP8 defines both saturation modes. The LLMLang conversion API exposes
the non-saturating rule. Saturating conversions remain open. The
`F64` conversion and arithmetic for FP8 apply
LLMLang's rules above. Their behavior is specified here independently
of OFP8's list of wider source formats. The native backend uses the
IEEE overflow rules for `F32` and `F64`.

Arithmetic and numeric conversions that yield a NaN in a small
destination format return `0x7e00` for `F16`, `0x7f` for `F8E4M3FN`,
and `0x7e` for `F8E5M2`. Native arithmetic in `F32` and `F64` guarantees
NaN classification where appropriate and leaves the arithmetic NaN sign
and payload unspecified. Bit reinterpretation and sign-bit operations
retain their separate bit-level guarantees.

For example, `builtin::to_bits_e4m3fn(builtin::from_f64_e4m3fn(464.0))` returns `0x7eui8`,
`builtin::to_bits_e4m3fn(builtin::from_f64_e4m3fn(465.0))` returns `0x7fui8`, and
`builtin::to_bits_e5m2(builtin::from_f64_e5m2(61440.0))` returns `0x7cui8`.

### Math package and implementation boundary

The `libm` package binds the format-specific names to the following
operations. Each function's operands and result use the same format.

| Operation | Result |
| --- | --- |
| `abs` | Clear the sign bit. |
| `copysign` | Copy the sign bit from the second operand and keep the other bits from the first. |
| `trunc` | Round to an integer toward zero. |
| `floor` | Round to an integer toward negative infinity. |
| `ceil` | Round to an integer toward positive infinity. |
| `round_ties_even` | Round to the nearest integer, choosing the even integer on a tie. |
| `sqrt` | Round the square root directly in the argument's format. Preserve signed zero and positive infinity. A negative nonzero argument or NaN yields NaN. |

The four integral rounding operations return a value of the same float
type, retain the sign when the result is zero and pass non-finite input
bits through. Explicit suffixes are `_f64`, `_f32`, `_f16`, `_e4m3fn` and
`_e5m2`. C-style aliases for the IEEE types retain the LLMLang function
signature and binding.
C ABI compatibility and C `errno` are outside the package's scope.

The Linux x86-64 draft backend uses native binary32 and binary64. It
represents `F16` as a 16-bit word and the FP8 types as eight-bit words,
with software arithmetic and conversions. A backend must preserve the
specified observations to use a different implementation.
[Floating-point contract verification](044-floating-point-contract-verification.md)
uses these semantics for the supported body and predicate fragment.

## Validation

Exercise every input encoding of `F16`, `F8E4M3FN` and `F8E5M2`, every
operand pair for both eight-bit formats, and all the small-format
conversion midpoints with adjacent inputs. Also cover signed zeros,
NaNs, infinities, subnormals, and ties in the native package tests for
`F32` and `F64`. Check import, signature resolution and calls from a
dependent package through MCP. This evidence covers the tested
semantics and target. Formal proof coverage is defined by the
verification decision linked above. Broader conformance remains open.
