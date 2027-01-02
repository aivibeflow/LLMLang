# Checked and proof-only conversion from F80 to integers

An ordinary provider can decode the canonical F80 words. It can reuse
the same conversion body for a proof-only interface and a checked
interface with different result types. Resolve each call through the
selected package binding and its required contract.

A proof-only provider has the signature `(value: F80) -> T` for one
of the eight fixed-width integer types. Its precondition is
`fits_T(value)`, using the corresponding existing spelling such as
`fits_i64(value)`. The precondition requires a finite integral value in
the inclusive-lower, exclusive-upper integer interval. Its guarantee
asserts exact numerical equality between the input and result. Both F80
zeros compare equal to integer zero. At an admitted conversion call,
the source argument must be a direct call to `libm::trunc_f80` or
`libm::truncl`. This check follows the selected conversion contract and
applies to named calls and exact implementation pins. Parentheses are
allowed. A local holding the truncation result fails the source
requirement even if it meets the mathematical range precondition.

## Admission

Derive required build proofs from the resolved call contract and typed
signature. In the first supported profile the required contract has an
unconditional build-checked `fits_T(parameter)` precondition for an
F80 parameter of a function returning `T`. Match the rule's parsed
predicate and types. Raw builtin names and arbitrary predicate text
substrings do not decide admission. Associate admission with each
reachable caller, selected implementation, required contract, and
target. Require verified callee-precondition evidence for those exact
edges and verified provider-body and applicable refinement evidence.
Require the same checks when building a freshly imported package.
Missing, unsupported, or rejected proof has the same build outcome as a
failed range proof. An empty aggregate verification report cannot
supply the evidence.

Use the ordinary bit operations to decode the input. The verified
provider can rely on its precondition and does not need a runtime range
check on admitted calls. The unchecked provider is available as an
LLMLang interface scoped by this admission policy. A foreign export
needs a checked adapter or a separate explicit unsafe contract because
an external caller does not run LLMLang admission.

A staged regression should build a valid ordinary caller and reject
a caller whose input is just beyond a boundary, a caller that changes
the selected required contract without valid refinement, and a
freshly imported caller lacking proof. Include call sites inside an
unreachable branch so the path condition remains part of admission.

## Checked results

A checked provider returns `Option<T>`. Its total postcondition
`checked_integral_conversion(value, result)` requires `Some(integer)`
exactly when the input fits. The integer must equal the input
mathematically. Otherwise the result is `None`. This predicate checks
the tag independently of the payload and makes the payload observable
only in the `Some` case.

The first proof IR needs a one-bit tag and a word of the target width.
The solver can encode both as one bit-vector of width `W + 1`. Build
`Some` from the present tag and a correctly typed word. Build `None`
from the absent tag, with a zero padding word in generated terms. A
contract observing a symbolic result pays attention only to the tag
when the option is absent. This supports branches and early returns
with `Some` and `None`. Destructuring and option-valued arguments
can be added once shared with other proof routes. The Rust ABI keeps
the ordinary Rust `Option<T>` and does not expose the solver layout.

The independent symbolic fixture checks all canonical F80 inputs for
all eight widths and signedness pairs. It compares the checked tag and
payload and the proof-only payload on its admitted domain against SMT
floating-point range, integrality, and conversion. Negative controls
accept a fractional input, accept an out-of-range value, or change the
returned integer. This fixture establishes the conversion relation.
It does not establish server build admission or source projection.
