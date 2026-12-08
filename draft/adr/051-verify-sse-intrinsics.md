# ADR-051 — Verify SSE and AVX intrinsic contracts and CPU dispatch

- **Status** — Accepted
- **Accepted** — 2026-12-08
- **Date** — 2026-11-30
- **Scope** — SSE, AVX, AVX2, and AVX-512 instruction forms considered for `builtin`, portable SIMD wrappers, native and emulated paths, and the linked multi-generation executable
- **Related decisions** — [Builtin visibility](034-built-in-function-prefix.md) · [Caller obligations](029-caller-scoped-verification-obligations.md) · [Unified compilation and verification](039-unified-compilation-and-contract-verification.md) · [Native primitive contracts](040-native-primitive-contracts.md) · [Floating-point proofs](044-floating-point-contract-verification.md) · [SIMD through builtin](049-simd-through-builtin.md) · [Function target scopes](050-function-target-scopes.md)
- **Design sources** — [LLVM translation validation scope](../../research/compiler-and-translation/RT-13/RT-13-ALIVE2-VELLVM-COVERAGE-2026-11-24.md) · [Native floating-point extrema](../../research/semantic-representation/RT-05/RT-05-NATIVE-F64-MINMAX-2026-11-25.md) · [Ordering and lowering](../../research/compiler-and-translation/RT-13/RESEARCH-SCENARIO-116-ATOMIC-BACKEND-LOWERING-OBLIGATIONS.md) · [Scoped verification assumptions](../../research/formal-verification/RT-36/RT-36-FORMAL-VERIFICATION-ASSUMPTIONS-AND-TRUST.md)

## Context

A single LLMLang executable can use SSE and, where supported, AVX through AVX-512 when the execution environment provides them. It emulates operations with available instructions when the native path is unavailable. The paths can agree on returned values while differing in memory accesses, floating-point flags, faults, or permitted concurrent observations. AVX dispatch also depends on which extended register state the OS enables. A feature check can be correct in source and lose its protection through compiler optimization, a helper call, or link-time code movement. Verification therefore needs separate claims about the public contract, each implementation, the environment check, and the final artifact.

## Decision

### Coverage unit and admission

Track each instruction form, including register and memory sources, operand and address widths, immediates, scalar and packed variants, implicit inputs and outputs, relevant execution modes, and alternate encodings where their behavior or feature requirements differ. Mnemonics in the coverage matrix group obligations for review. Every applicable decoded form gets its own evidence. Generate the form inventory from the pinned ISA encoding sources in the appendix and reconcile it with the vendor instruction descriptions. Resolve aliases and feature tags before treating two rows as the same form.

Each inventory entry must associate the decoded form and required capability with applicable rule IDs from this ADR, a semantic contract or an explicit outstanding contract, and the intended `builtin` interface if any. Distinguish forms available in the supported target profiles, forms whose required semantics or equivalent emulation are still open, and legacy forms which need a future execution profile. Report partial coverage explicitly while forms remain open. Claim full coverage only when every form is accounted for and every form in the declared availability scope has all required evidence.

Only the `builtin` package may reference the raw primitive. Register a form for a multi-generation profile once its contract and both applicable paths exist. A native form requiring unavailable privilege, device behavior, or processor state stays unavailable on a profile until the operation has contract-preserving emulation for that profile. A distinctly specified portable operation may expose a narrower set of observations, such as a prefetch hint with no functional effect. Its interface and evidence identify that contract.

Acceptance establishes the per-encoding, per-property verification standard. It does not admit an unverified form or assert that SSE, AVX, or any extension is fully implemented or verified. Required missing evidence blocks the particular form and claim; open forms outside that claim remain open.

### Common verification obligations

