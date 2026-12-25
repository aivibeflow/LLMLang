# Guarded libm operations in the two float readers

This follows the [historical refusal review](implementation-073-075-libm-rounder-review.md)
at checkpoint `a9e000298c9b1640b41c2e70b624f49e75a8ddd0`. The five
original libm functions retain their stored source, contracts and target
columns. The old reader at that checkpoint could not lower them. The
current comparison uses both updated readers and rechecks the original
and printed source against the same resolved calls. The five BodyHashes
in the [comparison snapshot](../build/server/tests/fixtures/package_equivalence_snapshot.json)
measure canonical equality. They confer no admission on a unified package.
The unified profile now admits the ordinary named F16, F32 and F64
subset, both FP8 formats and F80 through an independent source reader.
Historical empty contracts still fail admission for the guarded operations.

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
python3 -B tests/libm_f16c_detector.py
python3 -B tests/libm_guarded_float_e2e.py target/debug/llmlang-server
python3 -B tests/unified_guarded_float_e2e.py target/debug/llmlang-server /tmp/guarded-evidence.json
python3 -B tests/unified_archived_body_boundaries_e2e.py target/debug/llmlang-server
```

The legacy MCP replay constructs the five roots and thirteen providers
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

## Unified MCP replay

The [unified test](../build/server/tests/unified_guarded_float_e2e.py)
creates an empty unified libm package in a temporary file store. It
retains every existing helper rule and every guarantee from the active
legacy replay. It converts local references
to direct calls to previously staged portable implementations with
their exact provided contracts. The test resolves the archived sqrt
fallback by its original pin before substituting the new unified pin.
The production reader accepts exact direct calls in this subset.
It does not interpret arbitrary qualified names as resolved providers.

The [named reader](../src/library/named_function_text/floating.rs)
reconstructs the typed AST from canonical text and typed reference
records. The [server](../src/server/unified_float.rs) resolves each
callee from the package and compares the independent proof projection
with that AST. Native emission rechecks this equality before passing
the text to the existing floating lowerer. Compilation of any emitted
guarded body requires a verified body check for the same implementation
and provided contract. The HTTP blocking workers reserve 16 MiB of
stack for recursive checking of nested expressions. Default debug
workers previously overflowed on the portable providers.

The earlier 52-check replay at `2d19a27a` left four software
helpers without guarantees. The focused replay now requires a verified
body check on each of the 18 implementations and an empty list of
functions without behavioral obligations. Both absolute-value helpers
specify the bit encoding after sign removal, and both truncation helpers
specify exact result bits for rounding toward zero.

[ADR-043](../adr/043-versioned-binary-floating-point-formats.md)
specifies signed-zero preservation and pass-through of nonfinite input
bits for integral rounding. The contract reader uses SMT floating-point
round-to-integral on finite inputs and the original encoding otherwise.
The result inherits the input's observability. This operation is a
postcondition on the ordinary implementation. It does not replace
the source arithmetic, guarded integer conversions or low-bit tests.

For each rounder the test retains the original adjacent tie checks.
Additional implications assert equality of all result bits with
nearest-even rounding. For format bias B and fraction width P, encoded exponents
below B−1, each exponent from B−1 through B+P−1, and exponents at least
B+P exhaust the possible encodings. The masks omit the sign and fraction,
so each case includes both signs and every fraction. This gives 26
binary32 and 55 binary64 obligations. The unsplit binary64 proof reached
the solver deadline. No premise restricting the inputs was added.

Z3 4.13.3 verified all 69 floating checks. The focused version is
`8de805d2b0e7add439af9cf8653389fd0ed20c2a9497c186ab37eab7c48247e6`.
The test recomputes all body and implementation hashes and compares
the complete function records before and after restart. It refuses
portable, Linux AArch64 and macOS x86-64 hardware selections, changed
contract pins, reversed parity and inverted feature selection.
Widening still has only a finite exactness postcondition.

## Hardware review requested

The [evidence packet](implementation-073-075-libm-guarded-evidence.json)
maps immutable source pins to the new implementation hashes. It records
the five canonical sources, body hashes, provided contracts, language
version, target and six primitive contract hashes with their exact
runtime digest. Reproduce it with the focused command above. An integrated
build that changes any file hashed by `primitive_contracts::resolve`
requires refreshed runtime evidence. No declaration of approval is made.

The decision for each hardware provider is whether to accept both
recorded premises for that exact target and runtime under
[ADR-049](../adr/049-simd-through-builtin.md) and the test requirements
of [ADR-051](../adr/051-verify-sse-intrinsics.md).

| Boundary | Evidence and remaining assumption |
| --- | --- |
| Process capability | The verifier requires the same symbolic feature on each reaching path. Trust in the native query requires CPUID F16C, AVX, XSAVE, OSXSAVE, and XCR0 XMM/YMM state before any optional operation. |
| Widening | The guarded path excludes NaNs and subnormals. The low-lane VCVTPH2PS result must equal exact binary32 widening on this domain. |
| Narrowing | The guarded path excludes NaNs. VCVTPS2PH immediate zero must deliver the low half rounded to nearest even. |
| Square root | The guarded path excludes negative nonzero inputs and NaNs. The low lane must implement VCVTPH2PS, SQRTSS and nearest-even VCVTPS2PH in order. |
| Floating environment | Narrowing and square root save MXCSR, load 0x1f80 and restore the saved word. The emitted instruction sequence and register constraints must preserve that behavior. |

The [detector model](../build/server/tests/libm_f16c_detector.py)
compiles the shipped detector and cache with only the CPUID and XGETBV
imports replaced. The 128 cases cross leaf availability, independent
XSAVE, OSXSAVE, AVX and F16C bits and both XCR0 state bits. They also
assert the absence of unsupported queries and check that cached reads
do not repeat detection. All 128 simulated cases passed. The model does
not execute CPUID or XGETBV and makes no claim that a particular host
or OS actually reported any simulated combination.

Each hardware root has one capability and one assembly assumption.
The two rounders have neither. These six assumptions keep the focused
package partially verified. Verified software domains include both
outcomes of the feature test. Execution on the available F16C host
and the archived comparison's forced fallback do not certify hardware
correspondence or missing-OS-state behavior on actual hardware.

The recovered Linux x86-64 library is linked into a separate Rust
harness. It checks sqrt and widening on every binary16 encoding, tests
narrowing at and around adjacent finite half midpoints of both signs,
and compares the two rounders with Rust on finite half values, 65,536
consecutive ties and signed-range boundary samples. Widened NaNs
are compared by class. These observations supplement the symbolic
domain checks. They cannot establish the ISA premises.

## Family replay and exclusions at the 111-function checkpoint

The [subsequent SIMD replay](implementation-073-075-libm-simd.md) supersedes
the exclusions and runtime digest in this historical checkpoint. Its
family command now includes the SIMD operations and both independent
F80 normalizers.

The [family test](../build/server/tests/unified_libm_families_e2e.py)
derives the inventory from bindings, interface aliases and local edges.
The shipped libm contains 134 implementation records. Three existing Unit
SIMD stores account for the difference between that number and the 131
remaining records. Each run rebuilds a fresh temporary package. The
`--skip-wide-sqrt` option removes the F32 and F64 roots and the four
private F64 dependencies for a separate check. In both modes, the test
rechecks every body and implementation identity, restarts the server,
compares complete function records and links the recovered Linux build.
The native FP8 oracle decodes both formats as exact rational numbers,
applies each of four integer rounding directions and compares the result
bits on all 256 encodings per format.

The broad replay with the original guarantees on the additional rows
has 38 functions without behavioral obligations. The `--extended` option
adds provided rules for the 35 floating functions among them. All public
requirements are retained. Those rules cover sign removal, sign copying,
classification, integral rounding and F32 conversions. No result bits
are required for computed NaNs on widening to F32. The E5M2 integral
predicate widens exactly to binary64 before SMT rounding because Z3
4.13.3 reported an invalid sign extension on the direct five-exponent,
three-significand sort. Every finite E5M2 magnitude of at least four
is already integral, and the integers produced below four are exactly
representable. The postcondition preserves nonfinite input bits.

The verifier shares a time budget across floating jobs. For a deadline
result the family test retries the identical workspace only while the
verified count advances. The verifier validates its receipts and reruns
the hardware-dependent checks. Publication requires a successful report
with every floating check verified. No timeout is counted as a proof.

| Remaining family | Rows | Disposition |
| --- | ---: | --- |
| Vector results | 16 | The unified signature gate refuses these Vector returns. |
| EXTRQ and CRC32C | 2 | Scalar parsing refuses the operator and mutable local respectively. |
| Restoring F80 square root | 5 | Two U128 arithmetic helpers are outside the word-only subset. The caller lacks its exact providers. The other two private normalization helpers pass isolated authoring but are omitted with the unavailable root. |

The refusal checks submit the archived signatures, source, target and
provided contract. No comparison-only helper or manually admitted row is
used in the active package.

### Reproduction on the isolated branch

Run these additional targeted commands from `draft/build/server`.

```sh
python3 -B tests/unified_libm_families_e2e.py target/debug/llmlang-server /tmp/libm-small.json --extended --skip-wide-sqrt
python3 -B tests/unified_libm_families_e2e.py target/debug/llmlang-server /tmp/libm-extended.json --extended
```

The 105-implementation extended replay verified 346 checks and published
`84b68436137721caff57645dd61d678aafa1895fc0f577d7271d970d7bee666d`.
It recovered 129 exports. The native harness passed all 2,048 FP8
comparisons, every binary16 input, narrowing midpoint checks and the
binary32 and binary64 rounding controls. Only the three Unit stores
have no behavioral obligations. The six assumptions are identical to
the focused evidence packet.

The control with 111 implementations and the existing contracts on
the additional rows verified 262 checks and committed
`7d91b1179428daa5c3b3360a81ba8826d72096ad9b3f0102a1c585693bbca72b`.
Its restart exceeded the HTTP test helper's ten-second startup allowance.
The helper now accepts an optional readiness timeout, with the default
unchanged. Only the family recovery test requests 120 seconds.
This changes no verification or solver limit.

### Extended publication

The [family evidence](implementation-073-075-libm-family-evidence.json)
records unified version
`835c030f33b9e61f955d53fbbebbc5e2794c3ad914e2ea2ccd6b102926372849`.
The run retained all 18 implementation pins and all six external
premise hashes from the focused version. The initial verification
deadline left 341 verified checks. The next request on the same
revision produced 363 verified floating checks, including body checks
on all 108 floating implementations. Commit succeeded. The recovered
package has 111 functions, 137 target bindings and 133 exports. The
Linux x86-64 build passed both the guarded numeric harness and the
independent FP8 oracle.

This covers 108 of the 131 remaining implementations plus the three
existing SIMD stores. Its status is `PARTIALLY_VERIFIED`. The external
assumptions apply to F16C capability detection and instruction
correspondence in each of the three hardware providers. The separate
list of functions without behavioral obligations contains exactly
`simd_store_u8x16`, `simd_store_i16x8` and `simd_store_i32x4`.
No proof for a store, for an excluded implementation or for an
unobservable computed NaN payload is implied by the floating checks.
These temporary unified publications leave all historical packages
unchanged.

For an additional recovery check, a separate temporary store received
only the committed `packages` directory and `state.pb`. It received no
proof-cache directory, artifact or endpoint. The server reopened those
records, and the harness recomputed all 111 body and implementation
identities, compared the five guarded sources with the packet and built
all 133 exports. Both numeric harnesses passed again. This exercised
the build's required proofs. The full cold matrix remains deferred.

### Combined Linux, machine-word and framing replay

At `e1a9b791e91ecc3a7649b7e5d5e01100de1b57d5`, the focused and extended
commands above produced [18-function](implementation-073-075-libm-guarded-e1a9b791.json)
and [111-function](implementation-073-075-libm-family-e1a9b791.json)
packets on Linux x86-64. The two package versions, all implementation
pins, named sources, guarded BodyHashes and provided contracts matched
the packets at `174293fa5ccc3da0898676d18b818efb1ece0e0c`.
The focused run verified 69 checks. The extended run reached its first
deadline with 347 checks verified. A second request on the same revision
verified all 363. Both packages recovered and passed the native harness.
The extended build exposed 133 exports and passed the FP8 oracle. The
inverted feature guard and both reversed parity controls were rejected.

Both results remain `PARTIALLY_VERIFIED`. The three Unit stores still
have no behavioral obligations. All six F16C premises remain assumed,
and their identities changed. Of the 16 runtime sources in
[primitive contracts](../src/server/primitive_contracts.rs), only
`native.rs` changed between these checkpoints. An independent Python
replay hashed the compact UTF-8 JSON array of the runtime domain and
those ordered source strings at each revision. The digest changed from
`b42b3bbaac4b066f4c2cb887177377a8e039eaf9ef1996e56ae2f8d9a9cb291b`
to `451316949c8b353a79e2546c29cdceed2ebc5c3ae8d14654e53c6a617cc74ba8`.
Recomputing each boundary from its schema, target, implementation, runtime
digest, language version, component registry digest and correspondence
entry reproduced the six new hashes in both packets. Each guarded job
cites its own new premises. Earlier runtime evidence cannot authorize
these bindings.
