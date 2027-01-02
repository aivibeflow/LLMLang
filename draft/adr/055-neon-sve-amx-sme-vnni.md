# ADR-055 — Specify NEON, SVE, AMX, SME, and VNNI operations and verification

- **Status** — Accepted
- **Accepted** — 2026-12-08
- **Date** — 2026-11-30
- **Scope** — Arm AArch64 Advanced SIMD (NEON), SVE and SVE2, Arm SME, Intel AMX, Intel VNNI, and verification of their native and emulated paths
- **Related decisions** — [Builtin visibility](034-built-in-function-prefix.md) · [Native primitive contracts](040-native-primitive-contracts.md) · [Portable SIMD](049-simd-through-builtin.md) · [Function target scopes](050-function-target-scopes.md) · [SSE and AVX verification](051-verify-sse-intrinsics.md) · [Scheduling effects](070-scheduling-effect-contracts.md)
- **Design sources** — [Translation validation](../../research/compiler-and-translation/RT-13/RT-13-ALIVE2-VELLVM-COVERAGE-2026-11-24.md) · [Defined behavior and poison](../../research/compiler-and-translation/RT-13/RESEARCH-SCENARIO-96-LLVM-UB-POISON-AND-SEMANTIC-PRESERVATION.md) · [Scoped verification assumptions](../../research/formal-verification/RT-36/RT-36-FORMAL-VERIFICATION-ASSUMPTIONS-AND-TRUST.md)

## Context

NEON operates on fixed-width values. SVE uses scalable vectors and predicates whose effective length can differ across threads. VNNI groups byte or word products into fixed-width accumulators. AMX and SME accumulate into architectural matrix state with different layouts, lifetime rules, and OS prerequisites. A shared contract lets the compiler select among these implementations while proving the same value, memory, and state guarantees at the public call.

## Decision

### Interface and execution boundaries

Use ordinary typed `builtin` interfaces with registered `source_operation` contracts and exact package bindings. `libm` may wrap the portable operations. Only `builtin` bodies reference raw primitives. Use little-endian Linux AArch64 and Linux x86-64 as the initial target profiles. Each artifact retains its declared baseline and a contract-preserving fallback, with optional encodings confined to guarded code. This decision establishes target and operation contracts; it does not assert that any native provider is implemented or qualified.

The AArch64 provider reuses the admitted fixed-width `Vector<T,N>`, `ReadBlock<T,N>`, and `WriteBlock<T,N>` forms, including `Vector<U8,16>`, `Vector<I16,8>`, and `Vector<I32,4>`. SVE kernels take bounded borrowed memory views. Scalable vectors and predicates stay internal to lowering, and the operation's result is independent of the execution vector length. AMX tile configuration and data, SME streaming state and ZA, and any later SME2 ZT0 state are internal to compiler-owned regions. Call boundaries carry ordinary values or borrowed storage under the baseline ABI. This decision reuses the existing signature, binding, and evidence records.

### Initial operation contracts

The following signatures describe typed contract operands. `read T[n]` and `write T[n]` denote shared and exclusive borrows of exactly `n` consecutive initialized elements. A matrix view specifies a borrow, element type, row and column counts, and a row stride in elements. Indexing a logical matrix cell `(r,c)` uses offset `r * stride + c` within the borrow. Each nonempty row fits the stride, and every logical cell's offset and byte extent are checked without overflow. A writable view has exclusive access and is disjoint from the input views during the call. Read-only views may share storage. These are contract descriptions for typed wrappers. A package must have an admitted representation for each operand before registration.

