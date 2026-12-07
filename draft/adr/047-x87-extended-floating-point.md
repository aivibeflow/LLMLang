# ADR-047 — Add the x87 extended floating-point type

- **Status** — Accepted
- **Accepted** — 2026-11-30
- **Date** — 2026-11-29
- **Scope** — The `F80` source type, arithmetic, and contract verification on the draft Linux x86-64 backend
- **Related decisions** — [Composite language version](038-composite-language-version.md) · [Binary floating-point formats](043-versioned-binary-floating-point-formats.md) · [Floating-point contract verification](044-floating-point-contract-verification.md)

## Context

Some calculations need a larger exponent range or more precision than
binary64 provides. Rust's stable primitive types do not include the x87
extended format. LLMLang needs a fixed source type and proof model before
it can select a lowering for that format. The source type describes
numeric semantics independently of the host's C `long double` ABI.
[RT-03 floating-point reproducibility](../../research/language-design/RT-03/RESEARCH-SCENARIO-78-FLOATING-POINT-REPRODUCIBILITY-AND-IEEE-EDGES.md)

## Decision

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

### Canonical words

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

### Explicit floating-point conversions

The `libm` package defines `from_<format>_f80` and `builtin` defines
`to_<format>_f80` for `f64`, `f32`, `f16`, `e4m3fn`, and `e5m2`. Each
pair converts between `F80` and the named format. Widening preserves finite values
exactly. Narrowing rounds the original value once, with nearest-even
rounding and gradual underflow, including the overflow thresholds
defined for each destination. Exactly 464 rounds to 448 in
`F8E4M3FN`, and larger magnitudes produce NaN. Conversions preserve
the sign of zero and preserve signed infinity where the destination
has infinities. A NaN result uses the destination's positive canonical
NaN, including `0x7fc00000` for `F32` and `0x7ff8000000000000`
for `F64`.

### Explicit fixed-width integer conversions

The `libm` interfaces `from_<integer>_f80` convert each signed or
unsigned fixed-width integer to `F80` exactly. The suffixes are `i8`,
`i16`, `i32`, `i64`, `u8`, `u16`, `u32`, and `u64`. The 64-bit
significand preserves every value of these types, including `U64`'s
maximum value.

Calls to `to_<integer>_f80` or `try_to_<integer>_f80` must use a direct
`libm::trunc_f80(x)` or `libm::truncl(x)` argument. The explicit truncation
rounds toward zero. This syntax also applies to inputs already known
to be integral. For example, `builtin::to_i32_f80(libm::trunc_f80(-1.75f80))`
produces `-1`, and `builtin::to_u32_f80(libm::trunc_f80(-0.75f80))` produces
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
including on NaN and infinity. It performs the check at runtime. Its
`Option` result lies outside the draft floating contract fragment,
which models the proof-only integer conversion and exact widening.

### Math interfaces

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
preserve all other bits. The `copysign_f80` and integral rounding
implementations use the canonical word operations in ordinary LLMLang.
The rounding contracts compare both words, including signed zero and NaN
payloads. For the native square root provider, the proof route uses the
contract registered for that primitive implementation.

## Compiler and proof model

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

## Validation

The MCP integration test authors, verifies, publishes and builds `F80`
functions. It exercises a binary64 precision discriminator, literal
and arithmetic ties, exponent range, subnormals, signed zeros,
infinities, NaN ordering, and restoration of the x87 control word.
It also rejects a false postcondition and an overflowing source literal.
SPG tests check version-gated parsing and signature identity round trips.

Native tests enumerate round trips through each small-format encoding.
MCP tests check destination midpoint rounding and verify calls through the
registered square-root, sign-copy, and integral-rounding models.
