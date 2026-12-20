# Guarded signed conversion in the archived binary32 and binary64 rounders

This candidate design addresses the two remaining `round_ties_even`
source refusals. It preserves the language's existing source artifacts
and makes no active admission. The three F16C source refusals have a
separate existing native comparison and separate typed assembly work.

## Verified diagnostic boundary

The archived rounder body parses in each case. Both float readers reject
the lowercase cast target `i32` or `i64` at 4:59. Changing just that
spelling in a disposable control causes both readers to lower the same
IR. The typed canonical projection then returns
`word cast requires an integer word operand`. Its `WordCast` is an
integer-to-integer node. The comparison and floating signed arithmetic
elsewhere in these bodies have existing encodings. Changing spelling,
removing the cast, substituting a bitcast, or calling a general
round-to-even intrinsic cannot establish equivalence of the original
body.

The three F16C bodies first fail at the quoted feature literal at 2:21.
Replacing the feature literal alone reaches the quoted assembly literal
at 9:26 for square root and widening, and at 6:26 for narrowing. The
existing F16C replay separately checks emitted assembly and its pinned
runtime closure. [Source refusal tests](../src/server/libm_archive_refusals.rs) ·
[F16C native comparison](../src/server/libm_f16c_archive.rs)

## Typed F16C hardware leaf comparison

The [hardware leaf checker](../src/server/libm_f16c_typed_leaf.rs) compares
the selected feature query and hardware leaf for the three archived
F16C operations. The existing [archive and native checks](../src/server/libm_f16c_archive.rs)
still bind the full branch conditions, fallback paths, providers, and
exact runtime. The authored path reads the typed input and output from
the archived signature and the feature, ordered branch, literal
template, and original value binding from the source. The emitted path
reads the Rust signature, exact runtime query, instruction sequence,
and rounding immediate. Narrowing and square root also require saving
and restoring MXCSR and activating the fixed nearest-even environment.

```mermaid
flowchart LR
  A[Archived source and typed signature] --> S[Authored hardware leaf]
  N[Emitted Rust and scoped runtime] --> E[Emitted hardware leaf]
  S --> C[Compare feature, guards, types and operation]
  E --> C
  C --> G[Canonical assembly node and both readers remain open]
```

The comparison covers F16 to F32 widening, F32 to F16 nearest-even
narrowing, and F16 square root with an intermediate F32 result.
The existing full-body checks retain the portable paths for NaNs,
zeros and subnormals as appropriate to each operation. Their checks
also preserve the Linux x86-64 feature-state requirements.
The focused test used the real loaded libm archive and retained emitted
Rust. All three typed leaves matched. Fifteen controls changed an
operand width, authored operand, source or emitted feature, or
emitted instruction or immediate. The full native observation matrix
was outside that focused run. Run
`archived_f16c_preserves_exact_paths_and_binary16_observations`
in the server library test suite to replay the integrated check.
The integrated Linux x86-64 test passed at O0 and O3 with both the
ordinary feature query and the forced portable fallback. Each build
compares 65,536 square roots, 65,536 widening results and 190,484
narrowing results. It also checks the floating-point environment after
the selected narrowing, widening and square-root calls.

The canonical AST can already represent the literal `cpu_supports`
query. Both float readers still need to lower its quoted form.
A canonical F16C node needs a closed operation kind and one typed
operand, with the feature and input-class premises checked on the
reaching branch. Its semantics need to specify the selected low lane,
the intermediate F32 square root and the rounding and floating-point
environment effects. The comparison helper adds no such node or
BodyHash and leaves the source refusal classification unchanged.

## Candidate typed operation and proof

Use a distinct exact signed conversion node with source format, target
signed width and operand. Admit just binary32-to-I32 and binary64-to-I64
first if the deciding profile adopts that scope. The candidate semantic
domain consists of finite, integral inputs in the selected signed range.
The output is the exact signed integer represented by that value.
Unproved domain membership must fail at entry to the scoped comparison
or future verifier. No definition for broader saturating or trapping
conversions is adopted here. The historical Rust `as i32/i64` yields
the desired exact result on this proved domain. Its behavior elsewhere
does not justify widening the closed conversion proof.

Derive and check the obligation over the typed guard, exact same operand
binding and the original call chain.

1. Short-circuit evaluation of
   `distance > 0.5 || (distance == 0.5 && (integral as iN & 1) != 0)`
   reaches the conversion only if the outer left condition was false and
   `distance == 0.5` holds. Bind the condition and conversion to the same
   immutable `integral` binding returned by the selected truncation call.