| Interface | Inputs and result | Exact semantics and initial native candidate |
| --- | --- | --- |
| `simd_add_wrap_i32x4` | Two `Vector<I32,4>` values to `Vector<I32,4>` | Add corresponding lanes modulo 2³². Use NEON `ADD Vd.4S,Vn.4S,Vm.4S` or scalar lane additions. |
| `simd_add_sat_u8x16` | Two `Vector<U8,16>` values to `Vector<U8,16>` | Clamp each widened byte sum to 255. NEON `UQADD` can set sticky `FPSR.QC`. A lowering must preserve the caller's numerical state. Widening, clamping and narrowing without changing that state is an eligible sequence. |
| `simd_add_wrap_i32_into` | `write I32[n]`, two `read I32[n]` views, result `Unit` | Write the corresponding input sums modulo 2³². Read and write only the specified elements. For `n = 0` make no data accesses. Use an SVE predicated loop or a bounded NEON or scalar loop. |
| `simd_dot4_wrap_u8_i8_i32x4` | `Vector<I32,4>` accumulator, `Vector<U8,16>` left, `Vector<I8,16>` right, result `Vector<I32,4>` | Lane `i` is the accumulator plus the sum of four unsigned-left by signed-right products from source lanes `4*i` through `4*i+3`, reduced modulo 2³². Use register `VPDPBUSD` or an exact widened sequence. The additional concrete `Vector<I8,16>` shape requires a subsequent type-system component version. |
| `simd_matmul_acc_wrap_i8_i32` | Exclusive `I32` destination `C[M,N]`, shared `I8` inputs `A[M,K]` and `B[K,N]`, result `Unit` | For each logical cell, write `C[r,c] + sum(A[r,k] * B[k,c], k=0..K-1)` modulo 2³². Products are signed. Read only logical input cells and the initial logical destination cells, and write only logical destination cells. If any dimension is zero, leave the destination unchanged and perform no data accesses. Use AMX `TDPBSSD`, SME `SMOPA`, or a scalar loop. |

In the SVE path, let `L` be the current number of 32-bit lanes in non-streaming mode. Model the profile's supported vector lengths, which lie between 128 and 2048 bits in multiples of 128. At offset `i < n`, activate exactly the first `min(L,n-i)` lanes with `WHILELO` at word granularity. Use predicated `LD1W` with zeroing, modular `ADD`, and predicated `ST1W`. Advance by the same active count. Inactive addresses may lie outside the view and neither path accesses them. The initial operation has fully valid active addresses. First-fault and non-faulting loads, first-fault register (FFR) effects, and indexed or reordered effects require form-specific contracts.

For the VNNI contract, sign-extend the right byte and zero-extend the left byte before multiplying. `VPDPBUSDS` names a distinct contract candidate that clamps the full sum with the signed accumulator once to the signed 32-bit range. `VPDPWSSD` and `VPDPWSSDS` group two signed word products per result and respectively wrap or clamp. A sequence using `VPMADDUBSW` must prove that its intermediate signed saturation preserves the result for all admitted inputs. Two products of `255 * 127` already exceed its signed 16-bit intermediate range. The scalar reference uses exact partial sums before the final wrap or clamp.

### Matrix layouts and state transitions

For AMX palette 1, use a tile block with `m,n <= 16` and `k <= 64` bytes per row of A, with nonzero dimensions and `k` a multiple of four. Configure A as `m` rows of `k` bytes, packed B as `k/4` rows of `4*n` bytes, and C as `m` rows of `4*n` bytes. For a logical tile, set `Bpacked[q,4*c+j] = B[4*q+j,c]` for `0 <= j < 4`. Check the processor's palette limits and the precise tile configuration image, including zeroed reserved fields, inactive tiles, and initial restart state. Tile loads and stores use validated byte strides. Seed the accumulator tile from the incoming C values and carry the partial sum across reduction blocks, including any spills. Pack inputs or use scalar tails where an instruction would otherwise access caller padding. Zero padding in initialized scratch storage may complete a group of four, and only logical output cells may be copied back. The tile region requires exclusive ownership of tile state, loads its configuration with `LDTILECFG`, and executes `TILERELEASE` before returning to the baseline ABI.

SME uses the thread's streaming vector length `SVL`, measured here in bytes. A ZA tile of 32-bit elements has `SVL/4` rows and columns. For each group of four reduction elements, pack A into byte lanes `4*r+j` and B into byte lanes `4*c+j` and accumulate with `SMOPA ZAda.S,Pn/M,Pm/M,Zn.B,Zm.B`. Prove that the row and column predicates admit only the intended bytes and that accumulation maps to the correct logical ZA cells. Use initialized zero padding or a scalar tail for an incomplete reduction group. Stage the incoming C tile and copy back only its logical cells. The initial private region enters from non-streaming mode with ZA off, enables streaming mode and ZA, and returns with both off. Use the actual AAPCS64 streaming and ZA interfaces and account for register effects of mode changes. A call site without a proof of the initial state uses the fallback. Shared or dormant ZA and the ABI's lazy-save protocol require their own proof before any such entry is admitted.

