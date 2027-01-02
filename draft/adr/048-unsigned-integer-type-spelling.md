# ADR-048 — Use U-prefixed fixed-width unsigned integers

- **Status** — Accepted
- **Accepted** — 2026-11-30
- **Date** — 2026-11-30
- **Scope** — Language spelling, numeric interfaces, verifier types, and package migration
- **Related decisions** — [Composite language version](038-composite-language-version.md) · [Fixed-width integer conversions](042-fixed-width-integer-conversions.md) · [x87 extended floating point](043-versioned-binary-floating-point-formats.md#x87-extended-precision)
- **Design source** — [Numeric literal typing and conversions](../../research/language-design/RT-03/RESEARCH-SCENARIO-73-NUMERIC-LITERAL-TYPING-AND-CONVERSIONS.md)

## Decision

The canonical fixed-width unsigned types are `U8`, `U16`, `U32`, and
`U64`. A width `N` represents integers from 0 through 2ᴺ − 1. Use the
uppercase spelling in signatures and type annotations. Explicit literal
suffixes, numeric interface suffixes, and scalar verifier tags use
`u8`, `u16`, `u32`, and `u64`.

For example, `255u8` has type `U8`, `narrow_u16` selects a `U16`
destination, and `builtin::to_u64_f80(libm::trunc_f80(x))` calls the
proof-only conversion with a `fits_u64(value)` precondition. The other
unsigned conversion interfaces use the same suffix. The previous
`UI8`, `UI16`, `UI32`, and `UI64` spellings and their lowercase
counterparts are retired. The toolchain rejects them at source and
signature admission and supplies no compatibility aliases.

LLMLang `1.5.6.0.0` records the syntax and type-system revisions for this
spelling. The numeric ranges, signed types, conversion policies, and
floating-point algorithms carry forward. Regenerate the bundled
packages under the new tuple, including their signature, contract,
implementation, and binding identities. The existing SPG table schema
and its profile remain sufficient. Package import continues to
match the consumer's language tuple to its dependencies.

## Validation

Check canonical signature round trips and rejection of the retired
spellings. Exercise source suffixes, integer narrowing, bit
reinterpretation, and the verified and runtime-checked `F80` calls.
Import and build the regenerated libraries and run the examples through
MCP with an empty catalog.