| ID | Obligation | Guarantee within the stated model |
| --- | --- | --- |
| C1 | Resolve the exact interface, wrapper `ImplHash`, contract, target scope, and primitive registry entry. Validate types, lane widths, signedness, immediates, reserved bits, legal mode, and caller preconditions. | Calls have the stated meaning and an admissible input domain. Inlining and dispatch preserve proof dependencies. |
| C2 | State the observation boundary, including raw bits where exposed, changed and preserved state, memory effects, normal return, declared failures and traps, and environmental premises. Establish satisfiability of the precondition or record why the form is unreachable. | A proof covers actual admissible executions. Undefined or architecturally unspecified outcomes are represented explicitly, with their allowed observations and preconditions. |
| C3 | Prove native and emulated paths separately refine an independent specification over all admissible inputs. For deterministic results, prove equality. For allowed result sets, including approximate instructions, prove membership and any bound promised by the interface. | Each path satisfies the same contract. The paths have identical observations wherever the contract requires a unique result. |
| C4 | Prove all paths preserve initialized data, source-defined behavior, and required effects. Justify every compiler range, alignment, alias, no-wrap, dereferenceability, and floating-point promise. Cover helper calls, register and stack effects, exits and internal clobbers. | The implementation introduces no undefined behavior, poison, extra observable effects, or ABI violations for valid inputs within the checked layer. |
| C5 | If the contract promises termination, bounded work, or a memory-space bound, prove it for both paths in the stated execution model. Use finite iteration or a decreasing measure, and account for initialization, helpers, retries, and waits. | Total correctness and explicit resource bounds where proved. Any scheduler or environment progress premise is visible. |
| C6 | Validate each compiler transition used in the claim, including source to IR, optimization, instruction lowering, and link-time transformation where applicable. Track decoder coverage, reachable control flow and opaque code. | The claimed property holds through the last validated layer. An IR proof can support an executable claim only with the corresponding downstream evidence. |
| C7 | Prove that baseline startup, dispatch, and emulation require only capabilities known on those paths. Prove that every entry into native code is dominated by a valid feature and execution-state guarantee. Verify the final executable after inlining and LTO. | A baseline execution cannot reach an unsupported or unavailable instruction, subject to the environment and reachable-code assumptions in the claim. |

```mermaid
flowchart LR
    S["Form contract and preconditions"] --> E["Emulation proof"]
    S --> N["Native model or scoped ISA assumption"]
    G["Feature and execution-state guard"] --> L["Linked-code validation"]
    E --> L
    N --> L
    S --> C["Caller proof"]
    L --> R["Property-scoped executable evidence"]
    C --> R
```

The caller uses the common contract. Separate evidence shows which implementations satisfy it and that linked control flow can enter each implementation only under its declared conditions.

### Instruction-family obligations

Apply C1–C7 to every form plus each relevant rule below. Categories compose. A floating-point compare with a memory operand needs floating-point, flag, and memory obligations together.

| ID | Forms and observations | Required checks and conditional guarantees |
| --- | --- | --- |
| A | Packed integer and bitwise arithmetic, signed and unsigned extrema, masks | Prove lane independence or the stated cross-lane dependency, exact modulo arithmetic, signed interpretation, carries, borrows and bitwise results. For saturation, evaluate in a sufficiently widened mathematical domain before clamping. Check negative minima, overflow in intermediate products and sums, rounding in averages and high products, absolute value at the signed minimum, and zero or negative sign selectors. |
| B | Shifts, extraction, insertion, shuffle, pack, unpack, blend, extension | Prove lane and byte order, exact source index, sign or zero extension, high and low halves, destination preservation and zeroed bits. Cover every legal immediate or runtime selector, out-of-width counts, masked or ignored bits, ties and repeated lanes. For narrowing, prove saturation or truncation as specified. |
| F | Floating-point arithmetic, comparisons, extrema, conversions, approximations and reductions | Specify numeric format, rounding and intermediate rounding order, overflow and underflow, NaNs including signaling and payload policy, signed zero, infinities, subnormals and DAZ/FTZ where modeled. Prove inactive-lane behavior, comparison predicates, conversion failure or integer-indefinite results where applicable, status flags and traps if exposed. For approximate reciprocal and reciprocal square root, prove the contract's error bound and special cases. For horizontal and dot products, check the actual reduction order, input and result masks, and rounding at each stage. |
| M | Explicit and implicit memory accesses and vector block helpers | Prove allocation identity, lifetime, borrow, access rights and initialization. Check effective address, bounds without arithmetic wrap, scalar or instruction-specific alignment, access width and lane order. Prove exact architectural read/write footprints where promised, preservation outside writes, effective mask behavior, overlap rules, page crossings and stated failure or partial effects. Guard every backend optimization that changes access width or order. For buffer kernels prove a disjoint block partition and scalar-tail coverage including zero length. |
| O | Non-temporal transfers, fences, prefetch and concurrency-sensitive effects | Prove ordered event trace refinement against the selected memory model and memory types. Check source ordering, non-temporal store visibility requirements, barriers and any explicit atomicity claim. For non-temporal loads include applicable memory-type and ordering premises. For hints specify architectural fault and functional effect rules and the latitude granted to placement or caching. Cache behavior and timing need separate contracts. |
| R | Status flags, numerical state, save and restore, implicit or overlapping registers | Prove changed and preserved flags, flag-dependent outputs, reserved bits, legal state and exception behavior. For x87/MMX check stack/tag state, aliasing and cleanup on every exit. For save/restore check the ABI and image layout, alignment, masks, reserved and untouched fields, and save/restore round trip over the architecturally defined projection. For MXCSR include valid bit masks, rounding and status preservation on every path. |
| T | Packed text comparison, CRC and other reductions | For string forms model byte/word and signedness choices, explicit length clipping and signed-minimum handling or implicit terminator, the validity masks, aggregation mode, polarity, output selection and exposed flags. For CRC prove the exact CRC-32C polynomial, bit order, width and accumulator update. For reductions prove window offsets, accumulation and output layout, and tie selection or population count when applicable. |
| E | State-dependent or privileged instructions and wait/monitor primitives | Check execution mode, feature bits and required permissions or OS facilities, faults and state transitions. Where promised, prove monitor arming and wake conditions, interruptibility, allowed spurious wakeups, and progress under explicit assumptions. Record unavailable baselines when the specified behavior cannot be emulated. |