For both matrix paths, prove that the compiler owns the region and its scratch buffers through setup, execution and cleanup. Initial regions are leaf code with no callbacks, suspension or unwind across live architectural state. Show that every reachable exit satisfies the ABI, model signals and context switching when claiming transparency across them, and record the applicable OS and resource assumptions. Guard all optional setup, spill, cleanup, and generated helper instructions as well as the arithmetic.

```mermaid
flowchart LR
    C["Exact call and typed contract"] --> D{"Target features and required OS state established?"}
    D -->|Yes| N["Guarded native lowering"]
    D -->|Fallback| E["Baseline implementation"]
    N --> V["Check values, effects, and ABI at exit"]
    E --> V
    D --> L["Check feature and state guards in linked code"]
    V --> R["Evidence for the exact contract and artifact"]
    L --> R
```

All providers refine one public operation contract. Target-specific feature, state, ABI, and permission premises belong to the native provider, not the portable caller. Linked-code evidence also follows optional state setup and cleanup, even when their effects are internal to the operation.

### Dispatch and execution context

| Family | Initial Linux eligibility and fallback |
| --- | --- |
| NEON | Use the AArch64 ABI and `AT_HWCAP` with `HWCAP_ASIMD` unless guaranteed by the profile. Optional dot products add `HWCAP_ASIMDDP`. Check `HWCAP2_I8MM` or `HWCAP2_BF16` for forms that require them. Use scalar or independently guarded NEON sequences for unavailable forms. |
| SVE and SVE2 | Require `HWCAP_SVE` and, for SVE2 forms, `HWCAP2_SVE2` and applicable subsets. Use the actual normal vector length of the calling thread, obtainable from `PR_SVE_GET_VL` or length instructions inside the guarded region. Prove that the length used for the kernel remains valid for that run. Fall back to guarded NEON or scalar code. |
| Intel AMX | Require supported CPUID leaves, AMX-TILE and the instruction subfeature, such as AMX-INT8 for `TDPBSSD` (`CPUID.7.0:EDX[24]` and `[25]`), and validated palette parameters from CPUID leaf `0x1d`. Check XSAVE and OSXSAVE before `XGETBV(0)` and require XCR0 bits 17 and 18 for XTILECFG and XTILEDATA. Check Linux `ARCH_GET_XCOMP_SUPP` and `ARCH_GET_XCOMP_PERM`. Request `ARCH_REQ_XCOMP_PERM` for XTILEDATA (component 18) only during explicit runtime opt-in because it grants process-wide permission and affects signal stack requirements. Absent or denied permission selects fallback before tile use. On this Linux ABI permission is inherited across fork and cleared on exec. First-use allocation of task state is an OS premise for normal execution and can fail with a signal. |
| Arm SME and SME2 | Require `HWCAP2_SME` and the exact form's subset, such as `HWCAP2_SME_I8I32` for the signed integer outer product. SME2 forms also require `HWCAP2_SME2` and their specific capabilities. Use the calling thread's streaming length, obtained with `PR_SME_GET_VL` or an eligible SME length instruction. Check the streaming legality of every instruction in the region and require the additional facility if a selected operation depends on it, such as FA64 for FFR access in streaming mode. Fall back when the state or ABI premises are unavailable. |
| Intel VNNI | VEX AVX-VNNI needs the AVX CPU and XCR0 predicate plus `CPUID.7.1:EAX[4]`. EVEX AVX-512VNNI needs AVX usability, AVX512F, AVX-512 XCR0 state, and `CPUID.7.0:ECX[11]`, with AVX512VL for the 128- and 256-bit packed forms. VEX AVX-VNNI-INT8 and AVX-VNNI-INT16 use their independent bits in `CPUID.7.1:EDX[4]` and `[10]`. Check leaf and subleaf availability, plus the features required by any emitted helper. Fall back to exact narrower or scalar arithmetic. |

