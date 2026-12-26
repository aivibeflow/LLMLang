# Named Linux SIMD replay and F80 scope

This extends the [guarded floating replay](implementation-073-075-libm-guarded-float.md)
at `174293fa5ccc3da0898676d18b818efb1ece0e0c`. The active package is a
temporary unified MCP publication. The historical libm files retain their
original bytes, target columns, source spellings and implementation IDs.

## Scope of the parser and native lowering

[ADR-049](../adr/049-simd-through-builtin.md) and the
[closed SIMD AST](../adr/implementation-073-075-ast.md) specify the three
128-bit lane shapes. The named reader accepts the closed operations below.
It compares complete token sequences after parameter substitution. It
preserves the feature test, register operands, control masks, branches,
lane order, casts and block effects. Arbitrary loops, new templates or
different fallback programs are outside this grammar. The AST still uses
ordinary typed expressions, statements and lexical slots. Reopening a
record reconstructs and validates that AST from canonical named text.

| Operation | New implementations | Hardware condition |
| --- | ---: | --- |
| Three splats, three shared block loads, two immediate shuffles | 8 | Linux x86-64 SIMD profile |
| Wrapping byte, signed word and signed dword add, saturating byte and signed word add | 5 | SSE2 baseline |
| Byte shuffle and low dword multiply | 2 | SSSE3 and SSE4.1 respectively, with scalar paths |
| Horizontal binary64 addition over dword bits | 1 | SSE3 or SSE2 unpack and add |
| EXTRQ and CRC32C | 2 | SSE4a and SSE4.2 respectively, with scalar paths |

Byte shuffle and multiplication require a matching whole-block store and
load. For each dispatch the server reconstructs both expected identities
from the exact prototype, typed copy operation, contract and platform.
The selected interface bindings must agree with these pins. This is
checked at obligation generation and again during native lowering.
Unbound platform-dependent direct calls remain invalid.

The three existing Unit stores keep their original empty contracts.
The current contract verifier has no predicate for the post-state of an
exclusive WriteBlock in terms of the corresponding Vector lanes. The
existing admission check rejects any nonempty provided contract. A
tautological result check would give no evidence about the destination.
All 21 SIMD functions therefore have empty provided contracts. Eleven
are reported without behavioral obligations. Ten have hardware premises.
The separate SIMD-only workspace reported `ASSUMPTIONS_RECORDED` and
committed version
`309b017ecf56ae88a04b7ba9bcd2a76155e987b86c43c6cc97d53e7dd9124cc4`.

## Hardware review pending

The SIMD additions introduce 15 external premises on Linux x86-64.
Five are detector queries. Ten concern the actual register forms. Review
the runtime digest and each implementation, target and primitive contract
hash in the evidence before granting any approval. The five detector
premises require accurate process capabilities throughout the relevant
execution, including migration. The register forms require the exact
operand classes, widths, destination updates, condition-code effects and
preserved state in ADR-049. In particular, EXTRQ requires cleared
reserved bits and a valid offset plus decoded width. The two binary64
addition paths require saved and restored MXCSR with nearest-even rounding,
gradual underflow and masked exceptions. The program canonicalizes NaN
results after the addition. The six earlier F16C premises retain their
separate CPU and OS-state requirements and their existing NaN scope.
No instruction semantics, compiler correspondence or CPU detection
assumption is approved by an observation or by AST equality.

## Remaining F80 operations

The accepted [word surface](../RFC.md) limits U128 to a bit-only word.
The unified arithmetic gate rejects both private restoring programs at
their U128 arithmetic. Both require shifts, subtraction and successive
trial arithmetic. The archive-only comparison encoding carries old
contract and implementation pins and supplies no production arithmetic
or verification semantics. It must not be installed as a production
body. The existing contracts on the two independent normalizers verified
in a separate workspace with two successful body checks. They stay
private and acquire no invented public interfaces.

| Historical implementation | Outcome |
| --- | --- |
| `46487e6708ebf6fc11a153930c90a8546567a9a46efa7eae58eaed50bdfc85de` | Odd restoring helper refused for U128 arithmetic |
| `e9a75b321f93e7be6230a213eed018d64a3e1cde6fa55a1a32cd720d2eac4a26` | Even restoring helper refused for U128 arithmetic |
| `fa63d5a6d86aa364261c2cc0c272322ffcb0219d0046211f5d234cde1b401e67` | Root lacks exact callees, so both aliases remain unavailable |
| `93f07ee013bb9a986ecb0d22c83588fc4c8264a3c20651b1897717c5d3a370c0` | Independent exponent normalizer |
| `f22e0804575ef5580ba2bb28e6e34dfd9dfb14a404dc6d5c47f72c73242e4504` | Independent significand normalizer |

## Reproduction

From `draft/build/server` with the solver environment active, run

