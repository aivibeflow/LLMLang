# ADR-042 — Require proofs for implicit fixed-width integer narrowing

- **Status** — Accepted
- **Accepted** — 2026-11-29
- **Date** — 2026-11-29
- **Scope** — Scalar integer types, binding initializers, proof and explicit conversion policies
- **Related decisions** — [Scalar contracts](037-scalar-contract-language.md) · [Unified compilation and verification](037-scalar-contract-language.md#unified-compilation-and-verification)
- **Design source** — [Numeric literal typing and conversions](../../research/language-design/RT-03/RESEARCH-SCENARIO-73-NUMERIC-LITERAL-TYPING-AND-CONVERSIONS.md)

## Decision

The fixed-width scalar integers are `I8`, `I16`, `I32`, `I64`,
`U8`, `U16`, `U32`, and `U64`. A signed width W has range
−2^(W−1) through 2^(W−1)−1. An unsigned width W has range 0 through
2^W−1. Unsigned types use the `U` prefix and lowercase literal and interface suffixes. Predicate
arithmetic uses mathematical integers. Execution checks arithmetic at
the operand's type. Signed division truncates toward zero.

An annotated immutable binding can convert its integer initializer to
the target type. Range containment proves a lossless conversion for all
source values. Otherwise the verifier must prove that each successful
initializer value fits in the target range, using path conditions and the
exact required contracts pinned by calls. This rule also applies when
the initializer contains arithmetic. A successful proof permits a cast
without a runtime check. An unproved conversion yields a verification
failure before publication or compilation of the affected implementation.
Calls, returns and arithmetic retain their exact type constraints.

An author can explicitly write `narrow_<type>(value, runtime)` or
`narrow_<type>(value, disable)` as an immutable binding initializer. The
lowercase type suffix must match the binding type. The `runtime` level
returns `ArithmeticOverflow` when the target cannot represent the value.
The provided contract must admit that error when it can occur. The
`disable` level retains the low target-width bits and interprets them
with the target's signedness. Implicit narrowing always uses proof.

The function's provided contract must include a matching
`conversion_check` rule for each explicit conversion. The existing
`CONTRACT_RULES` composite key `(contract_hash, rule_hash)` applies.
The row's kind is `conversion_check`, and its `predicate` is an object
with an ordinary binding identifier string `binding` and a string
`level` of `runtime` or `disable`. The other rule payload fields are
absent. The rule hash covers the kind and predicate. A rule must resolve
to exactly one explicit conversion in the checked body at the recorded
level. The server reports proof failures with the source position,
conversion types and pinned callee requirements.

## Validation

Exercise exact safe intervals and values just outside either end after
multiplication, signed division, addition and subtraction with a pinned
callee contract. Include a provider that guarantees a stronger result
than the caller requires. Check that proof failure blocks both commit
and compilation and that the two explicit modes produce their specified
outcomes.