For VEX, the AVX predicate includes XSAVE, OSXSAVE and AVX in `CPUID.1:ECX[26:28]` and `(XCR0 & 0x06) == 0x06`. The AVX-512 predicate additionally requires `CPUID.7.0:EBX[16]` and `(XCR0 & 0xe6) == 0xe6`. AMX uses its own tile-state predicate. Check the maximum AMX palette ID before querying the selected palette and check both tile components in the Linux xstate support and permission masks before tile use.

A process-wide capability cache can retain only facts guaranteed at that scope. Lengths and live state are thread or region facts. For successful Linux length queries, extract bytes with `PR_SVE_VL_LEN_MASK` or `PR_SME_VL_LEN_MASK`. Check the observed length against the selected profile. Kernels preserve the thread's configured VL and SVL. Prove that any cached choice remains valid through execution, including migration and configuration changes, or recheck and fall back.

Prepare and validate OS permissions and execution context separately from the computation region. An actual `prctl` or `arch_prctl` syscall has `kernel_entry`. Do not hide a setup syscall behind a leaf kernel's effect guarantee: if setup runs on the invocation path, the caller-visible scheduling bound must cover it. If that bound forbids the effect, use previously established evidence whose scope still holds, a checked instruction-only guard, or an effect-compatible fallback. AMX and SME compute regions with live private state do not suspend or invoke callbacks. Backend scheduling must not introduce suspension there.

Select a native provider only when its required feature, permission, state, ABI, and resource premises are established for that invocation. Select an effect-compatible fallback before any caller-visible write if a native prerequisite is missing or disallowed. If no provider satisfies the same public contract and effect bound, report the operation unsupported for that invocation profile; never run it on a weaker contract. In particular, process-level AMX permission does not establish per-thread first-use allocation. Record the OS resource premise required for normal return, and do not claim unconditional completion or attempt a transparent fallback after a native signal or a visible write.

### Instruction-form inventory and verification

Generate the inventory from versioned Arm instruction definitions and pinned Intel XED encoding and CPUID tables, then reconcile it against the vendor references and target ABI. Record the exact encoding, width or scalable length domain, operand kinds, modifier and immediate legality, feature and execution state, implicit effects, registered contract or open status, and coverage for each form. The representative families below guide the inventory.

| Family | Representative forms | Additional obligations |
| --- | --- | --- |
| NEON | `ADD`, `UQADD`, `TBL`, `LD1`/`ST1`, `SDOT`/`UDOT`, `SMMLA`, `BFDOT` | Check lane and byte order, scalar or arrangement modifiers, flags including sticky QC on forms that set it, register overlaps, table index limits, and exact memory footprint. |
| SVE and SVE2 | `WHILELO`, `PTRUE`, `ADD`, `LD1W`/`ST1W`, `LDFF1W`, `SETFFR`/`RDFFR`, SVE2 `SQADD` | Prove predicates at the operand element width, inactive merge/zero behavior, and loop coverage at every admitted VL. Prove any FFR, fault suppression, or partial progress under its own contract. Check the streaming legality of the selected form. |
| Intel AMX | `LDTILECFG`, `STTILECFG`, `TILELOADD`, `TILESTORED`, `TILEZERO`, `TDPBSSD`, `TDPBF16PS`, `TDPFP16PS`, `TILERELEASE` | Prove configuration bytes and shape relations, tile packing and row strides, allowed partial memory effects and restart state, layout and arithmetic, and state release. BF16 and FP16 need independent feature and numerical contracts. |
| Arm SME and SME2 | `SMSTART`/`SMSTOP`, `ZERO` (ZA), `MOVA`, `SMOPA`, `FMOPA`, `BFMOPA`, SME2 `LUTI4` | Prove streaming mode, ZA and ZT0 where applicable, row and column predicates, element and slice mapping, mode-dependent register effects, call ABI, and required restoration. Floating-point forms need separate rounding, exception and accumulation-order clauses. |
| Intel VNNI | `VPDPBUSD`, `VPDPBUSDS`, `VPDPWSSD`, `VPDPWSSDS`, VEX INT8 `VPDPBSSD`, VEX INT16 `VPDPWUSD` | Prove product grouping, signedness, width and clamp point, inactive values and effects on masked EVEX forms, upper bits and exact memory footprints, plus the distinct VEX and EVEX guards. |