### Proof and validation routes

- Use bit-vector SMT for finite integer, mask, selector, flag and layout semantics. Prove absence of a counterexample under the stated preconditions. Retain the obligation, exact solver identity and result. Check a proof certificate where the route supports it. A counterexample must replay against the modeled implementation. A timeout, unmodeled operation, or inconclusive query leaves the obligation open.
- Use bit-precise floating-point semantics and explicit exception and control-state transitions where required. Use an interval or integer error-bound proof for approximations when a floating-point solver cannot express the full bound directly. NaN payloads and ISA-specific edge cases need dedicated bit-level rules if the numeric model abstracts them.
- Use ownership and memory proofs for extents, aliasing, frame conditions, and loop partitioning. Use a concurrent event model and refinement for affected ordering or publication guarantees. A sequential byte model is suitable for sequential properties, including a single load or store footprint.
- Prove dispatch under both feature outcomes and support profile changes, caches and concurrency. A cached positive result is valid only where the capability remains guaranteed across thread migration or changes to the execution context. If that premise is unavailable, recheck in the relevant context or use the baseline path. Prove thread-safe initialization and pointer publication.
- Validate optimized IR where its rules and attributes are modeled. For a linked-code claim, decode the actual executable including reachable startup, helpers, indirect branch targets, dispatch, and native and emulated paths. Track the intersection of feature guarantees at each control-flow join and check the requirements of each reachable instruction. Use actual code bytes and the pinned decoder and ISA model. Record dynamic code and callees outside modeled reachability as scoped assumptions or incomplete coverage. A report from a disassembler alone is structural evidence.
- Run differential and regression tests against independent oracles, including feature-enabled and feature-masked executions of the same artifact. Include boundary immediates and lane values, alignment, guard pages, fault paths, concurrent litmus cases where defined, floating-point edge cases and negative controls that break a guard or alter a lane, flag, access width or ordering. Tests supply observed evidence for the tested executions.

### AVX feature and execution-state obligations

Apply C6, C7, and E to the feature detector and every reachable optional
instruction. Prove the maximum supported basic leaf before querying
CPUID leaf 1 or 7. For structured queries using a nonzero subleaf of
leaf 7, check the maximum subleaf reported by leaf 7, subleaf 0.
Prove that XSAVE and OSXSAVE are set before executing `XGETBV` with
`ECX = 0`. An unavailable leaf, subleaf, bit, or state requirement
leaves the corresponding capability unestablished.

| Native form | Facts required at instruction entry |
| --- | --- |
| AVX | XSAVE, OSXSAVE, and AVX in `CPUID.1:ECX[26:28]` and `(XCR0 & 0x06) == 0x06` for XMM and upper YMM state. |
| AVX2 | The AVX predicate and `CPUID.7.0:EBX[5]`. |
| VEX FMA3 or F16C | The AVX predicate and the corresponding independent bit, `CPUID.1:ECX[12]` or `[29]`. |
| AVX-512 | The AVX predicate, AVX512F in `CPUID.7.0:EBX[16]`, and `(XCR0 & 0xe6) == 0xe6`. The additional bits 5, 6, and 7 cover opmask, upper ZMM, and high-16 ZMM state. Require every further feature specified for the encoding. |

Derive the predicate from the decoded encoding, including instruction
width and form-specific subsets. EVEX.256 `VPADDUSB` needs BW and VL
(`CPUID.7.0:EBX[30]` and `[31]`) and the full AVX-512 state
predicate. Scalar EVEX `VADDSS` uses the AVX-512 state predicate without
the VL bit. VEX.256 `VPADDUSB` uses the AVX2 predicate. Validate the
actual encodings used by compiler-generated helpers and by narrower
steps of emulation as well as the selected intrinsic.

Track proven CPU and OS-state facts through linked control flow,
including startup, indirect calls through cached pointers, alternate
entries, and LTO-generated clones. Keep only facts common to all
incoming paths at a join. For cached choices, prove that the capability
holds from detection through execution under migration, and that
publication to other threads preserves the checked choice. A static
build-profile guarantee needs the same CPU and OS-state facts as a
dynamic check. Prove baseline-compatible argument and result storage
at dispatch boundaries and track register clobbers, including
`VZEROUPPER` or `VZEROALL`, against values live at calls and exits.

