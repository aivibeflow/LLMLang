# ADR-058 — Specify AES-NI, SHA-NI, and PCLMULQDQ contracts and verification

- **Status** — Accepted
- **Accepted** — 2026-12-08
- **Date** — 2026-11-30
- **Scope** — x86-64 AES-NI, Intel SHA Extensions for SHA-1 and SHA-256, PCLMULQDQ, native and fallback implementations, and functional and leakage verification
- **Related decisions** — [Builtin visibility](034-built-in-function-prefix.md) · [Native primitive contracts](040-native-primitive-contracts.md) · [Portable SIMD](049-simd-through-builtin.md) · [Function target scopes](035-platform-specific-bindings.md#function-implementation-scopes) · [SSE and AVX verification](049-simd-through-builtin.md#sse-and-avx-admission) · [Extended SIMD verification](049-simd-through-builtin.md#arm-and-matrix-intrinsics)
- **Design sources** — [Translation validation](../../research/compiler-and-translation/RT-13/RT-13-ALIVE2-VELLVM-COVERAGE-2026-11-24.md) · [Defined behavior and poison](../../research/compiler-and-translation/RT-13/RESEARCH-SCENARIO-96-LLVM-UB-POISON-AND-SEMANTIC-PRESERVATION.md) · [Scoped verification assumptions](../../research/formal-verification/RT-36/RT-36-FORMAL-VERIFICATION-ASSUMPTIONS-AND-TRUST.md)

## Context

AES-NI applies AES round transforms, SHA-NI implements pieces of SHA-1 and SHA-256 compression, and PCLMULQDQ multiplies binary polynomials. They have independent CPU features and distinct byte, word, and bit layouts. A multi-generation executable needs the same operation contracts on native and fallback paths. When callers use secret inputs, value equivalence alone leaves branch, memory-access, and instruction-timing properties to be established independently.

## Decision

### Interfaces and target

Use registered `source_operation` contracts behind typed `builtin` interfaces. Only `builtin` bodies reference raw primitives. Exact package bindings select a contract and implementation, and runtime dispatch chooses an internal path. The initial Linux x86-64 artifact retains its SSE2 baseline and requires the baseline ABI to support and preserve XMM state across execution-context switches. Use initialized byte vectors and typed block borrows across ordinary call boundaries. Reuse existing SPG signatures and evidence records. Register any new concrete block types in a subsequent type-system component version independently of CPU capability.

| Proposed interface | Operands and result | Native candidate |
| --- | --- | --- |
| `aes_enc_round_u8x16` | State and round key, both `Vector<U8,16>`, to `Vector<U8,16>` | `AESENC` |
| `aes_enc_last_u8x16` | Same state and key operands and result | `AESENCLAST` |
| `aes_dec_round_u8x16` | State and equivalent-inverse round key, both `Vector<U8,16>`, to `Vector<U8,16>` | `AESDEC` |
| `aes_dec_last_u8x16` | State and final inverse round key, both `Vector<U8,16>`, to `Vector<U8,16>` | `AESDECLAST` |
| `sha1_compress_block` | `WriteBlock<U32,5>` state and `ReadBlock<U8,64>` block to `Unit` | SHA-1 message schedule, rounds, and state reassembly |
| `sha256_compress_block` | `WriteBlock<U32,8>` state and `ReadBlock<U8,64>` block to `Unit` | SHA-256 message schedule, rounds, and state reassembly |
| `clmul_select_u8x16` | Two `Vector<U8,16>` operands and a `U8` selector to `Vector<U8,16>` | `PCLMULQDQ` with an immediate |

The AES and carry-less multiply interfaces are pure value operations. They preserve caller-visible state under the ordinary ABI. SHA compression reads exactly the initialized state words and the 64 input bytes, and writes only the designated state words. State is exclusively borrowed and disjoint from the shared input block. Scalar alignment suffices for each borrow. These entry points expose AES rounds, one-block hash compression, and an unreduced product. Complete ciphers, hash APIs with padding, and authenticated encryption require contracts for their own operations and compositions. SHA-1 compression is specified for legacy compatibility.

### AES byte layout and round contracts

Byte `4*c + r` denotes AES state cell `(r,c)`. The round key uses the same order. All byte vectors are valid. `SubBytes` substitutes each byte with the FIPS 197 S-box. Its construction takes the multiplicative inverse in the field modulo `x^8 + x^4 + x^3 + x + 1`, maps zero to zero at that step, then XORs the inverse byte with its left rotations by 1, 2, 3, and 4 and with `0x63`. `ShiftRows` rotates row `r` left by `r` bytes. `MixColumns` multiplies each column in that field by the circulant matrix with first row `02 03 01 01` in hexadecimal and each subsequent row rotated one position to the right. The inverse transforms reverse the corresponding maps. [FIPS 197](https://csrc.nist.gov/pubs/fips/197/final)

| Form | Transforms in execution order |
| --- | --- |
| `AESENC` | SubBytes, ShiftRows, MixColumns, XOR the round key |
| `AESENCLAST` | SubBytes, ShiftRows, XOR the round key |
| `AESDEC` | InvShiftRows, InvSubBytes, InvMixColumns, XOR the supplied equivalent-inverse round key |
| `AESDECLAST` | InvShiftRows, InvSubBytes, XOR the supplied round key |

The equivalent-inverse key for an intermediate decryption round is the corresponding encryption round key after InvMixColumns. The ordinary round operation uses the supplied bytes directly. A caller implementing a full inverse cipher must supply the correct key and initial and final key additions. A fallback can implement the byte and column transforms with fixed Boolean or finite-field arithmetic.

### SHA block compression

Both contracts accept arbitrary initialized chaining values in logical algorithm order (`H0` first) and one complete 512-bit input block. Parse each consecutive group of four bytes as a big-endian `U32`. Expand those 16 words using the selected schedule. Initialize working variables from the input state, execute the selected 80 or 64 rounds, then add each final working word to its corresponding original state word modulo 2³² and store it. Padding and hash initialization belong to the caller's higher-level operation. The state words at the interface are numeric `U32` values. The backend proves permutations to and from the SHA-NI instruction lanes. [FIPS 180-4](https://csrc.nist.gov/pubs/fips/180-4/upd1/final)

For SHA-1, set `W[t] = rol1(W[t-3] xor W[t-8] xor W[t-14] xor W[t-16])` for `16 <= t < 80`. The round step maps `(a,b,c,d,e)` to `(rol5(a)+f(b,c,d)+e+K+W[t], a, rol30(b), c, d)`, with modular addition. In successive 20-round groups use choose, parity, majority, and parity with hexadecimal constants `5a827999`, `6ed9eba1`, `8f1bbcdc`, and `ca62c1d6`, respectively. Choose returns `(b & c) xor (~b & d)`, parity XORs all three inputs, and majority XORs their three pairwise ANDs.

For SHA-256, `ror` denotes a 32-bit rotate right and `shr` a logical shift right. Use the following schedule and step with modular additions and `choose` and `majority` as above, applied to the stated source words.

```text
s0(x) = ror7(x) xor ror18(x) xor shr3(x)
s1(x) = ror17(x) xor ror19(x) xor shr10(x)
S0(x) = ror2(x) xor ror13(x) xor ror22(x)
S1(x) = ror6(x) xor ror11(x) xor ror25(x)
W[t]  = s1(W[t-2]) + W[t-7] + s0(W[t-15]) + W[t-16]  for 16 <= t < 64
T1    = h + S1(e) + choose(e,f,g) + K[t] + W[t]
T2    = S0(a) + majority(a,b,c)
(a,b,c,d,e,f,g,h) <- (T1+T2,a,b,c,d+T1,e,f,g)
```

The SHA-256 constants `K[t]` are the first 32 fractional bits of the cube roots of the first 64 primes in increasing order. Use the standard's exact constants. Both fallback paths can implement these schedules and round steps using fixed-width shifts, rotations, and arithmetic with a fixed round count. Native schedules must prove the same recurrence and original-state addition as the fallback.

### Carry-less multiplication and byte order

For each operand, bytes 0–7 form the low 64-bit word and bytes 8–15 the high word, each in little-endian byte order. Selector bit 0 chooses the first operand's low (0) or high (1) word. Bit 4 chooses the second operand's word the same way. Ignore all other bits. For chosen words `a` and `b`, interpret bit `i` as the coefficient of `x^i` over GF(2). The result bit `k` is the XOR of `a[i] & b[j]` for all `0 <= i,j < 64` with `i+j=k`. Serialize result bits 0–127 in increasing byte order. Result bit 127 is zero. The product is unreduced. For example `0x3` times `0x3` is `0x5`.

For literal or proven constant selectors emit one of `0x00`, `0x01`, `0x10`, or `0x11`. For a runtime selector, select each word by a bit mask and use a fixed low/low instruction immediate or an exact fallback. A fixed 64-step fallback XORs masked, shifted copies of one word into the two-word result. Prove that shifts stay defined at the word boundaries. A future GHASH interface must prove its own bit representation conversion and reduction modulo `x^128 + x^7 + x^2 + x + 1`. [SP 800-38D](https://csrc.nist.gov/pubs/sp/800/38/d/final)

### Dispatch and instruction-form inventory

| Legacy XMM family | CPU predicate | Forms to account for |
| --- | --- | --- |
| AES-NI | `CPUID.1:ECX[25]` | `AESENC`, `AESENCLAST`, `AESDEC`, `AESDECLAST`, `AESIMC`, `AESKEYGENASSIST` |
| SHA-NI | `CPUID.7.0:EBX[29]` | `SHA1RNDS4`, `SHA1NEXTE`, `SHA1MSG1`, `SHA1MSG2`, `SHA256RNDS2`, `SHA256MSG1`, `SHA256MSG2` |
| PCLMULQDQ | `CPUID.1:ECX[1]` | `PCLMULQDQ` with its immediate, including register and memory operands |

Check the maximum basic leaf before querying CPUID, and check subleaf availability where applicable. These initial legacy forms use the baseline XMM state guarantee and their own bits. For VEX or EVEX variants, apply the exact per-encoding CPUID and extended state requirements of the chosen instruction and all helpers. In particular, distinguish VEX.128 forms that use AES or PCLMULQDQ plus AVX from wider VAES and VPCLMULQDQ forms with their own CPUID predicates and EVEX vector-length requirements. SHA-512 extensions have their own feature predicate and contracts. An isolated helper uses only instructions for which the calling path establishes all prerequisites. Feature caching must keep its guarantee valid across all executing contexts.

Enumerate exact forms and encodings from the pinned XED inventory and reconcile with the Intel manual. Include legacy, VEX and EVEX entries in the coverage record when relevant and mark later forms awaiting an interface or proof. Record register and memory variants, immediates, implicit inputs such as XMM0 for `SHA256RNDS2`, operand packing and upper-register effects. Prove memory widths, validity, alignment and fault rules before using a memory-source form or fusing a load. Prove `SHA1RNDS4` function selection from the low two immediate bits and cover the ignored bits. For `AESIMC` and `AESKEYGENASSIST` prove the exact lane transforms, byte rotations and immediate use before registering an interface. [Intel Software Developer Manuals](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html) · [Pinned Intel XED encoding and CPUID tables](https://github.com/intelxed/xed/tree/65b44abb914477fa25fbe78f0dcc6abd4d6586f1/datafiles)

### Functional and leakage verification

Apply per-form obligations to caller binding, operand admissibility, native and fallback refinement, defined behavior, memory and state effects, and ABI preservation. Use bit-vector proofs for AES transforms, polynomial coefficients and fixed round groups. Prove schedule invariants, lane permutations, round-group transitions and feed-forward when composing SHA instructions. Check each transition claimed from source to optimized IR to executable. Decode the final linked artifact, including startup, dispatch, fallback, native helpers and LTO clones, and prove the necessary CPU and OS-state facts at each reachable optional instruction. At control-flow joins retain only facts common to all incoming paths.

The initial paths must be suitable for secret operands. Specify a separate leakage contract over the sequence of branch decisions, indirect targets, architectural data addresses and access widths, and loop counts, with public lengths, addresses and features fixed. Treat state, keys, block contents, polynomial inputs, and the runtime selector as secret when proving that property. The functional result and specified destination writes are allowed outputs. Prove equality of the leakage traces for runs that differ only in secrets. For a secret-enabled profile, require checked leakage-trace equality for both native and fallback paths reachable in the final optimized and linked artifact, including dispatch and helper expansions. If one path lacks required evidence, eliminate its reachability and use an independently admissible path satisfying the same public contract. If no such path exists, refuse the provider; never select an unchecked secret-dependent fallback. A secret-indexed AES S-box table violates this observation contract. This is an architectural trace guarantee, not a physical constant-time claim. Physical timing, speculation, caches beyond the stated address model, power and hardware faults require their own observation models and evidence. Instruction latency assumptions must identify the relevant processors and encodings when used in a timing claim.

```mermaid
flowchart LR
    C["Exact contract and binding"] --> P["Native path and fallback"]
    P --> F["Value, memory and state refinement"]
    P --> T["Leakage trace equivalence"]
    P --> G["Linked feature and state proof"]
    F --> R["Report by claim and artifact"]
    T --> R
    G --> R
```

Bind each claim to its operation, contract and provider digests, decoded forms, path, target and baseline, feature and OS-state predicates, observation model, validator and ISA model revisions, and artifact digest. Invalidate checks when their inputs change. Test observations and structural disassembly have their actual scope. Keep native conformance and hardware timing premises `ASSUMED` where no checked correspondence discharges them. A mandatory unsupported proof blocks publication under existing policy.

## Acceptance

1. Reconcile the complete legacy form inventory against the ISA and decoder. Record the contract and native and fallback paths for each admitted form. Report unresolved forms and claims.
2. Compare against independent references and known-answer vectors. Check FIPS 197 byte layout and round composition for AES-128, AES-192 and AES-256, including transformed inverse keys and distinct last rounds. For both hash compressors test arbitrary chaining states as well as standard initial states, byte-asymmetric input blocks, all SHA-1 round functions, SHA-256 implicit operands and feed-forward. Compose padded blocks in the test harness to check standard digests.
3. Check PCLMULQDQ for all 256 selectors, with visibly different low and high halves, single-bit operands at offsets 0 and 63, zero, and independent polynomial products. Include negative controls for transposed AES layout, byte-swapped SHA words, missing feed-forward, and mistaken integer multiplication or selector bits.
4. Run the same SSE2-baseline artifact with each feature independently enabled and masked where supported. Compare the selected path, results and effects. Test scalar-aligned full blocks, sentinel bytes and guard pages. Audit optional instruction reachability after optimization and LTO, including negative controls with a missing guard and an optional instruction placed in fallback code.
5. Verify the defined leakage trace in the final linked artifact for all admitted secret-enabled paths, including runtime selectors. Withhold native or fallback evidence independently and confirm that no unchecked path remains reachable and that the provider is refused if no checked path remains. Include negative controls with secret-indexed loads and secret-dependent dispatch or selector branches. Treat concrete timing measurements as observations for the measured configurations.

## Alternatives and consequences

Publishing complete cipher, hash or AEAD interfaces would add protocol semantics, key and nonce lifecycle, and additional security obligations. Publishing typed instruction and compression contracts permits reuse across higher-level implementations with independent evidence for each layer. Constant-schedule fallback and final-artifact trace validation add implementation work, particularly for AES. They permit the same leakage claims on machines where the native features are absent if the corresponding proofs succeed.

## References

- [NIST FIPS 197, Advanced Encryption Standard](https://csrc.nist.gov/pubs/fips/197/final)
- [NIST FIPS 180-4, Secure Hash Standard](https://csrc.nist.gov/pubs/fips/180-4/upd1/final)
- [NIST SP 800-38D, GCM and GMAC](https://csrc.nist.gov/pubs/sp/800/38/d/final)
- [Intel Software Developer Manuals](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html) · [Pinned Intel XED tables](https://github.com/intelxed/xed/tree/65b44abb914477fa25fbe78f0dcc6abd4d6586f1/datafiles)