For every admitted form, check exact caller binding and satisfiable preconditions, value and effect refinement for both paths, initialized data and absence of undefined behavior on valid inputs, ABI and state effects, and any specified progress bounds. Use bit-vector proofs for fixed-width arithmetic and selectors. Prove scalable iterations and matrix tiling by induction on processed elements or logical tiles, including symbolic lengths and strides, and use a memory model for accesses, aliasing and effect ordering. Validate the modeled compiler stages and decode all reachable optional instructions in the final linked artifact, including after LTO. At a control-flow join, keep only the capability and state facts that hold on every incoming path. Unsupported instructions, validators or opaque code leave affected claims open or explicitly assumed under existing policy. A required unsupported proof blocks publication.

Record the exact form, contract and provider digest, target and ABI, path, feature and permission predicate, admitted VL/SVL and tile configuration domain, ISA model, validator version, artifact digest and open premises for each claim. Invalidate evidence when those dependencies change. Keep native ISA and OS conformance scoped as `ASSUMED` where no checked correspondence discharges them. Report model checks, structural decoding and hardware observations with their actual coverage.

## Acceptance

1. Verify the typed wrapper paths and exact registry binding. Reconcile every scoped encoding with the vendor inventory and record the concrete coverage outcome for every form.
2. Use independent scalar oracles for all initial operations. Exercise signed extrema, unsigned values above 127, saturation before narrowing, intermediate overflow and mask edge patterns. Include negative controls for signedness swaps, premature saturation, and replacing a merged lane with zero.
3. Execute one artifact per architecture with optional paths enabled and masked where supported. Test NEON base versus optional dot products, SVE and SME at the minimum, multiple larger and unequal normal and streaming lengths where supported, and matrix tiles with non-square dimensions, strides, and every reduction remainder modulo four. Exercise denied AMX permission, the configured signal stack policy, absent AMX subfeatures, and independent VNNI variants. Report simulated feature and state cases separately from enforced executions.
4. Use guard pages and sentinels for zero lengths, short vectors, strides, matrix padding and tails. Verify that inactive or padded caller addresses are untouched. Exercise model-defined first-fault and restart cases when those forms are admitted.
5. Validate baseline and native linked paths after optimization and LTO. Check that prohibited setup effects, unavailable per-thread state, or an unestablished AMX first-use premise select an admissible fallback before caller-visible writes or leave the provider unsupported. Include negative controls for optional instructions moved before checks, stale length or permission reuse, wrong tile layout, skipped tile release, and SME return with the wrong streaming or ZA state. Test ABI preservation, and exercise signal and context-switch coverage for every such guarantee reported.

## Alternatives and consequences

Publishing scalable vectors, tiles and ZA values directly would expose machine state and complicate ABI, lifetime and cross-target proof obligations. Bounded memory interfaces and internal state allow portable contracts with ordinary calls and shared scalar oracles. Packing and layout conversion can cost more than a native kernel saves on small inputs. This design permits scalar or earlier SIMD lowering for those cases when the selected path satisfies the same contract. Add later forms once their numerical, state and effect models are adequate for the intended claims.

## References

- [Arm A-profile architecture reference](https://developer.arm.com/documentation/ddi0487/latest/) · [Arm C Language Extensions](https://arm-software.github.io/acle/main/acle.html) · [Pinned AAPCS64](https://github.com/ARM-software/abi-aa/blob/daa7a94ca55973736c0e434a67a6e4bbcd35d7fa/aapcs64/aapcs64.rst)
- [Linux v6.12 arm64 HWCAPs](https://github.com/torvalds/linux/blob/v6.12/Documentation/arch/arm64/elf_hwcaps.rst) · [SVE ABI](https://github.com/torvalds/linux/blob/v6.12/Documentation/arch/arm64/sve.rst) · [SME ABI](https://github.com/torvalds/linux/blob/v6.12/Documentation/arch/arm64/sme.rst)
- [Intel instruction reference](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html) · [Pinned Intel XED tables](https://github.com/intelxed/xed/tree/65b44abb914477fa25fbe78f0dcc6abd4d6586f1/datafiles) · [Linux v6.12 x86 extended state](https://github.com/torvalds/linux/blob/v6.12/Documentation/arch/x86/xstate.rst)