### AVX form-specific obligations

- **Lane and register semantics (A, B, R).** Model all observed XMM, YMM, ZMM and opmask bits. Prove which lanes and upper bits are copied, preserved or zeroed for the exact legacy, VEX or EVEX encoding. Test lane group boundaries independently of vector width. A proof of the public lane values still requires an internal frame check for any upper bits live across the lowering.
- **Predication (A, B, F, M, R as applicable).** Derive the effective mask from the encoding and lane count. An EVEX form with an optional writemask interprets the unmasked encoding as all lanes active. A public zero mask therefore needs an actual zero-valued mask in a permitted mask register or an equivalent sequence. Prove the passthrough for merging forms and zero for zeroing forms. Prove inactive-lane behavior for floating-point exceptions, memory effects, and any result-mask bits under the specific form.
- **Memory (M, with O and R where applicable).** Prove the address, width, rights, and effect of each required access. Distinguish full-vector, scalar broadcast, and compacted memory operands. For compress and expand memory forms, prove the selected elements map in lane order to the contiguous prefix of length equal to the mask population count. Where the encoding suppresses masked accesses, prove both paths lack even a widened read, write, or fault from an inactive element. For VSIB gather and scatter, model index width and interpretation, scale, duplicate addresses, the architectural ordering constraints, and permitted partial effects and progress-mask updates on fault and restart. An all-zero mask leaves form, feature, and other applicable validity checks in force. Portable full-block wrappers still require the entire valid block.
- **Floating point (F, R).** Model the exact formats, operand order and one rounding step for fused multiply-add. Check the interpretation of embedded rounding, suppression of exceptions, and MXCSR for the allowed encoding and operand combinations. Preserve the specified state on every exit. Floating-point edge behavior and approximation bounds remain obligations of the particular contract.

### Worked property obligations

For `PSHUFB` on XMM registers, let `m` be the control vector. For each of sixteen output bytes `i`, prove the result is zero when `m[i] & 0x80` is nonzero and otherwise equals input byte `m[i] & 0x0f`. Apply the register-only frame condition. For the memory-source form also prove the full operand footprint and alignment or fault rules for that encoding. The linked native path requires SSSE3. Baseline emulation obeys the same defined results and frame.

For `PADDUSB`, zero-extend each operand byte to nine bits, add, and compare against 255 before truncation. Prove lane results and the absence of cross-lane carry. A native instruction can discharge the postcondition relative to the formal ISA model. A target test can compare every byte pair against an independent implementation. The two pieces of evidence support different claims.

For `PCMPESTRI`, prove explicit-length normalization, selected comparison mode, index result including no match, and each specified flag and unchanged flag or register that the interface exposes. If the selected source operand is memory, include its full architectural read even when the logical string length is small.

The first AVX catalog candidates below are register forms with
initialized value operands. Apply C1–C7 plus the AVX rules above.
For each row, prove native and emulated refinement against the same
formula over all inputs. Let `i` be the zero-based output lane and
`active(i) = ((mask >> i) & 1) == 1`.

| Proposed `builtin` interface | Native register form | All-input obligation |
| --- | --- | --- |
| `simd_vxorps_bits_i32x8` | VEX.256 `VXORPS` | Return the bitwise XOR of 32-bit words `a[i]` and `b[i]`. All bit patterns are admissible, including signaling NaN encodings. Prove the absence of floating-point arithmetic or status changes. |
| `simd_permute_i32x8` | VEX.256 `VPERMD` | Return `value[indices[i] & 7]` from the first vector using the second as indices. Prove selection crosses the 128-bit boundary in either direction. |
| `simd_mask_add_wrap_i32x16` | EVEX.512 `VPADDD {k}` | For each of 16 lanes, return the sum modulo 2³² if active under the `U16` mask and the input passthrough lane otherwise. Prove the native merge destination contains the passthrough value before the instruction. |
| `simd_maskz_add_wrap_i32x16` | EVEX.512 `VPADDD {k}{z}` | Under a `U16` mask, return the same wrapping sum on active lanes and zero on inactive lanes. |
| `simd_maskz_add_sat_u8x32` | EVEX.256 `VPADDUSB {k}{z}` | Under a `U32` mask, return the nine-bit sum clamped to 255 on active lanes and zero on inactive lanes. Prove the BW and VL predicates as well as the AVX-512 state predicate. |

