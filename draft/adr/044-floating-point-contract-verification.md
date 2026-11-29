# ADR-044 — Verify floating-point function contracts

- **Status** — Accepted
- **Accepted** — 2026-11-29
- **Date** — 2026-11-29
- **Scope** — Floating-point predicate semantics, proof obligations, and verification evidence
- **Related decisions** — [Verification backends](018-formal-verification-backends.md) · [Function contracts](037-scalar-contract-language.md) · [Language versions](038-composite-language-version.md) · [Unified verification](039-unified-compilation-and-contract-verification.md) · [Floating-point formats](043-versioned-binary-floating-point-formats.md)
- **Design sources** — [RT-03 floating-point reproducibility](../../research/language-design/RT-03/RESEARCH-SCENARIO-78-FLOATING-POINT-REPRODUCIBILITY-AND-IEEE-EDGES.md) · [RT-07 formal verification](../../research/formal-verification/RT-07/LLMLang-FORMAL-VERIFICATION.md)

## Context

Real arithmetic can establish a property that fails for machine floats.
A product can overflow before a branch replaces it with a finite value.
Two rounded operations can also differ from one fused operation. Contracts
need to express numeric and bit-level properties of the values the
language actually computes.

## Decision

### Version and predicate semantics

Use the exact language definition from the owning package manifest to
interpret the checked function's canonical signature and body. A
signature in this proof fragment has at least one floating-point
parameter or result. Its other types are `Bool`, `UI8`, `UI16`, `UI32`,
and `UI64`.

| Registered language version | Floating-point types available to the fragment |
| --- | --- |
| `0.1.0.0.0` | None |
| `0.2.1.0.0` | `F64` |
| `0.3.2.0.0` | `F64`, `F32` |
| `0.4.3.0.0` | `F64`, `F32`, `F16`, `E4M3FN`, `E5M2` |
| `0.4.4.0.0` | `F64`, `F32`, `F16`, `F8E4M3FN`, `F8E5M2` |

The two FP8 spellings for each format have the same proof semantics
under their respective versions. This decision adopts the implemented
fragment for these existing tuples. It adds no language component
coordinate or SPG schema field.

`requires` reads the named parameters. `ensures` also reads `result`,
which is reserved for the return value in this fragment.
Both use the existing Boolean or predicate string in the contract rule.
Rules of each kind form a conjunction, with the empty conjunction true.
Check predicates against the exact implementation signature during
ChangeSet validation.

| Expression | Type and meaning |
| --- | --- |
| `bits(x)` | Exact encoding as `UI64` for `F64`, `UI32` for `F32`, `UI16` for `F16`, and `UI8` for either FP8 format. It distinguishes signed zeros and observes NaN signs and payloads. |
| `is_finite(x)` | `Bool`. True for zeros, subnormals, and finite normals. False for infinity and NaN. |
| `is_nan(x)` | `Bool`. True for the format's NaN encodings. E4M3 has NaN encodings `0x7f` and `0xff` and has no infinity. |
| `abs(x)` | Same format. Clear the sign bit of `x`. |
| `exact(x, y)` | `Bool`. Both values are finite, their numeric values agree, and their sign bits agree. Formats may differ. Opposite signed zeros fail this test. |

Predicates support Boolean operations, same-type comparisons, unsigned
word `&`, `|`, and `^`, and same-format floating-point `+`, `-`, `*`,
`/`, and unary negation. Numeric literals take a matching unsigned word
type for integer literals or the matching `F32` or `F64` type from the
other operand. Use bits to specify arbitrary small-format constants.
Numeric comparisons follow IEEE rules: both zeros compare equal, every
NaN compares unequal, and ordered comparisons with NaN are false.

Each arithmetic node rounds to its destination format, to nearest with
ties to even. Preserve each rounding in compound expressions. Preserve
gradual underflow and use the format's specified overflow and NaN rules.
Computed `F32` and `F64` NaNs have unspecified sign and payload. Predicate
arithmetic on these types is available for numeric and classification
tests. Direct bit observation of a computed wide arithmetic expression
inside a predicate is unsupported. `bits(result)` remains available.
If a body can return a wide arithmetic NaN, its bit guarantee must hold
for every NaN encoding permitted by the proof model.

### Body and refinement checks

Lower the checked body with its typed signature. The initial body
fragment supports immutable bindings, expressions, `if/else` values,
and `if condition { return value; }` guards. Model each branch under its
path condition and respect short-circuit evaluation. Include bit
reinterpretation, explicit conversion between wide and small formats,
wide classification methods, supported absolute value and small-format
sign-copy operations, comparisons, and the arithmetic above.

For example, a function taking `x: F64` and returning `F8E4M3FN` can
establish `ensures is_finite(result)` with this body and no precondition:

```text
{
    if x.is_finite() && x.abs() <= 464.0 {
        F8E4M3FN::from_f64(x)
    } else {
        F8E4M3FN::from_bits(0ui8)
    }
}
```

Check that each applicable contract admits at least one input. Prove
each provided postcondition on all inputs admitted by the provided
precondition, with the modeled body result. Where a public or pinned
caller-required contract applies, its precondition must imply the
provided precondition. On that domain, every output allowed by the
provided postconditions must satisfy the applicable postconditions.
This refinement compares contracts using the checked implementation's
signature. Proving the caller's actual arguments or modeling the
execution of a call requires a separate proof obligation outside this
body fragment. Calls, effects, loops, and operations such as `sqrt`
remain outside the floating-point body proof fragment.

The verifier checks these obligations statically. The program retains
its ordinary numeric conversion and arithmetic behavior at runtime.

### Results and evidence

`verify_workspace` checks the exact workspace revision and publishes
floating-point rows under `report.report.floating_checks`. A row
identifies the implementation hash, contract hash, provided contract
hash when present, and obligation kind (`body_conformance`,
`public_refinement`, or `call_refinement`). Public and call refinement
rows carry the applicable interface or caller implementation hash.

| Status | Meaning |
| --- | --- |
| `VERIFIED` | The checked domain is inhabited and every obligation for the row holds in the model. |
| `REJECTED` | A checked contract domain is empty or a model refutes a required implication. |
| `UNKNOWN` | The proof is inconclusive, including exhaustion of solver limits. |
| `UNSUPPORTED` | The obligation is outside the available proof fragment. |

A refutation includes a `counterexample` keyed by parameter name and,
when the proof has a result value, `result`. Each value records its type
and a fixed-width hexadecimal word for a float or unsigned integer, or
a Boolean value for `Bool`. A failed postcondition identifies the rule
hash and predicate. An empty domain has a diagnostic but no witness.
When the body records arithmetic or explicit narrowings, `intermediates`
lists the evaluated operations along the witness path. Each entry has
`operation`, one-based `line` and `column` in the canonical body,
`type`, hexadecimal `bits`, and `classification` of `finite`,
`infinite`, or `nan`. The outer `failures` resolves the rejected
function and contracts from the checked SPG.

The current backend supplies model evidence. A model may choose the bits
of an unspecified wide NaN, so an exact bit witness is a model choice.
Confirmation of source execution requires independent replay evidence.
`commit_workspace` rechecks the revision and blocks publication on a
required check that is refuted, inconclusive, unsupported, or fails to run.

## Validation

Regression coverage exercises guarded narrowing, per-operation rounding,
signed-zero division, FP8 boundaries, bit preservation, and refinement.
MCP tests cover rejected publication, intermediate overflow on the
selected path, and a body outside the available fragment. This evidence
supports the tested translation and cases. Broader translation validation,
call-site proofs, and more library operations remain open.
