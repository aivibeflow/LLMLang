# ADR-043 — Versioned binary floating-point and x87 extended format

- **Status** — Accepted design
- **Source decisions** — [ADR-043](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/043-versioned-binary-floating-point-formats.md) · [ADR-047](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/047-x87-extended-floating-point.md)
- **Scope** — Scalar binary floating-point formats, including x87 extended precision, and their arithmetic.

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
| `F64` | IEEE binary64 | 1 / 11 / 52 | 1023 | 2⁻¹⁰⁷⁴ | (2 − 2⁻⁵²) × 2¹⁰²³ | `U64` | `0.2.1.0.0` |
| `F32` | IEEE binary32 | 1 / 8 / 23 | 127 | 2⁻¹⁴⁹ | (2 − 2⁻²³) × 2¹²⁷ | `U32` | `0.3.2.0.0` |
| `F16` | IEEE binary16 | 1 / 5 / 10 | 15 | 2⁻²⁴ | 65504 | `U16` | `0.4.3.0.0` |
| `F8E4M3FN` | OFP8 E4M3 | 1 / 4 / 3 | 7 | 2⁻⁹ | 448 | `U8` | `0.4.4.0.0` |
| `F8E5M2` | OFP8 E5M2 | 1 / 5 / 2 | 15 | 2⁻¹⁶ | 57344 | `U8` | `0.4.4.0.0` |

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

The typed `libm` bit constructors and extractors are inverses for every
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

Use the corresponding `libm::from_f32_*` interface to round directly to
`F16`, `F8E4M3FN` or `F8E5M2`. For `F64` input, use
`libm::from_f64_e4m3fn`, `libm::from_f64_e5m2`, or
`libm::from_f64_f16` for the corresponding format. Every finite
value in those three destination formats widens exactly through
`libm::to_f32_*`, `libm::to_f64_e5m2`, `libm::to_f64_e4m3fn`, and
`libm::to_f64_f16`. Widening also retains signed zero and infinities
where present. Widening NaN guarantees a NaN result. The ordinary binary64
widening functions preserve the sign of a NaN and emit the binary64
canonical quiet NaN payload. Their LLMLang bodies use typed `bitcast`.
The direct F64-to-F16 provider checks `rounds_to(value, result)`.
Its integer projection folds all discarded bits into the rounding decision
and preserves signed zero without an intermediate F32 rounding.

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

For example, `libm::to_bits_e4m3fn(libm::from_f64_e4m3fn(464.0))` returns `0x7eu8`,
`libm::to_bits_e4m3fn(libm::from_f64_e4m3fn(465.0))` returns `0x7fu8`, and
`libm::to_bits_e5m2(libm::from_f64_e5m2(61440.0))` returns `0x7cu8`.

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
with software arithmetic and conversions and optional F16C paths for
binary32 conversions and binary16 square root. A backend must preserve the
specified observations to use a different implementation.
[Floating-point contract verification](044-floating-point-contract-verification.md)
uses these semantics for the supported body and predicate fragment.

### Standards conformance and omitted guarantees

The current profile specifies result values and encodings for the
operations defined here. It does not claim full IEEE 754 conformance,
full OFP8 API coverage, or C floating-point-environment compatibility.