For the wide portable operations, prove per-lane splat, wrapping, and
saturation under the same arithmetic rules at 256 and 512 bits. Map
each emulated tile back to its original lane range. For full-block
loads and stores, prove that tiles cover exactly the 32 or 64 bytes of
the block, with no out-of-block access or extra alignment requirement.
Prove the ordinary wrapper's frame when using VEX `VMOVUPS` or
EVEX `VMOVDQU32` as a bit-preserving transfer.

### Evidence and guarantees presented to users

Reuse the caller-scoped verification and primitive-boundary model. Bind each claim to its exact form and contract clauses, caller or provider, guard, build target and baseline, exact implementation paths, semantic models, validator revisions, and the IR or artifact digests to which the evidence applies. Keep unresolved premises with the claims that depend on them. Invalidate affected evidence when contracts, form models, compiler transformations, profile features, binaries, or linked providers change. This decision adds no SPG storage schema.

For AVX claims, include the decoded VEX or EVEX form, vector length,
operand and mask mode, required CPUID and XCR0 predicates, and the
execution scope of any cached guarantee. Record which layer and which
feature or state configurations each observation covers.

| Reported guarantee | Evidence needed |
| --- | --- |
| Caller preconditions and use of the public result | Checked caller obligation with exact contract and recorded dependencies. |
| Functional or effect correctness for all modeled valid inputs | Checked refinement for each applicable path with the claimed mode and observation scope. |
| No reachable unsupported instruction in the linked artifact | Checked baseline reachability and feature dominance for executable code, with explicit environment and external-code premises. |
| ISA and hardware conformance | Identify the architectural model and hardware assumptions. Native conformance remains `ASSUMED` where no checked correspondence discharges it, even if IR refinement succeeds. |
| Termination, bounded resource use, concurrency effects, or constant-time behavior | A property-specific contract and model. Constant-time claims require a separate observation model and proof over traces, including emulation and dispatch. Timing on physical CPUs, microarchitectural cache effects, speculation, and hardware faults require their own scope and evidence. |

An applicable proof that is unresolved stays unsupported or incomplete under the existing verifier policy. A required unsupported proof blocks publication under that policy. An accepted native assumption remains visible in the report and does not turn test coverage or a conditional theorem into proved hardware behavior.

### Implementation and acceptance

1. Reconcile the complete instruction-form inventory against both vendor manuals and the pinned decoder tables. Check that every scoped form has an explicit coverage outcome and every admitted form has its applicable obligation set, contract and implementation paths.
2. Require representative all-input checks for each family and run the assigned obligations for every admitted form. Exercise both operand paths and all legal selector domains. Include negative controls that make each verifier route detect a meaningful mismatch.
3. Validate one x86-64 baseline artifact with native feature sets and with optional features masked. Include AMD SSE4a independently of Intel SSE4.1 and SSE4.2. Test actual path selection and compare all modeled observations. Audit the linked baseline and dispatch after optimization and LTO.
4. Verify reporting at the source, IR and linked-code boundaries. A changed provider, guard, model, feature set or code digest must prevent reuse of affected proof evidence. Exercise failed, unsupported, timed-out, assumed and checked outcomes.
5. Report coverage by extension, form and guarantee. A published operation gets claims only for its verified profile and paths. A catalog entry awaiting implementation, a model or emulation remains explicitly open.
6. For AVX through AVX-512, run the same linked SSE2-baseline artifact with AVX masked off, with AVX only, with AVX2, and with AVX-512F with and without the subsets required by the exercised forms. Include BW without VL and VL without BW to distinguish the two guards on EVEX.256 `VPADDUSB`. Record the executed path and use execution environments that enforce the selected capabilities.
7. Exercise missing CPUID leaves and subleaves, missing OSXSAVE, each missing XCR0 bit required by the relevant gate, and independent FMA3 and F16C bits. In detector model or stub tests, assert that an unavailable query is never executed and the proper fallback is chosen. Report those results separately from executions that enforce the OS-state restrictions. Include negative controls that remove a feature or state check or leak an optional instruction past a join or into baseline code.
8. Exercise zero, all-one, single-bit, and alternating masks, passthrough and zeroing, cross-group permutations, overflow and saturation, and scalar-aligned 32- and 64-byte block boundaries at guard pages. For admitted masked memory or indexed forms, verify inactive addresses, active faults and permitted partial progress where applicable. Include negative controls for an unmasked zero-mask encoding, a lane-local substitute for `VPERMD`, and an unconditional read before a masked blend.

## Alternatives and consequences

A per-mnemonic smoke test can catch API and encoding mistakes. Per-form refinement adds operand, effect and feature coverage that a smoke test cannot establish. One native trust assumption for the whole catalog would reduce bookkeeping but would conceal which clauses or paths were checked. Property-scoped reports preserve reuse while allowing exact assumptions to be discharged as validators improve. The cost is maintaining form-specific specifications, evidence and profile dependencies.