2. Use the original `trunc`, `abs`, `to_bits` and `from_bits` exact
   bodies and selected contracts. Establish finite `value` on the tie
   edge. On infinities, subtracting the unchanged truncation gives NaN.
   NaN inputs likewise yield false ordered/equality tests in this guard.
3. With (p=23) for binary32 and (p=52) for binary64, a finite number
   at magnitude at least (2^p) is integral in that format. Checked
   truncation returns it unchanged, making the distance zero. Thus the
   tie edge gives (|value| < 2^p). The truncation body clears the finite
   fractional bits or produces signed zero, so its result is integral
   and (|integral| < 2^p). This is safely inside the corresponding I32
   or I64 range, with no dependence on rounding a signed maximum to float.
4. Check the same binding, exact operation, operand width, short-circuit
   position and closure in the native artifact. Preserve the word parity
   test and operation order. The source/typed evidence and independent
   query identity need to agree, with provider closure and float profile
   bound separately from BodyHash.
5. Treat the independent raw-bit rounding oracle as finite corroboration.
   It does not check the proposal's VCG soundness. The result class,
   signed zero and observed payloads remain separate from platform FP
   exception behavior.

```mermaid
flowchart LR
  S["Exact input and trunc provider"] --> T["Integral local"]
  S --> G["Exact abs/subtraction and 0.5 guard"]
  T --> G
  G --> P["Same local is finite and strictly within signed range"]
  P --> C["Exact typed signed conversion"]
  C --> W["Original parity and sign decisions"]
```

Use mutations for a changed width or signedness, conversion before the
tie check, reordered short-circuit operands, direct conversion of
`value`, a guard on another local, stale truncation/abs/bit conversions,
and a changed result sign/parity arm. Boundary controls should include
halfway values and adjacent bit patterns, both zeros, subnormals,
infinities, both NaN signs and payload samples, numbers near (2^{23})
and (2^{52}), and signed-integer boundaries which must skip the cast
in this source.

## First normal emitted comparison

Start with F32 `cd26e1cc…` and its ordinary archive loader. The rooted
closure has five implementations and seven original call obligations:
the rounder, `trunc_f32`/`truncf` `6e0e8ec9…`, `abs_f32`
`8784cfa6…`, `to_bits_f32` `b24a4e4c…` and `from_bits_f32`
`3e1c114f…`. No stored call edge targets this F32 rounder. The parallel
F64 closure has five implementations and seven rooted rows, plus three
archived incoming contexts from `09142780…`, `4a004859…`, and
`41002c66…`. Its root is `723a019c…`; truncation is `070e8920…`,
abs is `766263b3…`, and bit conversion is `74a32d52…` / `88768cbf…`.

Follow the existing `libm_f16c_archive::lower` pattern for the target
and dependency closure. Check the complete actually emitted Rust root
and providers and their resolved edges before invoking the existing
independent bit oracle at O0/O3. Preserve the independent
whole-source fixture as its own functional evidence. Only an exact
canonical node plus two independent complete encoders can supply
matching BodyHashes. Until then, do not reclassify these inventory rows.

## Observed whole-source behavior

The source fixture extracts the archived rounders and their exact helper
bodies and compatibility edges. Explicit Rust `to_bits` and `from_bits`
substitutions provide the archive's bit conversions in the test fixture.
Rust 1.85.1 builds that source at O0 and O3 with overflow checks enabled.
At each level the independent raw-bit reference checks 7,438 binary32
values, 29,290 binary64 values and six reversed-parity negative controls.
The fixture generates the exact corpus. It covers finite values, signed
zeros, subnormals, halfway neighbors, infinities and sampled NaN payloads.
The observed result is functional output of the reconstructed source.
Normal package emission and canonical body identity remain open.
[Fixture and oracle](../build/server/tests/fixtures/libm_archive_round_oracle.rs)

```sh
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml \
  --lib archived_float_refusals -- --nocapture
```

## Checked tie-branch conversion domain

The [archive branch check](../src/server/libm_round_tie_branch.rs) reopens
the F32 and F64 bodies and their exact portable signatures, compatibility
edges, and selected truncation, absolute value and bitcast providers. It
matches the complete short-circuit expression and the immutable source of
the signed conversion. Under IEEE value semantics on the returning local
operations, the exponent partition excludes nonfinite input and the large
finite inputs whose distance is zero. The remaining exponents yield a
truncated integer with magnitude below `2^23` for F32 or `2^52` for F64.
The signed conversion is therefore value-preserving whenever evaluation
reaches it on these exact archived branches.

The checks reject 32 source, provider or compatibility mutations and
compare 48 boundary observations. The source match and exponent argument
support the branch-local range. The finite observations cover selected
edge cases independently. Canonical conversion encoding and ordinary
native correspondence remain open.
