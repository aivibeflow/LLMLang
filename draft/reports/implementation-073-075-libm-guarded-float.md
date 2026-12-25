# Guarded libm operations in the two float readers

This follows the [historical refusal review](implementation-073-075-libm-rounder-review.md)
at checkpoint `a9e000298c9b1640b41c2e70b624f49e75a8ddd0`. The five
original libm functions retain their stored source, contracts and target
columns. The old reader at that checkpoint could not lower them. The
current comparison uses both updated readers and rechecks the original
and printed source against the same resolved calls. The five BodyHashes
in the [comparison snapshot](../build/server/tests/fixtures/package_equivalence_snapshot.json)
measure canonical equality. They confer no admission on a unified package.
The unified profile still rejects these floating signatures.

## Domains and identity

The [closed operations](../src/library/canonical_ast/guarded_float.rs)
encode the input and output formats and, where applicable, the intermediate
format and rounding rule. The operand is an ordinary typed expression.
CPU detection remains a separate literal query. A feature test and the
positions of the software and hardware branches contribute to the body
identity. Linux x86-64 selection and the SIMD language edition are checked
separately. A runtime capability is unknown to the solver and shared
throughout one evaluation. Both routes must satisfy the contract.

The [proof expansion](../src/server/floating_body.rs) records each domain
as an obligation under its reaching path, including the right side of
short-circuit operators. The [floating terms](../src/server/floating_terms.rs)
use the following semantics.

| Operation | Required on the reaching path | Result |
| --- | --- | --- |
| F16C widening | Feature available, no NaN or subnormal | Exact low-lane F32 |
| F16C narrowing | Feature available, no NaN | Low-lane F16 rounded to nearest, ties to even |
| F16C square root | Feature available, ordered input at least zero | Exact widening, nearest-even F32 square root, nearest-even narrowing |
| Exact signed conversion | Integral input in the half-open signed range | F32 to I32 or F64 to I64 with exact value |

The signed bounds are powers of two. The strict upper comparison avoids
rounding the signed maximum into the first invalid value. An out-of-domain
SMT conversion is never a premise for its own domain check. The canonical
integer cast remains separate. Signed masks and equality tests infer a
bare integer from a typed I32 or I64 peer.

For fresh F16C providers, the two recorded assumptions cover process feature
detection and register assembly. The proof expands the complete source,
including the software route. The existing registered provider model
remains separate. The solver cannot establish CPUID, XCR0, MXCSR restoration
or native instruction correspondence. The [native comparison](../src/server/libm_f16c_archive.rs)
checks emitted code and observations independently. The exact arithmetic
oracle retains its refusal to expose computed F32/F64 NaN payloads. This
affects the portable narrowing helper on NaNs and the rounders' bit-based
absolute value on infinity minus infinity. Widening through a computed F32
NaN has only class evidence in this oracle.

## Focused replay

Run from `draft/build/server` with the repository solver environment.

```sh
cargo test --features unified-conformance --lib -- archived_float guarded_float archived_f16c published_float_rows equivalent_float_rows floating_projection_separates --include-ignored --nocapture
cargo build --features unified-conformance --bin llmlang-server
python3 -B tests/libm_guarded_float_e2e.py target/debug/llmlang-server
```

The ordinary MCP replay constructs the five roots and thirteen providers
in temporary catalogs. Its original-contract control preserves all 18
implementation identities. The original rounders have no behavioral
rules and the three registered hardware providers carry assumptions.
The second catalog strengthens the five provided contracts while retaining
their public contracts. The square-root and narrowing guarantees check
the resulting F16 encoding, widening checks exact finite values, and the
two rounders check adjacent ties with opposite parity. The domain checks
cover all reachable inputs, independently of those selected tie examples.
The checks remain conditional on the recorded primitive premises. Both
catalogs have partial verification status. Neither catalog changes the
shipped package. Inverted feature selection and reversed parity are separate
negative controls. Native Darwin and the whole-catalog matrix are outside
this replay.
