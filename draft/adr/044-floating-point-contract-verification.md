# ADR-044 — Verify floating-point function contracts

- **Status** — Accepted
- **Accepted** — 2026-11-29
- **Date** — 2026-11-29
- **Scope** — Floating-point predicate semantics, proof obligations, and verification evidence
- **Related decisions** — [Verification backends](018-formal-verification-backends.md) · [Function contracts](037-scalar-contract-language.md) · [Language versions](038-composite-language-version.md) · [Unified verification](037-scalar-contract-language.md#unified-compilation-and-verification) · [Floating-point formats](043-versioned-binary-floating-point-formats.md)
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
parameter or result. Its other types are `Bool`, `U8`, `U16`, `U32`,
and `U64`.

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
| `bits(x)` | Exact encoding as `U64` for `F64`, `U32` for `F32`, `U16` for `F16`, and `U8` for either FP8 format. It distinguishes signed zeros and observes NaN signs and payloads. |
| `is_finite(x)` | `Bool`. True for zeros, subnormals, and finite normals. False for infinity and NaN. |
| `is_nan(x)` | `Bool`. True for the format's NaN encodings. E4M3 has NaN encodings `0x7f` and `0xff` and has no infinity. |
| `abs(x)` | Same format. Clear the sign bit of `x`. |
| `exact(x, y)` | `Bool`. Both values are finite, their numeric values agree, and their sign bits agree. Formats may differ. Opposite signed zeros fail this test. |
| `sqrt(x)` | Same-format square root rounded once to nearest, ties to even. Preserve signed zero and positive infinity where representable. Negative nonzero inputs and NaNs yield NaN. |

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
Square root uses the same rounding and NaN rules as arithmetic.
Computed `F32` and `F64` NaNs have unspecified sign and payload. Computed
values of these types in predicates are available for numeric and classification
tests. Direct bit observation of a computed wide arithmetic expression
or square root inside a predicate is unsupported. `bits(result)` remains available.
If a body can return a wide arithmetic NaN, its bit guarantee must hold
for every NaN encoding permitted by the proof model.

### Body and refinement checks

Lower the checked body with its typed signature. The initial body
fragment supports immutable bindings, expressions, `if/else` values,
and `if condition { return value; }` guards. Model each branch under its
path condition and respect short-circuit evaluation. Include bit
reinterpretation, explicit conversion between wide and small formats,
comparisons and the arithmetic above. Typed `bitcast` expressions
reinterpret the operand's bit vector. Numeric primitives reached through
registered builtin interfaces use those interfaces' modeled operations.
Library sign copying uses bit operations expressed in its body.
Body casts between typed fixed-width words of the same signedness
extend the sign or zero bits on widening and keep the low bits on
narrowing. Body addition and subtraction on matching unsigned words
use the source's checked arithmetic semantics. Prove that each such
operation is defined on its execution path before checking the
function's guarantees. Reject a proof when an admitted execution
overflows or underflows. Integer shifts accept nonnegative literal
counts smaller than the left operand's width. Signed right shifts extend the
sign bit.

For example, a function taking `x: F64` and returning `F8E4M3FN` can
establish `ensures is_finite(result)` with this body and no precondition:

```text
{
    if libm::is_finite_f64(x) && libm::abs_f64(x) <= 464.0 {
        builtin::from_f64_e4m3fn(x)
    } else {
        libm::from_bits_e4m3fn(0u8)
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
signature.

For direct calls, use the pinned implementation and required contract
from `call("implementation_hash", "required_contract_hash", arguments...)`.
For named calls, use the implementation selected from the caller's
package and dependency bindings and the interface's required contract.
Use the same resolution as the native toolchain for the verification
target. The draft server verifies named calls for Linux x86-64.

On every path reaching the call, check that the evaluated arguments
satisfy the required and provided preconditions using the callee's
parameter names and types. Model the caller's result by expanding the
exact callee body on that path, including calls to dependencies. All
expanded signatures and bodies must lie in the modeled fragment or
have an applicable registered primitive model. The square-root
interfaces in `builtin` use typed `builtin__sqrt_*` primitives.
Expand library wrappers as ordinary calls. At the primitive boundary
use the exact registry's `floating_square_root` outcome for the
runtime result. The predicate `sqrt(x)` expresses the mathematical
operation rounded to its format.
Contract refinement remains a separate check. A callee with an empty
contract can still contribute its exact modeled result to the caller.
Recursive calls, effects, and loops remain outside the fragment.

The verifier checks these obligations statically. The program retains
its ordinary numeric conversion and arithmetic behavior at runtime.

### Results and evidence

`verify_workspace` checks the exact workspace revision and publishes
floating-point rows under `report.report.floating_checks`. A row
identifies the implementation hash, contract hash, provided contract
hash when present, and obligation kind (`body_conformance`,
`public_refinement`, `call_refinement`, or `callee_precondition`).
Refinement rows carry the applicable interface or caller implementation
hash. A call precondition row carries the callee implementation hash.
Rows that use registered primitive models list their contract
digests in `primitive_assumptions`. The primitive boundary report
retains the runtime conformance assumption.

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
`infinite`, or `nan`. Nested operations carry the implementation hash
whose body contains that location. A failed call precondition also
reports the actual caller and callee hashes, required and violated
contract hashes, rule hash, call location, and typed argument values.
The outer `failures` resolves the rejected function, callee where
applicable, and contracts from the checked SPG.

The current backend supplies model evidence. A model may choose the bits
of an unspecified wide NaN, so an exact bit witness is a model choice.
Confirmation of source execution requires independent replay evidence.
`commit_workspace` rechecks the revision and blocks publication on a
required check that is refuted, inconclusive, unsupported, or fails to run.

## Validation

Regression coverage exercises guarded narrowing, per-operation rounding,
signed-zero division, FP8 boundaries, bit preservation, refinement,
and all FP8 square-root encodings.
MCP tests cover rejected publication, intermediate overflow on the
selected path, a body outside the available fragment, and calls through
direct pins and dependency bindings. This evidence supports the tested
translation and cases. Broader translation validation, recursive and
modular call proofs, and more library operations remain open.