## Instruction inventory and verification matrix

### SSE and related legacy forms

The table enumerates the mnemonic groups from the pinned Intel XED SSE, SSE2, SSE3, SSSE3, SSE4.1, SSE4.2 and AMD SSE4a encoding definitions, with related legacy forms called out separately. Apply the overlay rules below to each decoded form. The source distinguishes register, memory, immediate, and mode patterns within a mnemonic. XED identifiers such as `CMPSD_XMM` distinguish unrelated forms with the same assembly spelling. [Pinned Intel form definitions](https://github.com/intelxed/xed/blob/65b44abb914477fa25fbe78f0dcc6abd4d6586f1/datafiles/xed-isa.txt) · [Pinned AMD SSE4a definitions](https://github.com/intelxed/xed/blob/65b44abb914477fa25fbe78f0dcc6abd4d6586f1/datafiles/amd/xed-amd-sse4a.txt)

| Extension | Main obligations | Mnemonic groups |
| --- | --- | --- |
| SSE | F | `ADDPS`, `ADDSS`, `DIVPS`, `DIVSS`, `MAXPS`, `MAXSS`, `MINPS`, `MINSS`, `MULPS`, `MULSS`, `RCPPS`, `RCPSS`, `RSQRTPS`, `RSQRTSS`, `SQRTPS`, `SQRTSS`, `SUBPS`, `SUBSS` |
| SSE | F, R | `CMPPS`, `CMPSS`, `COMISS`, `UCOMISS` |
| SSE | F, R | `CVTPI2PS`, `CVTPS2PI`, `CVTSI2SS`, `CVTSS2SI`, `CVTTPS2PI`, `CVTTSS2SI` |
| SSE | A | `ANDNPS`, `ANDPS`, `ORPS`, `XORPS` |
| SSE | B | `MOVHLPS`, `MOVLHPS`, `MOVMSKPS`, `SHUFPS`, `UNPCKHPS`, `UNPCKLPS` |
| SSE | B, M | `MOVAPS`, `MOVHPS`, `MOVLPS`, `MOVSS`, `MOVUPS` |
| SSE | M, O | `MOVNTPS`, `PREFETCHNTA`, `PREFETCHT0`, `PREFETCHT1`, `PREFETCHT2` |
| SSE | O | `SFENCE` |
| SSE | M, R, E | `FXRSTOR`, `FXRSTOR64`, `FXSAVE`, `FXSAVE64`, `LDMXCSR`, `STMXCSR` |
| SSE | A, R | `PMOVMSKB`, `PMULHUW` |
| SSE2 | F | `ADDPD`, `ADDSD`, `DIVPD`, `DIVSD`, `MAXPD`, `MAXSD`, `MINPD`, `MINSD`, `MULPD`, `MULSD`, `SQRTPD`, `SQRTSD`, `SUBPD`, `SUBSD` |
| SSE2 | F, R | `CMPPD`, `CMPSD_XMM`, `COMISD`, `UCOMISD` |
| SSE2 | F, R | `CVTDQ2PD`, `CVTDQ2PS`, `CVTPD2DQ`, `CVTPD2PI`, `CVTPD2PS`, `CVTPI2PD`, `CVTPS2DQ`, `CVTPS2PD`, `CVTSD2SI`, `CVTSD2SS`, `CVTSI2SD`, `CVTSS2SD`, `CVTTPD2DQ`, `CVTTPD2PI`, `CVTTPS2DQ`, `CVTTSD2SI` |
| SSE2 | A | `ANDNPD`, `ANDPD`, `ORPD`, `XORPD`, `PAND`, `PANDN`, `POR`, `PXOR`, `PADDB`, `PADDD`, `PADDQ`, `PADDSB`, `PADDSW`, `PADDUSB`, `PADDUSW`, `PADDW`, `PAVGB`, `PAVGW`, `PCMPEQB`, `PCMPEQD`, `PCMPEQW`, `PCMPGTB`, `PCMPGTD`, `PCMPGTW`, `PMADDWD`, `PMAXSW`, `PMAXUB`, `PMINSW`, `PMINUB`, `PMULHUW`, `PMULHW`, `PMULLW`, `PMULUDQ`, `PSUBB`, `PSUBD`, `PSUBQ`, `PSUBSB`, `PSUBSW`, `PSUBUSB`, `PSUBUSW`, `PSUBW` |
| SSE2 | A, T | `PSADBW` |
| SSE2 | A, B | `PACKSSDW`, `PACKSSWB`, `PACKUSWB` |
| SSE2 | B | `MOVMSKPD`, `PEXTRW`, `PINSRW`, `PMOVMSKB`, `PSHUFD`, `PSHUFHW`, `PSHUFLW`, `PSLLD`, `PSLLDQ`, `PSLLQ`, `PSLLW`, `PSRAD`, `PSRAW`, `PSRLD`, `PSRLDQ`, `PSRLQ`, `PSRLW`, `PUNPCKHBW`, `PUNPCKHDQ`, `PUNPCKHQDQ`, `PUNPCKHWD`, `PUNPCKLBW`, `PUNPCKLDQ`, `PUNPCKLQDQ`, `PUNPCKLWD`, `SHUFPD`, `UNPCKHPD`, `UNPCKLPD` |
| SSE2 | B, M | `MOVAPD`, `MOVD`, `MOVDQA`, `MOVDQU`, `MOVHPD`, `MOVLPD`, `MOVQ`, `MOVSD_XMM`, `MOVUPD` |
| SSE2 | B, R | `MOVDQ2Q`, `MOVQ2DQ` |
| SSE2 | M, O | `MASKMOVDQU`, `MOVNTDQ`, `MOVNTI`, `MOVNTPD` |
| SSE2 | O | `LFENCE`, `MFENCE` |
| SSE3 | F | `ADDSUBPD`, `ADDSUBPS`, `HADDPD`, `HADDPS`, `HSUBPD`, `HSUBPS` |
| SSE3 | B | `MOVDDUP`, `MOVSHDUP`, `MOVSLDUP` |
| SSE3 | M, O | `LDDQU` |
| SSE3 | F, M, R | `FISTTP` |
| SSSE3 | A | `PABSB`, `PABSD`, `PABSW`, `PHADDD`, `PHADDSW`, `PHADDW`, `PHSUBD`, `PHSUBSW`, `PHSUBW`, `PMADDUBSW`, `PMULHRSW`, `PSIGNB`, `PSIGND`, `PSIGNW` |
| SSSE3 | B | `PALIGNR`, `PSHUFB` |
| SSE4.1 | B | `BLENDPD`, `BLENDPS`, `BLENDVPD`, `BLENDVPS`, `EXTRACTPS`, `INSERTPS`, `PBLENDVB`, `PBLENDW`, `PEXTRB`, `PEXTRD`, `PEXTRQ`, `PEXTRW_SSE4`, `PINSRB`, `PINSRD`, `PINSRQ`, `PMOVSXBD`, `PMOVSXBQ`, `PMOVSXBW`, `PMOVSXDQ`, `PMOVSXWD`, `PMOVSXWQ`, `PMOVZXBD`, `PMOVZXBQ`, `PMOVZXBW`, `PMOVZXDQ`, `PMOVZXWD`, `PMOVZXWQ` |
| SSE4.1 | A | `PCMPEQQ`, `PMAXSB`, `PMAXSD`, `PMAXUD`, `PMAXUW`, `PMINSB`, `PMINSD`, `PMINUD`, `PMINUW`, `PMULDQ`, `PMULLD` |
| SSE4.1 | A, B | `PACKUSDW` |
| SSE4.1 | A, T | `MPSADBW`, `PHMINPOSUW` |
| SSE4.1 | F, T | `DPPD`, `DPPS` |
| SSE4.1 | F, R | `ROUNDPD`, `ROUNDPS`, `ROUNDSD`, `ROUNDSS` |
| SSE4.1 | A, R | `PTEST` |
| SSE4.1 | M, O | `MOVNTDQA` |
| SSE4.2 | A | `PCMPGTQ` |
| SSE4.2 | A, T | `CRC32` |
| SSE4.2 | R, T | `PCMPESTRI`, `PCMPESTRI64`, `PCMPESTRM`, `PCMPESTRM64`, `PCMPISTRI`, `PCMPISTRI64`, `PCMPISTRM` |
| SSE4a | B | `EXTRQ`, `INSERTQ` |
| SSE4a | M, O | `MOVNTSD`, `MOVNTSS` |
| MONITOR (independent capability) | M, R, E | `MONITOR`, `MWAIT` |
| POPCNT (independent capability) | A, R, T | `POPCNT` |
| SSE-era MMX encodings classified under MMX | A, B, M, O, R as applicable | `MASKMOVQ`, `MOVNTQ`, `PAVGB`, `PAVGW`, `PEXTRW`, `PINSRW`, `PMAXSW`, `PMAXUB`, `PMINSW`, `PMINUB`, `PMOVMSKB`, `PMULHUW`, `PSADBW`, `PSHUFW` |

Apply M to every memory form, including implicit operands. Apply B when the instruction preserves, zeroes, extends or rearranges any part of its destination. Apply R to every form with condition flags, numerical environment, x87 stack effects, MMX aliasing, or state-management effects. Apply E when availability depends on privilege or execution state beyond the ordinary baseline. Use the exact vendor-specific feature requirement for each form. SSE3 support alone gives no monitor or wait capability, and SSE4.2 support alone gives no POPCNT capability.

For every XMM or MMX variant of an instruction listed above, retain its actual operand width, encoding and state requirements. An MMX form remains in the inventory while that profile is open. When an MMX region is supported, prove the `EMMS` cleanup required by the SIMD design on every exit that reaches x87 or ordinary ABI code. `FISTTP` requires its x87 stack, exception and memory semantics even though its feature is SSE3. `FXSAVE` and `FXRSTOR` require the exact machine-state and feature premises of their forms. Prefetch, non-temporal operations, barriers, and monitoring need their effect-specific contracts even when a portable API exposes only a narrower functional operation.

The pinned encoding inventory is a coverage seed. Record vendor corrections, missing forms and extended encoding families explicitly when reconciling it. The vendor manuals supply the architectural meaning, including implementation-dependent or reserved cases. [Intel Software Developer Manuals](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html) · [AMD64 Architecture Programmer’s Manual Volume 4](https://www.amd.com/content/dam/amd/en/documents/processor-tech-docs/programmer-references/26568.pdf) · [AMD64 Architecture Programmer’s Manual Volume 5](https://www.amd.com/content/dam/amd/en/documents/processor-tech-docs/programmer-references/26569.pdf)

### AVX through AVX-512 forms

Generate the form inventory from the pinned VEX and AVX-512 EVEX
decoder and CPUID tables for the families below. Reconcile each form
with the vendor manuals, including any additional usable features and
state prerequisites. The table assigns the principal semantic
obligations to representative mnemonics. Apply C1–C7 and E to every
scoped form, B and R to implicit lane and register effects, and M to
every memory operand. Extend those obligations when prefixes, widths,
modifiers or operands change the behavior. The inventory includes
entries awaiting a contract, model or implementation.
[Pinned Intel XED encoding and CPUID tables](https://github.com/intelxed/xed/tree/65b44abb914477fa25fbe78f0dcc6abd4d6586f1/datafiles)

| Family | Principal obligations | Representative mnemonic forms |
| --- | --- | --- |
| AVX arithmetic, transfers and shuffles | A, B, F, M, R | `VADDPS`, `VXORPS`, `VSHUFPS`, `VPERM2F128`, `VMOVUPS`, `VMASKMOVPS` |
| AVX register state | B, R | `VZEROUPPER`, `VZEROALL` |
| AVX2 packed integer, permutation and indexed loads | A, B, M, R | VEX.256 `VPADDD`, `VPADDUSB`, `VPSHUFB`, `VPERMD`, `VPSLLVD`, `VPGATHERDD` |
| VEX FMA3 and F16C | B, F, R | `VFMADD132PS`, `VCVTPH2PS`, `VCVTPS2PH` |
| AVX-512F arithmetic and predicates | A, B, F, R | `VPADDD`, `VADDPS`, `VPTERNLOGD`, `VPCMPD`, `KANDW` |
| AVX-512F transfers and indexed memory | B, M, R | `VCOMPRESSPS`, `VEXPANDPS`, `VPGATHERDD`, `VPSCATTERDD`, `VMOVDQU32` |
| AVX-512CD, DQ, BW, and VL-dependent forms | A, B, R | `VPCONFLICTD`, `VPMULLQ`, ZMM `VPADDUSB`, and VL-dependent EVEX `VPADDD` and `VPADDUSB` |
| AVX-512IFMA, VBMI, and VBMI2 | A, B, R | `VPMADD52LUQ`, `VPERMB`, `VPSHLDVD` |
| AVX-512VNNI, BITALG, and VPOPCNTDQ | A, B, R, T | `VPDPBUSD`, `VPOPCNTB`, `VPOPCNTD` |
| AVX-512BF16, FP16, and VP2INTERSECT | A, B, F, R | `VCVTNEPS2BF16`, `VADDPH`, `VP2INTERSECTD` |
| AVX-512ER, PF, 4FMAPS, and 4VNNIW | A, B, F, M, O, R, T | `VEXP2PS`, `VGATHERPF0DPS`, `V4FMADDPS`, `VP4DPWSSD` |
| GFNI, VAES, and VPCLMULQDQ | A, B, R | VEX and EVEX `VGF2P8AFFINEQB`, `VAESENC`, `VPCLMULQDQ` |

For example, VEX.256 `VPSHUFB` uses the 128-bit group of output lane
`i`, and its low four selector bits choose a byte within that group.
The selector's high bit forces zero. VEX.256 `VPERMD` selects across
the whole vector. A VEX gather can consume a vector mask whose sign
bits enable lanes, while its EVEX counterpart uses an opmask. These
forms require their own mask-update, fault and progress models even
when they share a mnemonic.
