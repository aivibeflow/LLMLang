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
rounding and exception flags are outside the language surface. Raw
construction, noncanonical x87 encodings, numeric conversions between
`F80` and other types, and `F80` functions in the system math packages
remain open. The type does not specify a C ABI, Rust primitive ABI,
or wire layout.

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
`F80`. The `bits(x)` predicate requires an existing unsigned word type
and therefore has no `F80` overload.

## Validation

The MCP integration test authors, verifies, publishes and builds `F80`
functions. It exercises a binary64 precision discriminator, literal
and arithmetic ties, exponent range, subnormals, signed zeros,
infinities, NaN ordering, and restoration of the x87 control word.
It also rejects a false postcondition and an overflowing source literal.
SPG tests check version-gated parsing and signature identity round trips.