```sh
cargo build --offline --features unified-conformance --bin llmlang-server
cargo test --offline --features unified-conformance --lib -- named_simd_matches_independent_archive_readers archived_extrq archived_crc32c archived_horizontal archived_simd_multiply archived_byte_shuffle emitted_simd_leaves
python3 -Bu tests/unified_libm_simd.py target/debug/llmlang-server
python3 -Bu tests/unified_libm_families_e2e.py target/debug/llmlang-server /tmp/libm-simd.json --extended
```

Ten Rust tests passed. All 21 named SIMD BodyHashes matched the
independent archived source and native projections. The standalone
native harness checked every export, including 65,536 EXTRQ control
pairs, all 256 shuffle control bytes, wrapping and saturation boundaries,
negative products, CRC32C against a bytewise recurrence, and binary64
horizontal addition with signed zero and invalid sums. It also refused
a missing block binding with the original provider still present.
The combined test refuses edited feature guards, instruction shapes,
control shifts, polynomial constants, product lanes, NaN constants
and target scopes. The refused changes leave workspace revision zero.

The original standalone Unit store test exercised all three shapes over
768 cases per build, including file-to-SQLite import and optimized replay.
The archived normalized F80 pair also matched the x87 test at both
optimization levels. Neither result establishes a behavioral contract
or production permission for arithmetic on U128.

## Publication and recovery

The 129-function run, before including the two private normalizers,
committed version
`43e7a81f0ccbdf4c03d510fe073cf3c9bff7bd2b416edf85d8818b5004fd84f5`.
Its first verification exhausted the shared deadline with 345 checks
verified. A second request on the unchanged workspace reached 363 verified
checks and `PARTIALLY_VERIFIED`. The cold store received only `packages`
and `state.pb`. It reconstructed the same records, built all 151 Linux
exports and passed the three native harnesses. A prior run of this same
version committed successfully but its post-commit test incorrectly
expected all 21 SIMD implementations to appear in the list without
behavioral obligations. The verifier separately reports the ten
implementations with hardware premises. The test now checks both sets.

The native lowering change affects the runtime identity because
`primitive_contracts.rs` includes `native.rs`. The active runtime digest is
`sha256:6df81729ac7f3d2b062b95cbb34263cfc0ecb3a9944a3dc8f938c3bbbf08f536`.
All 111 earlier implementation pins stayed unchanged. The six F16C
boundary records changed only in runtime digest and corresponding
primitive contract hash. All 21 current premise hashes require review.
A merged runtime must regenerate its own evidence.

The [rounder measurements](implementation-073-075-libm-round-timing.md)
cover separate cold body checks with warm dependencies. They do not
measure the family publication.

The [131-function evidence](implementation-073-075-libm-simd-evidence.json)
maps each admitted archive ID to its unified implementation, including
both private normalizers. The first request verified 171 checks before
the shared deadline. A retry at the same revision used validated local
receipts, verified all 365 floating checks including 110 body checks and
committed with status `PARTIALLY_VERIFIED`. The 129 earlier function pins
and all 21 external premises matched. The two added private functions
left the 155 bindings and the version hash unchanged. To distinguish
the publications, the SHA-256 of the 131-row `functions.dump` was
`4aae0cea96461474ccd49d9bb8990627f3b3277f34c5375113abb30748328c45`.
The earlier 129-row dump was
`e4621a6af336677fc1114c638e91b72458e8b6c803315289b9648ffea17cf643`.

The harness independently recomputed all body and implementation hashes
and checked all four SIMD compatibility edges. A new daemon received
only the committed packages and state file, without previous proof
receipts or compiled artifacts. All 131 records matched. The Linux
x86-64 build produced 151 exports, with F16C available on this host.
The guarded float, FP8 and SIMD native oracles all passed. This exercise
replayed the build-required proofs. It did not rerun a full platform
matrix or grant approval to any hardware premise.

## Combined runtime replay at 6557af6e

The [combined packet](implementation-073-075-libm-simd-6557af6e.json)
records a fresh extended family run at
`6557af6e90490cec91a7253ab3844a0f729c4a74`. The earlier packet above
and the separate rounder timings retain their original scope.
An initial concurrent run reached 365 verified checks but timed out on
a body during commit. It supplied no publication evidence. The fresh
run verified 170 checks before the deadline, then verified all 365 on
the same revision and committed `PARTIALLY_VERIFIED`. All 131 pins,
the version, the 11 rows without behavioral obligations and the
hardware contract contents matched the previous packet.

Independent recomputation over the 16 ordered runtime sources gave
`sha256:5fc4c86bf6952a14f575138c8543673bf7292728df31952af311ce2d5095db0d`.
The merged changes to `native.rs` and `c_abi.rs` changed all 21 premise
identities. Recomputing each hash from its domain, target, implementation,
runtime digest, language version, registry digest and contract matched
the new packet. All 13 register assembly and eight CPU feature premises
remain `ASSUMED` and require review. The three outstanding functions
remain outside the admitted set. U128 arithmetic remains refused.

Cold recovery reproduced all 131 functions and built 151 Linux x86-64
exports. The guarded float, FP8 and SIMD oracles passed with F16C
available, including the 65,536 EXTRQ control pairs.
