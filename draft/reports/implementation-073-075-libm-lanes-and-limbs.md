# F80 replacement and Linux SIMD lane proofs

This work branches from `05ae084d9a6764e5f36d86221bacd9b8ba24e37a`.
The [historical comparison](implementation-073-075-libm-simd.md)
still covers 131 of 134 rows. It preserves the archived publications.
Two archived F80 bodies require arithmetic on U128, which the active
profile restricts to bit operations. Their caller requires those two
exact unavailable pins. All three refusals still reproduce in the
ordinary changeset test. The replacement has distinct implementation
identities and does not increase historical identity coverage.

## Restoring square root

The generated [ordinary named source](../build/server/tests/libm_f80_limbs.py)
splits the trial root and remainder at bit 32. Each has two U64 limbs.
The normalized input has exponent 0x3fff or 0x4000. Its integer significand
is shifted by four or five bits, respectively. Starting at root 2^67,
each of 67 steps tries the next bit. A spare bit in each subtraction
absorbs the borrow. The result keeps four extra bits and uses the final
remainder in the sticky test. Rounding is nearest, ties to even.

The [proof cut](../src/server/floating_body/limbs.rs) matches every
statement and operand in the lowered program, ignoring diagnostic line
and column positions. Other bodies take the usual evaluator path. The
solver checks these obligations before the verifier accepts the result.

* Execute a symbolic trial with the ordinary checked evaluator. For any
  68-bit partial root, 69-bit remainder and 67-bit trial mask, prove each
  limb equals its projection from the wide recurrence. Prove all checked
  operations on their actual paths. The induction bounds follow from
  ORing only lower bits into the root and masking the remainder.
* Prove OR agrees with addition for disjoint operands. Prove disjointness
  at every step of the wide recurrence. Prove the initial remainder bound,
  compare the actual initial limbs to the recurrence, and check the actual
  rounding expression and its additions. Wide arithmetic exists solely in
  the SMT model.
* Compare the resulting words with IEEE square root under the original
  preconditions. The odd band's four masks partition two significand bits.
  No solver timeout or failed lemma licenses a summary.

The [MCP test](../build/server/tests/unified_libm_f80.py) reuses both
ordinary normalization bodies and repins all four callees. It carries the
original 98 provider rules and six public rules for both aliases. In a
negative control replacing the initial subtrahend with U64::MAX produced
a word-definedness counterexample at 0x3fff8000000000000000. Commit was
refused. The independent native oracle uses integer square root and the
exact remainder, including the entire subnormal leading-bit range. A
halfway square would have fractional part 1/4 and cannot equal the
integer radicand.

The following pins identify the two replacements and their caller. Both
normalization helpers keep the implementation IDs from the 131-row replay.

| Body | Active implementation |
| --- | --- |
| Normalized exponent 0x3fff | `d00916d62dee1cc5fd1a8c2c757e56f113aeb151a0401abce70e7aff9f0b1605` |
| Normalized exponent 0x4000 | `1b2303796d893b78a3f0fad401bab562bf7294fbcbe914d56c7ad5602288e7f2` |
| `sqrt_f80` and `sqrtl` | `2dc8e188e8b3c10a4e00f626dc74197230518c06200a76e8f5db998aacf36408` |

During development the caller timed out on rule
`d4016d3d8f8d62eba6bb11235b61bab2b71657b8548cf677e7328f04f978f515`
under the exponent mask 0x80ff. Dropping earlier conjuncts did not
resolve this timeout. For a dense F80 caller with checked summaries
and a fixed guard, an inconclusive solver result now permits an
exhaustive case split when the two leading stored fraction bits are
both free. Each case retains all assertions and the previously fixed
bits. Only four UNSAT results prove the original query. A counterexample
stops the partition. The family and per-query limits are unchanged.

The final five-function unified run committed
`e763ff98dba51bf187f4d7034ef8d1ad525cf9d31f6435a491894b6659d7dd0e`
with 15 of 15 floating checks VERIFIED and no primitive boundaries. The
first verification reached six checks before the shared deadline. The
second completed on the same revision with validated local receipts.
The requests took 249.17 and 220.46 seconds including preparation. In
the second request the four solver calls immediately after the timed-out
summary took 0.614, 1.278, 0.525 and 0.556 seconds. The earlier attempts
that lacked the partition did not complete the proof.

The harness recomputed the five BodyHashes and implementation identities
and checked the provided contract pins. A fresh daemon reconstructed
the same records from the committed packages and state file alone.
Both exported names passed the independent 12,223-input oracle on the
resulting Linux build. An additional local diagnostic compiled the
arithmetic as checked Rust at optimization levels 0 and 3 and reproduced
the same results. The native test compares the 10 canonical bytes,
including signed zeros, infinities and canonical NaNs. It makes no
claim about x87 status flags or noncanonical encodings.

## Block, splat and shuffle contracts

The [sequence verifier](../src/server/unified_simd/lanes.rs) accepts a
single exact ensures relation for each closed operation. Argument names
and order come from the checked prototype. Canonical replay must recover
the complete typed AST. Each proof is tied to the exact implementation
and rule, including the build-time evidence requirement. The three lane
shapes are 16 U8, eight I16 and four I32. Bytes within a lane are little
endian. The address space in these conditions is a mathematical array
indexed by integers. Exclusive WriteBlock and shared ReadBlock validity
come from the typed calling convention.