| Area | Current guarantee and boundary |
| --- | --- |
| Rounding directions | Arithmetic and numeric conversion use nearest-even as specified above. Integral rounding functions select their named direction. LLMLang exposes no dynamic rounding-mode control and provides no guarantee for a caller-supplied non-default environment. The native F32 and F64 paths assume the default rounding direction and gradual underflow. In particular, native SSE operations can be affected by MXCSR rounding, flush-to-zero, or denormals-are-zero settings installed outside LLMLang. |
| Exception status and traps | LLMLang exposes no sticky flags, flag read or clear API, exception masks, or trap policy. In particular, invalid operation, division by zero, overflow, underflow, and inexact have no specified observable status, including for signaling NaN inputs. There is no guarantee about detecting tininess before or after rounding. An incidental processor flag on a native path is outside the contract. |
| NaN representation | Bit reinterpretation and sign-bit operations have their stated bit-preservation rules. Integral rounding passes non-finite bits through. Arithmetic and conversion use the stated canonical NaNs for small destinations. Widening NaN guarantees classification, and general F32 and F64 arithmetic does not specify a NaN sign or payload. There is no general signaling-NaN flag or payload propagation guarantee. |
| Extended precision | F80 uses canonical x87 extended encodings and its own explicit conversion rules. Noncanonical x87 encodings, a public wire representation, and compatibility with a foreign `long double` ABI are outside its contract. See [ADR-043](043-versioned-binary-floating-point-formats.md#x87-extended-precision). |
| FP8 | OFP8 supplies the E4M3 and E5M2 encodings and conversion rules. LLMLang exposes the non-saturating profile and defines FP8 arithmetic, square root, and F64 conversions separately. No equivalence is promised to a saturating implementation or to another FP8 encoding. |
| Operation coverage and interoperability | The specified operation set does not include IEEE decimal formats, a complete IEEE operation suite such as `totalOrder` or explicit fused multiply-add, or correctly rounded transcendental functions. C-style aliases provide LLMLang bindings. They do not specify a C ABI, `errno`, interoperability with `fenv.h`, or equivalent constant evaluation, promotions, and intermediate precision in other languages. |

The distinction is observable on Linux x86-64. The F16C conversion and
square-root blocks use a local nearest-even environment where needed and
restore MXCSR. For example, `sqrt_f16(-1)` constructs a quiet NaN without
signaling invalid, and `sqrt_f16(2)` returns a rounded F16 without publishing
an inexact flag. The integer fallback likewise supplies the result without
publishing those flags. The x87 F80 arithmetic and math paths restore the
caller's x87 state. The F32 and F64 square roots use verified integer
implementations in `libm` and preserve the NaN encodings of the former scalar
SSE implementations on Linux x86-64. Packed binary64 horizontal addition
has its own fixed local environment and MXCSR restoration rule. See [ADR-049](049-simd-through-builtin.md).

Bitwise agreement with another implementation requires matching the
format, rounding points and directions, underflow and overflow policy,
and relevant NaN and signed-zero rules. The native execution tests
exercise the supported target and cases. They do not certify another
platform, the full standard environments, or another language runtime.
Proof claims remain limited to the supported fragment in
[ADR-044](044-floating-point-contract-verification.md).

## Validation

Exercise every input encoding of `F16`, `F8E4M3FN` and `F8E5M2`, every
operand pair for both eight-bit formats, and all the small-format
conversion midpoints with adjacent inputs. Also cover signed zeros,
NaNs, infinities, subnormals, and ties in the native package tests for
`F32` and `F64`. Check import, signature resolution and calls from a
dependent package through MCP. This evidence covers the tested
semantics and target. Formal proof coverage is defined by the
verification decision linked above. Broader conformance remains open.

## x87 extended precision

### Decision

LLMLang `0.5.5.0.0` introduces `F80` and retains the types and names of
`0.4.4.0.0`. The canonical signature stores the spelling `F80` under its
owning package manifest, using the existing versioned signature identity
and storage. Earlier versions reject the type and its literal suffix.
Package dependencies still use the same language tuple as their consumer.

Use the x87 double-extended format, named `x86_fp80` in LLVM, with one
sign bit, 15 exponent bits, an explicit integer bit, and 63 fraction
bits. The exponent bias is 16383 and the precision is 64 bits. The
smallest positive normal is 2⁻¹⁶³⁸², the smallest positive subnormal is
2⁻¹⁶⁴⁴⁵, and the largest finite magnitude is (2 − 2⁻⁶³) × 2¹⁶³⁸³.
Use the canonical x87 encodings below.
[Intel SDM, Volume 1, x87 FPU](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html) ·
[LLVM floating-point types](https://llvm.org/docs/LangRef.html#floating-point-types)

| Biased exponent | Integer bit | Fraction | Interpretation |
| --- | --- | --- | --- |
| 0 | 0 | 0 | Signed zero |
| 0 | 0 | Nonzero | Subnormal, with magnitude `fraction × 2^(-16445)` |
| 1 through 32766 | 1 | Any | Normal, with magnitude `(1 + fraction × 2^(-63)) × 2^(exponent - 16383)` |
| 32767 | 1 | 0 | Signed infinity |
| 32767 | 1 | Nonzero | NaN |

The draft source surface provides decimal literals with the `f80`
suffix, such as `1.0f80` and `1e4932f80`. The literal requires a decimal
point or an exponent. The decimal spelling has at most 128 characters
after discarding underscores and before the suffix, with a decimal
exponent in `-5000..=5000`. Round the exact decimal value directly to
`F80` using round to nearest, ties to even. Reject literals whose rounded
value would be infinite. Underflow rounds to a subnormal or zero as
appropriate. Unary minus supplies the sign, including for rounded zero.

Same-type `+`, `-`, `*`, and `/` round each result to nearest, ties to
even, with gradual underflow and IEEE overflow and division by zero.
Unary negation flips the sign bit. Signed zeros compare equal. NaNs are
unequal to every value and make all ordered comparisons false.
Arithmetic that produces NaN returns `0x7fffc000000000000000`. Dynamic
rounding and exception flags are outside the language surface.

#### Canonical words

`f80::sign_exponent(value)` returns a `U16` whose high bit is the sign
and whose low 15 bits are the biased exponent.
`f80::significand(value)` returns a `U64` whose high bit is the
explicit integer bit and whose low 63 bits are the fraction.
`f80::from_words(sign_exponent, significand)` accepts these two
unsigned words and preserves a canonical encoding exactly, including
the sign of zero and the sign and payload of a NaN. If the exponent
is zero the integer bit must be clear. If the exponent is nonzero
the bit must be set. A mismatched integer bit yields the positive
canonical quiet NaN, with words `0x7fff` and `0xc000000000000000`.

These words describe the value independently of memory layout.
On System V AMD64, the C `long double` object has size and alignment
of 16 bytes. The x87 payload occupies the first ten bytes in
little-endian order, with the significand first. The six remaining
bytes are padding, outside the canonical words. LLMLang's ten-byte
backend representation and its two-word operations define neither
foreign argument passing nor a portable wire layout.
[System V AMD64 ABI](https://gitlab.com/x86-psABIs/x86-64-ABI)

#### Explicit floating-point conversions

The `libm` package defines `from_<format>_f80` and `to_<format>_f80` for `f64`, `f32`, `f16`, `e4m3fn`, and `e5m2`. Each
pair converts between `F80` and the named format. Widening preserves finite values
exactly. Narrowing rounds the original value once, with nearest-even
rounding and gradual underflow, including the overflow thresholds
defined for each destination. Exactly 464 rounds to 448 in
`F8E4M3FN`, and larger magnitudes produce NaN. Conversions preserve
the sign of zero and preserve signed infinity where the destination
has infinities. A NaN result uses the destination's positive canonical
NaN, including `0x7fc00000` for `F32` and `0x7ff8000000000000`
for `F64`.

#### Explicit fixed-width integer conversions

The `libm` interfaces `from_<integer>_f80` convert each signed or
unsigned fixed-width integer to `F80` exactly. The suffixes are `i8`,
`i16`, `i32`, `i64`, `u8`, `u16`, `u32`, and `u64`. The 64-bit
significand preserves every value of these types, including `U64`'s
maximum value.

Calls to `libm::to_<integer>_f80` or `libm::try_to_<integer>_f80` must use a direct
`libm::trunc_f80(x)` or `libm::truncl(x)` argument. The explicit truncation
rounds toward zero. This syntax also applies to inputs already known
to be integral. For example, `libm::to_i32_f80(libm::trunc_f80(-1.75f80))`
produces `-1`, and `libm::to_u32_f80(libm::trunc_f80(-0.75f80))` produces
zero. A direct `floor_f80` argument does not satisfy the syntax.

The proof-only `to_<integer>_f80` interface has a `requires` rule
`fits_<integer>(value)` on its already truncated argument. The predicate
requires a finite integral value in the destination range. Its signed
interval is `[-2^(W-1), 2^(W-1))`. Its unsigned interval is
`[0, 2^W)`. The lower endpoint is inclusive, and the upper endpoint
is exclusive. The solver checks the precondition at each call under
the caller's provided preconditions and path conditions. A rejected,
unsupported, or inconclusive proof blocks publication and compilation
of affected code. The proof-only lowering does not insert a runtime
range check. Success returns the same mathematical integer.

The explicit runtime interface `try_to_<integer>_f80` returns
`Some(integer)` when the same predicate holds and `None` otherwise,
including on NaN and infinity. The runtime check is ordinary LLMLang.
The `checked_integral_conversion(value, result)` contract verifies both
the `Option` variant and its integer payload.

#### Math interfaces

The `libm` package provides seven `F80` functions. The names in each
row share the same LLMLang implementation and contract.

| Interface | Alias | Behavior |
| --- | --- | --- |
| `abs_f80` | `fabsl` | Clear the sign bit. |
| `copysign_f80` | `copysignl` | Copy the sign bit of the second operand into the first. |
| `trunc_f80` | `truncl` | Round toward zero. |
| `floor_f80` | `floorl` | Round toward negative infinity. |
| `ceil_f80` | `ceill` | Round toward positive infinity. |
| `round_ties_even_f80` | `roundevenl` | Round to the nearest integer with ties to even. |
| `sqrt_f80` | `sqrtl` | Round the square root directly in `F80`. Preserve signed zero and positive infinity. A NaN or negative nonzero input yields canonical NaN. |

The four integral rounding functions return `F80`, retain the sign
of zero and pass through non-finite encodings. The sign functions
preserve all other bits. The square root, sign copy, and integral rounding
implementations use the canonical word operations in ordinary LLMLang.
The square root contract proves nearest-even rounding directly in `F80`.
The rounding contracts compare both words, including signed zero and NaN
payloads.

### Compiler and proof model

The draft backend lowers values to a Rust wrapper around ten bytes and
implements arithmetic with x87 instructions. Each operation saves the
x87 state and starts with 64-bit significand precision, nearest-even
rounding, and masked exceptions. It writes one result in extended
precision and restores the caller's state. Other targets require an
implementation of the same value semantics.

Z3 uses the IEEE-style `(_ FloatingPoint 15 64)` sort. Its leading bit
is implicit. The encoder restores the explicit bit for canonical
counterexamples, which report 20 hexadecimal digits. Contracts can use
the supported comparisons, arithmetic, classification, and other
numeric predicates of the floating fragment. A decimal predicate
operand can infer `F80` from its context. Cross-format `exact(x, y)`
compares finite values at full `F80` precision when either operand is
`F80`. The `bits(x)` predicate requires a single unsigned word type.
For `F80`, `sign_exponent(x)` and `significand(x)` expose the two
canonical words as `U16` and `U64` in contracts.

The saved x87 state includes the caller's sticky flags and exception masks.
New arithmetic flags from the local x87 computation are not published to
the caller. The shared [floating-point conformance boundary](043-versioned-binary-floating-point-formats.md#standards-conformance-and-omitted-guarantees)
also applies to these operations.

### Validation

The MCP integration test authors, verifies, publishes and builds `F80`
functions. It exercises a binary64 precision discriminator, literal
and arithmetic ties, exponent range, subnormals, signed zeros,
infinities, NaN ordering, and restoration of the x87 control word.
It also rejects a false postcondition and an overflowing source literal.
SPG tests check version-gated parsing and signature identity round trips.

Native tests enumerate round trips through each small-format encoding.
MCP tests check destination midpoint rounding and verify calls through the
published square-root, sign-copy, and integral-rounding contracts.
