# Checked record quotients and concrete payload projection

Parent `c1e7e756f46642e136fad61e2b6025173726a7a2`.
This extends the [concrete record expression path](implementation-073-075-record-expressions.md)
on Linux x86-64. It retains the static field contracts, selected layouts,
qualified aliases and existing affine cleanup providers.

## Arithmetic

[ADR-042](../adr/042-fixed-width-integer-conversions.md) specifies checked
operand-width arithmetic and signed division toward zero. The state solver
uses nonnegative magnitudes and applies the sign after division. Remainder
uses the dividend minus the product of the divisor and that quotient.
Both operations require a nonzero divisor. The minimum signed value with
divisor −1 fails both operations, including remainder, consistent with the
checked native integer operations. Range and definedness must be proved on
each reachable prefix before the solver requests a post-state model.

Fixed-width integer casts and annotated immutable integer bindings use
target-range proofs. Word casts preserve the selected ABI, named word type
and explicit same-sign conversion. Only the verified native syntax copy
gets Rust type names and casts. For example, the following normalization
is safe over the entire U16 range.

```
let scaled: U8 = p.tail.last_value % 101u16;
```

The fixture also converts `(-17i16 / 5i16) + 3i16` and
`-2i16 - (-17i16 % 5i16)` to U8. Both must be zero. Rounding toward
negative infinity or using Euclidean remainder would violate a conversion
bound. The fixture checks signed native results against Rust for nine
dividends including both I32 endpoints.

## Payloads

[ADR-066](../adr/066-closed-enums.md) defines nominal hashes, ordered scalar
payloads and a U32 discriminant followed by an aligned union. The ordinary
record layout reader derives geometry from the validated declaration.
The Linux I/O boundary fixture checks the archived ReadOutcome declaration
independently. A one-field wrapper occupies 16 bytes with alignment 8.
The existing specialized I/O readers and C interface admission stay unchanged.

The admitted forms are copyable closed enums, explicit constructors with
ordered fixed integer or Boolean literals, and exhaustive unguarded field
matches. Each arm returns one positional payload binder or a scalar literal
of the common result type. Named text retains the exact declaration pin
and variant name. The semantic body normalizes each binder to an arm-local
index. Match order, member path, variant and selected tuple slot are retained.

```
let old = match p.base.first.sample {
    constant::nested::Sample::Data(x, n, good) => x,
    constant::nested::Sample::Empty => 0i16,
};
```

The verifier shares an entry discriminant and typed payload slots across
reads of the same physical field. After replacement it uses the last
constructor visible at the snapshot. A preceding local retains its original
value. A consuming error destroys the owner and success transfers it.
The original artifact runs unchanged. A second instrumented compilation
checks the order and values of the four cleanup calls.

## Reproduction and limits

In `draft/build/server`, build with
`cargo build --locked --features unified-conformance --bin llmlang-server`.
Run `python3 -B tests/unified_record_quotients.py target/debug/llmlang-server`.
The test uses ordinary MCP authoring, canonical text replay, independent
body and implementation hash checks, a clean Git package, separate File
and SQLite imports and native O0/O3 witnesses.

State-view comparisons remain limited to unit enums. A payload value
cannot be represented by its ordinal alone. General arm expressions,
guarded enum matching, non-Copy payload extraction, partial moves and
arbitrary destructors are outside this projection. The qualified route
requires empty function contracts. ADR-042 runtime and disable helpers
require a conversion_check rule and the current verifier admits that rule
only on scalar signatures. These helpers are refused on this route.

## Focused evidence

The ordinary authoring run verified 60 mutation and five construction
checks. A second verification reused 71 state checks across the workspace.
Canonical replay and the two independent imports recovered version
`561fd17669a1c4bab2a37d2e208358b55f83c199e744c6ab2d86b91bb1834e5c`.
Both stores passed Linux x86-64 O0 and O3 execution and cleanup traces.
Both refused a build receipt with the word width changed to 32.
The refusal session rejected 18 invalid named bodies and a copyable
container with a forbidden enum. Reuse counts describe the ordinary
state cache only. No external proof certificate was checked.

Eleven staged counterexamples failed verification and commit. These
include zero divisors, signed minimum divided by −1 and the corresponding
remainder, early and normal exit payload witnesses, three unsafe
narrowings, an invariant violation after a payload read and an unsafe
cleanup remainder. Each failed state check identifies the staged
implementation. Prior POD and unit-enum fixtures and seven earlier
record, package, constructor and cleanup fixtures passed on the same
server. The archived Linux I/O check covered the launcher staging and
layout boundary only.
