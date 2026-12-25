# Linux x86-64 libm instruction review

**Pending.** The [packet](implementation-073-075-libm-instruction-review.json)
contains 21 ASSUMED boundaries for 13 implementations. Ten SIMD providers
have ten register boundaries and five feature queries. Three F16C providers
each have one of each. Both focused MCP verdicts remain PARTIALLY_VERIFIED.
No approval, runtime registration or production contract change is implied.

The packet keys providers by implementation hash. Each entry includes named
source, BodyHash, exact primitive records and requested result. The context
pins the language registry, target and runtime source bytes. The driver
recomputes primitive identities and compares the complete fresh boundary
records to the [family snapshot](implementation-073-075-libm-lane-evidence.json).
An integrated runtime change requires fresh evidence and review. The focused
runs checked 26 lane and 69 floating obligations. The previous 391 family
checks, 131/134 historical coverage, three refused U128 bodies and separate
[F80 replacements](implementation-073-075-libm-lanes-and-limbs.md) are unchanged.

## Conditional argument

The [driver](../build/server/tests/libm_instruction_review.py) inspects
the stored semantic bodies after unified verification, commit and build.
The [symbolic evaluator](../build/server/tests/libm_instruction_model.py)
executes this closed subset on arbitrary input bits. For each reported
capability value it checks guard and template order, private write targets
and the exact block trace. It checks bounds, definedness and loop measures
independently of register results. Every instruction creates fresh result
variables. The proposed instruction equations constrain these variables
only for the conditional result check. Removing those equations admits
wrong outputs on all eleven register paths.

Lanes are numbered from the least significant bits. Proposed normal-return
observations for the two-operand forms are as follows.

| Form | Required capability | Observed result and alternate path |
| --- | --- | --- |
| PADDB, PADDW, PADDD | SSE2 | Corresponding lane sums modulo 2^8, 2^16, 2^32 over 128 bits |
| PADDUSB, PADDSW | SSE2 | 16 unsigned byte sums clipped to [0,255] or 8 signed word sums clipped to [-32768,32767] |
| PMULLD | SSE4.1 | Low 32 bits of each of four products. Software sign-extends to I64, multiplies and truncates. Both extensions and the signed product bound are checked. |
| PSHUFB | SSSE3 | Each selector with bit 7 set gives zero. Otherwise the low nibble indexes the original 16 bytes. Software updates only its selector copy. |
| CRC32 r32,r32 | SSE4.2 | Start with accumulator XOR word and take 32 reflected CRC32C steps with polynomial 0x82f63b78 and no complements. Software iterates these steps. |
| EXTRQ xmm,xmm | SSE4a | Low U64 field zero-extended. Start and requested count use low six bits. Count zero means 64 before clipping to remaining bits. Software shifts and masks. |
| HADDPD | SSE3 | Low binary64 sum of the two adjacent lanes in a, high sum of those in b. The alternate SSE2 path pairs low and high halves separately with UNPCKLPD and UNPCKHPD then uses ADDPD. |

For CRC the one-step invariant relates the folded state to the serial
accumulator XOR the unconsumed word. After 32 low-bit-first steps the
unconsumed word is zero. For EXTRQ the control holds start in bits 13..8,
clipped width modulo 64 in bits 5..0 and zeros elsewhere. Start plus decoded
width never exceeds 64. The upper result is unobserved.

For both horizontal paths the routing proof uses an abstract binary64 sum.
The separate IEEE lemma requires exact nearest-even bits for non-NaNs and
allows any NaN encoding for a NaN sum. The source maps every NaN to
0x7ff8000000000000. Thus even the SSE3-absent path needs an ISA premise.
Four other absent-feature results are proved in the software model given
branch selection. Multiply and shuffle use the verified block providers
listed in the packet, with two local stores and one local load each.
The other paths have no block calls.

## Required environment and effects

* Require Linux x86-64 with SSE2 and OS-preserved XMM state. The model
  checks the ready cache byte against independent CPUID bits including
  missing leaves. Basic leaf 1 ECX bits 0, 9, 19 and 20 select SSE3, SSSE3,
  SSE4.1 and SSE4.2. Extended leaf 0x80000001 ECX bit 6 selects SSE4a.
  F16C requires basic leaf 1 ECX bits 26 through 29 and XCR0 bits 1 and 2.
* The cache equations are a transcription. CPUID access and accuracy,
  legality of guarded XGETBV, stable features across threads and migration,
  correct acquire/release publication and completion of initialization
  remain external. The private atomic cache may change. There is no proof
  of progress under reentry or of machine-code guard placement.
* Require normal return without faults, no caller memory writes, correct
  register allocation and preservation of EFLAGS by the instruction forms.
  ABI scratch, private locals and the cache are outside the returned value.
  For HADDPD, ADDPD, F16C narrowing and the half square-root sequence
  require private MXCSR save, 0x1f80 during arithmetic and restoration on
  return. This masks exceptions and uses nearest-even with gradual
  underflow. Exclude timing, asynchronous observation and inactive upper
  lanes. The frame checks on the AST cannot establish machine effects.
* The [guarded floating scope](implementation-073-075-libm-guarded-float.md)
  applies unchanged. Require exact low-lane VCVTPH2PS for non-NaN,
  non-subnormal half inputs with cleared upper inputs, VCVTPS2PH immediate
  zero for non-NaN narrowing, and exact widening, SQRTSS and nearest-even
  narrowing for ordered nonnegative half inputs including negative zero.
  Computed NaN payloads are outside that guarantee.

[ADR-040](../adr/040-native-primitive-contracts.md) requires a registered
outcome model for production discharge through the raw boundaries. The ten
SIMD providers still lack such behavioral contracts. These review queries
are separate from MCP proof receipts. [ADR-051](../adr/051-verify-sse-intrinsics.md)
reserves direct raw references for builtin. Replaying existing direct libm
forms does not authorize their general use. Outstanding work includes
builtin routing, independent ISA and ABI review, compiler and linked-code
validation, feature-masked execution and approval of each exact premise.
Native observations on this host cannot establish those claims.

## Reproduction and controls

From draft/build/server on Linux x86-64 with Z3 and z3-solver 4.13.3 run

```sh
cargo build --offline --features unified-conformance --bin llmlang-server
out=$(mktemp -d)
python3 -B tests/unified_guarded_float_e2e.py target/debug/llmlang-server "$out/half.json"
python3 -B tests/libm_instruction_review.py target/debug/llmlang-server "$out/half.json" "$out/review.json" --queries "$out/queries"
cmp "$out/review.json" ../../reports/implementation-073-075-libm-instruction-review.json
python3 -B tests/replay_libm_instruction_review.py "$out/queries"
```

Two review runs matched byte for byte. The native harness exercised 21 SIMD
exports including 65,536 EXTRQ control pairs. The CLI replay matched 76
outcomes across 75 distinct SMT-LIB digests.

* 31 UNSAT checks cover 15 results, seven domain checks, six detector
  equations and three shared lemmas.
* 45 SAT controls cover eleven satisfiable premise sets, eleven omitted
  ISA counterexamples, both detector outcomes and a wrong-feature example
  for each of six features, and five source mutants. The mutants change
  the polynomial, selector bit, control shift, canonical NaN or add operand.
* Nine additional refusals cover runtime, target, approval status,
  implementation, primitive digest, stale body, wrong feature, unknown
  load proof and substituted block binding.