| Predicate | Required observation |
| --- | --- |
| `simd_store_lanes(destination, value)` | The write footprint is exactly the 16 destination bytes. Every post-state lane has the corresponding input bits. An arbitrary address outside the block retains its old byte. No destination read is needed. |
| `simd_load_lanes(source)` | Read exactly the 16 source bytes. Result lanes equal the corresponding original bytes. All memory is preserved. |
| `simd_splat_lanes(value)` | Every result lane repeats the input bits. |
| `simd_shuffle_lanes(value, control)` | Lane i selects the input lane given by bits 2i and 2i+1 of control. |
| `simd_shufps_lanes(a, b, control)` | Apply the same selector to a for lanes 0 and 1 and b for lanes 2 and 3. |

The shuffle VCs evaluate the typed shift, mask, index and binding nodes,
check every index bound and compare with independent two-bit selectors.
The memory VCs compare lane-by-lane accesses and the resulting byte array
with a contiguous packed reference. The frame uses an unconstrained probe.
Wrong addresses, a swapped lane, a repeated load byte and an incorrect
access set each produced a satisfiable counterexample in the Rust test.

For dispatch, the server validates the unique local block interface and
signature, reconstructs the exact implementation from its required
contract, target and canonical copy operation, and checks the selected
binding against that pin. The original empty interface remains supported.
A missing load name and a store requirement substituted for a load both
failed. Separate changesets rejected swapped operands, the wrong relation
and a write through the value operand.

The 11 software operations committed as
`e9f9dd0cca97b33c8c66ac0a931bc9e743b25fb2fac5c9fc756db24696282ac3`
with 22 verified checks. With ten additional instruction providers,
`661e64b0725e900492308f84ab6d989ca32df436efdbc202ff5fafd1d35898a8`
had 26 verified checks, including four call refinements. The 15 SIMD
premises leave this package PARTIALLY_VERIFIED. Both this build and the
legacy empty-contract replay passed the 21-export native harness,
including all 65,536 EXTRQ control pairs. The separate Unit store
regression passed file-to-SQLite recovery and both optimization levels,
with 768 cases per build.

## Unified family replay

The [refreshed approval packet](implementation-073-075-libm-lane-evidence.json)
records version
`4bcf3312d83a4baf393487441c1f750dce2ca888c0b612950e791deb1ddc4714`.
The 131-row family reached 171 verified floating checks in the first
request. At the same revision the verifier reused validated receipts and
completed all 365 floating checks plus 26 lane checks. All four block
call edges pin the new requirements. The 11 strengthened lane providers
have new identities. The other 120 implementations, the guarded floating
records and all 21 premise records matched the earlier packet exactly.
The primitive runtime digest remains
`sha256:6df81729ac7f3d2b062b95cbb34263cfc0ecb3a9944a3dc8f938c3bbbf08f536`.
No rows were left in the separate list without behavioral obligations.
Ten instruction providers are instead listed at the assumption boundary.
The family status is PARTIALLY_VERIFIED. The five-function F80 exercise
uses a separate temporary package and is excluded from these counts.

A fresh daemon received just the committed packages and state file. All
131 records matched after recovery. Building Linux x86-64 produced 151
exports. The guarded floating, FP8 and 21-export SIMD oracles passed.
F16C was present on this host. This run covers the Linux libm family
only. It does not replace the integrated platform matrix.

## Hardware approval boundary

[ADR-040](../adr/040-native-primitive-contracts.md) requires a matching
outcome model to discharge a proof through a primitive. The register
assembly and CPU-feature boundaries carry no approved lane result model.
That blocks a whole-function arithmetic or dispatch guarantee for the
five add operations, multiply, byte shuffle, horizontal binary64 addition,
EXTRQ and CRC32C. The proved block calls cover their own effects only.
[ADR-051](../adr/051-verify-sse-intrinsics.md) also requires path-specific
instruction semantics, capability and execution-state guards and downstream
validation before making executable equivalence claims. The native tests
supply observations only. The six existing F16C assumptions and the prior
NaN observability scope remain unchanged. All 21 external premises still
require approval for the actual integrated runtime.

## Reproduction

From `draft/build/server` on Linux x86-64 with Z3 4.13.3, run

```sh
cargo build --offline --features unified-conformance --bin llmlang-server
cargo test --offline --features unified-conformance --lib -- unified_simd f80_quarters
python3 -B tests/unified_simd_store_e2e.py target/debug/llmlang-server
python3 -B tests/unified_libm_lanes.py target/debug/llmlang-server
python3 -B tests/unified_libm_simd.py target/debug/llmlang-server --lanes
python3 -B tests/unified_libm_simd.py target/debug/llmlang-server
python3 -B tests/unified_libm_f80.py target/debug/llmlang-server
python3 -B tests/unified_libm_families_e2e.py target/debug/llmlang-server /tmp/libm-lanes.json --lanes
```
