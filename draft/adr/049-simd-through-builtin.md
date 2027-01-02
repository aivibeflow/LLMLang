# ADR-049 — Portable SIMD, native vector and matrix intrinsics

- **Status** — Accepted design
- **Source decisions** — [ADR-049](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/049-simd-through-builtin.md) · [ADR-051](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/051-verify-sse-intrinsics.md) · [ADR-055](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/055-neon-sve-amx-sme-vnni.md)
- **Scope** — SIMD library operations, native vector and matrix instruction contracts, and dispatch.

## Decision

### Language, library, and toolchain responsibilities

| Layer | Responsibility |
| --- | --- |
| Language component | Defines and type-checks fixed-width vector values. Existing call syntax is sufficient for operations on them. |
| `libm` package | Exposes the portable fixed-width vector operations, including the block loads and stores used to compose numeric kernels. |
| Toolchain | Checks ownership, resolves exact bindings and contracts, lowers operations for the build profile, and records verification evidence. |

Use `libm::simd_add_sat_u8x16` for byte saturation. Its LLMLang body emits `PADDUSB` through the register assembly form.

```mermaid
flowchart LR
    U["User package"] -->|ordinary interface call| S["libm SIMD function"]
    S -->|array and lane operations| L["LLMLang operations"]
    S -->|optional features| D["Explicit CPU dispatch"]
    D -->|available| X["Register assembly"]
    D -->|unavailable| R["Baseline implementation"]
    S --> E["SPG obligations and native assumptions"]
```

The same executable selects optional instructions at runtime. Block
borrows and array copies specify the exact memory extent in source.

### Vector values and versioning

The canonical type spelling is `Vector<T,N>`, with no spaces between type arguments in stored signatures. A concrete type identifies the scalar lane type `T` and the lane count `N`, written as a positive decimal literal without leading zeros. The first language component admits `Vector<U8,16>`, `Vector<I16,8>`, and `Vector<I32,4>`. These are distinct types. Each value contains exactly `N` initialized lanes indexed from zero. Each lane follows the value semantics of its scalar type.

The compiler recognizes these three concrete forms. The change requires neither general compile-time value parameters nor user-defined generic functions. Concrete wrappers use existing signature and implementation records. The canonical vector type participates in signature and implementation identity under the owning language version and component registry. LLMLang `1.5.7.0.0` registers the fixed-width constructor in the type-system component and reuses the existing SPG table layouts. The generic collection descriptor `Vector<T>` keeps its existing meaning in generic builtin signatures.

The first edition permits local vector values and concrete parameters and results in ordinary LLMLang calls within one compatible build. The backend controls register placement, spills, and internal calling conventions. Stable foreign ABI, vector fields in native-layout structures, and byte-level reinterpretation require separate layout and interoperability rules. Typed loads and stores define lane order through the sequence of scalar elements in memory.

### Portable operation contracts

The table gives operation families. The first implementation exposes concrete typed interfaces for each admitted shape. Each vector parameter and result in an operation has the specified shape.

| Family | Shapes | Semantics |
| --- | --- | --- |
| `splat(value)` | All three shapes | Copy a scalar of the lane type to every lane. |
| `add_wrap(a, b)` | All three shapes | Add corresponding lanes modulo `2^w`, where `w` is the scalar width. Interpret the result in the original lane type. |
| `add_sat(a, b)` | `U8×16`, `I16×8` | Compute each mathematical integer sum and clamp it to `[0, 255]` or `[-32768, 32767]` respectively. |
| `shuffle(value, control)` | `I32×4` | `control` is a `U8`. Output lane `i` is input lane `(control >> (2*i)) & 3`. All controls are valid. Repeated selectors duplicate lanes, and `0x1b` reverses the lanes. |
| `load(source)`, `store(destination, value)` | All three shapes | Read or write one complete block in lane order. Each block contains exactly `N` scalar elements. A store takes a mutable borrow and returns no data. |

The corresponding canonical parameter types are `ReadBlock<T,N>` and
`WriteBlock<T,N>`. They represent shared and exclusive borrows,
respectively, of exactly `N` initialized consecutive scalars. The three
admitted shapes are the same as for `Vector<T,N>`. The native backend
lowers these types to Rust references to fixed-size arrays and checks the
source borrow using the Rust type and borrow checker. A store returns
`Unit`. Block borrows are limited to callable parameters. For example,
`&[U8; 16]` illustrates a readable block and `&mut [U8; 16]`
illustrates a writable block.

Loads and stores access exactly the designated elements under existing aliasing and synchronization rules. Scalar alignment suffices, including for addresses unaligned to 16 bytes. Selection of an aligned XMM instruction requires evidence of the stronger alignment. Raw pointer, masked, volatile, and atomic accesses are separate operations.

A slice kernel computes the largest multiple of `N` within the slice length, processes that prefix in full blocks, and applies the same scalar operation to the remaining elements. A shorter slice takes the scalar path. An empty slice performs zero accesses. A multi-buffer kernel establishes each required length and borrow before forming block views. Neither path reads or writes beyond its view, including when the final element is adjacent to a page boundary.

The portable saturation wrapper takes two vectors and returns one. The
following signature and body illustrate the normal bound call from
`libm` to `builtin`. The package stores these as SPG records.

```text
(a: Vector<U8,16>, b: Vector<U8,16>) -> Vector<U8,16>
```

```text
{
    asm_xmm_v128("paddusb {dst}, {src}", a, b)
}
```

Arithmetic and shuffle operations are pure. If two byte blocks contain 250 and 10 in the same lane, `add_sat` places 255 there and `add_wrap` places 4 there. Existing checked scalar arithmetic retains its own semantics.

### Call resolution, contracts, and evidence

1. Resolve the ordinary `libm` interface under the caller's dependency version and build target. Record the selected implementation, required contract, and binding in the caller-scoped compatibility obligation.
2. Check the concrete vector shape and memory operand type. Loads read one block through a shared borrow. Stores write one block through an exclusive borrow.
3. Retain call edges and contract digests through inlining. Scope artifact reuse to the implementations and runtime sources used by lowering, the language and compiler definitions, and the target.
4. Record CPU queries and register assembly as scoped `ASSUMED` boundaries. General vector and borrow proofs remain open. A missing required proof remains unsupported and blocks publication under the existing policy.

### Target features and lowering

The first build baseline targets `x86_64`, where SSE2 is part of the architecture baseline. Lowering is eligible when the execution profile supports use and preservation of XMM state. The same instruction selection applies across supported OS targets that meet these conditions. An OS target supplies its ABI and build environment. The current Rust emitter targets `x86_64-unknown-linux-gnu`, so the initial implementation and execution checks use that target.

The Rust emitter lowers admitted assembly templates and fixed-width array conversions. The LLMLang bodies implement optional CPU dispatch. Typed block borrows supply the extent and scalar alignment for memory operations. An emulation path can use earlier SIMD instructions, general-purpose scalar instructions, or a combination of both. It must satisfy the same contract as the native path.

| Operation | Representative SSE2 lowering |
| --- | --- |
| Wrapping addition on `U8×16`, `I16×8`, or `I32×4` | `PADDB`, `PADDW`, or `PADDD` using XMM operands |
| Saturating addition on `U8×16` or `I16×8` | `PADDUSB` or `PADDSW` using XMM operands |
| Four-lane shuffle with a compile-time constant control | `PSHUFD` with an immediate byte |
| Four-lane shuffle with a runtime control | An equivalent instruction sequence or scalar expansion |
| Full-block load or store with scalar alignment | An unaligned 128-bit access such as `MOVDQU` where applicable |

Inlining a shuffle with a known control exposes the lane indices to
the native optimizer. Dynamic controls use lane selection.

The portable contract permits equivalent sequences, fused memory operands, and constant folding. Assess optimized code through the ordinary library interface so that extra calls or spills are visible in the acceptance fixtures.

Package bindings and the selected function retain their `arch` and `os` fields. A SIMD provider valid across supported OS targets can use an architecture-only binding such as `arch = "x86_64", os = ""`. The toolchain resolves each binding against the concrete build target. CPU features belong to the build profile. Cross-compilation derives them from the requested profile and requires the generated artifact to run within its declared baseline.

### SSE intrinsic coverage

| Library interface | Signature shape | Contract and emulation |
| --- | --- | --- |
| `libm::simd_shufps_bits_i32x4` | `(I32×4, I32×4, U8) -> I32×4` | Select low two result lanes from the first input and high two from the second. Use the two-bit selector at each result position. Preserve all bits. Constant control uses SSE `SHUFPS` or an equivalent packed instruction. Dynamic control uses lane selection. |
| `libm::simd_haddpd_bits_i32x4` | `(I32×4, I32×4) -> I32×4` | Each input carries two binary64 values as low word then high word. Add the two values of each input. Return the first sum followed by the second. Use nearest-even rounding, gradual underflow, and positive canonical quiet NaN `0x7ff8000000000000`. Preserve the caller's floating-point environment. SSE3 `HADDPD` and SSE2 unpack plus packed addition implement the same rule. |
| `libm::simd_pshufb_u8x16` | `(U8×16, U8×16) -> U8×16` | Zero each output with high control bit set. Otherwise select using the low four bits. Dispatch to SSSE3 `PSHUFB` or scalar selection. |
| `libm::simd_mul_wrap_i32x4` | `(I32×4, I32×4) -> I32×4` | Multiply corresponding lanes modulo 2³². Dispatch to SSE4.1 `PMULLD` or scalar wrapping multiplication. |
| `libm::simd_crc32c_u32` | `(U32, U32) -> U32` | Update the accumulator with the word from its least significant byte. Use reflected Castagnoli polynomial `0x82f63b78` without initial or final complement. Dispatch to SSE4.2 `CRC32` or bitwise reduction. |

The `libm::simd_extrq_u64` LLMLang function takes a `U64` word, a
`U8` index, and a `U8` length and returns the field in the low bits
of a `U64`. It uses the low six bits of the index and length, treats
zero length as 64, and clamps the width to the remaining bits.
It branches on `cpu_supports("sse4a")` and uses a shift and mask on the
fallback path.

On Linux x86-64, a SIMD edition supports `cpu_supports(feature) -> Bool`.
The argument is one of the case-sensitive string literals `"sse2"`,
`"sse3"`, `"ssse3"`, `"sse4.1"`, `"sse4.2"`, `"sse4a"`, or `"f16c"`.
SSE2 is guaranteed by the target. For other features the result is
read from the process-wide, thread-safe CPUID cache. In particular,
SSE4a is bit 6 of ECX in extended leaf `0x80000001` and is
unavailable if that leaf is absent. Other feature names and nonliteral
arguments are rejected.

The F16C query requires CPUID support for F16C, AVX, XSAVE and OSXSAVE,
and checks XCR0 for XMM and YMM state. Callers establish support before
using `asm_xmm_f16c(template, value)`. The admitted templates are
`"vcvtph2ps"` (F16 to F32), `"vcvtps2ph"` (F32 to F16), and
`"vcvtph2ps; sqrtss; vcvtps2ph"` (F16 to F16). The library removes NaNs
before invoking a template and handles negative square-root inputs by
bits. The widening template takes non-NaN, non-subnormal inputs for
portable behavior with denormal-input modes. Narrowing and square root
use nearest-even rounding with gradual
underflow and masked exceptions, restoring MXCSR on return.

The Linux x86-64 form `asm_xmm_u64(template, dst, src) -> U64` places
both operands in the low halves of XMM registers. The upper halves are
zero, `dst` is read and written, and `src` is read. The literal
Intel-syntax templates are `"pxor {dst}, {src}"` and
`"extrq {dst}, {src}"`. They preserve flags and require no memory
operands or stack access. The expression executes the instruction
directly and returns the low half of `dst`. `PXOR` uses baseline SSE2.
Before executing `EXTRQ`, the caller must establish SSE4a support and
construct a valid control. The low six bits encode the width, with zero
denoting 64, and bits 8 through 13 encode the index. The caller must
clear the other bits and ensure the index plus the width is at most 64.
Verification records the feature query and assembly as scoped native
assumptions.

For packed arithmetic, `asm_xmm_v128(template, dst, src)` follows the
same register and effect rules and returns the full destination vector.
Both inputs and the result have the vector type selected by the literal
template. The forms `"paddb {dst}, {src}"` and
`"paddusb {dst}, {src}"` use `Vector<U8,16>`.
The forms `"paddw {dst}, {src}"` and `"paddsw {dst}, {src}"` use
`Vector<I16,8>`. The form `"paddd {dst}, {src}"` uses `Vector<I32,4>`.
All five forms run on baseline SSE2. `libm` implements its wrapping and
saturating additions through these insertions.

The vector form also accepts `"pshufb {dst}, {src}"` for `Vector<U8,16>`
and `"pmulld {dst}, {src}"` for `Vector<I32,4>`. The form
`asm_reg_u32("crc32 {dst:e}, {src:e}", dst, src) -> U32` uses two 32-bit
general-purpose registers and returns the updated destination.
The inserts execute directly. The `libm` callers guard them with
`cpu_supports("ssse3")`, `cpu_supports("sse4.1")`, and
`cpu_supports("sse4.2")`, respectively. The fallback paths use LLMLang
byte selection, per-lane multiplication reduced modulo 2³², and
bitwise Castagnoli reduction.

Splats and block transfers use `vector_from_array` and `vector_to_array`
on the three supported concrete array shapes. The conversions preserve
lane order and values. A load copies its shared array and a store
assigns an entire array through its exclusive borrow. The shuffle
bodies select lanes using the control byte, and the backend can emit
a packed shuffle when the control is constant.

For vectors carrying two binary64 values as `Vector<I32,4>`, the
register form admits `unpcklpd`, `unpckhpd`, `addpd`, and `haddpd`
with the same operand spelling. The addition forms save and restore
MXCSR around the instruction and use nearest-even rounding with
gradual underflow and masked exceptions. The library guards
`HADDPD` with `cpu_supports("sse3")` and uses unpack plus `ADDPD`
on baseline SSE2. Both result lanes are canonicalized in LLMLang.

Additional forms require individual contracts and equivalent emulation.
The remaining inventory includes floating-point masks and arithmetic,
packing and conversions, and special memory or ordering operations.
The compiler pins the current Linux x86-64 baseline to SSE2 and uses the
OS ABI's XMM support. It caches individually detected optional CPUID
features with atomic initialization. The SSE4a instruction appears in the
explicitly guarded branch of the LLMLang body.
[Published SIMD bindings](../packages/libm/README.md#fixed-width-simd)

### One binary for multiple CPU generations

Build one executable for a declared minimum feature set. Include both the native and emulated implementations of each reachable intrinsic whose native instruction requires an optional feature. The LLMLang body owns the choice. Users call the same typed interface and receive the same contract regardless of which implementation runs. An absent optional CPU feature selects emulation. On a profile that guarantees the native feature, the compiler may fold the check and omit the redundant path.

1. Generate startup code, the feature check, and baseline emulation using the declared minimum feature set. Isolate native implementations with function-level target features. A build-machine setting such as `target-cpu=native` is unsuitable for an artifact intended to run on the declared baseline.
2. Detect the exact required feature and any execution-state prerequisites before entering the native implementation. Check feature bits individually rather than using an inferred SSE version or CPU vendor. Cache detected features once per execution context where those guarantees remain valid. Use thread-safe initialization when caching results shared by threads.
3. When native execution is unavailable, emulate the intrinsic with instructions guaranteed by the baseline or with additional instructions whose availability has already been established. Emulation preserves all observable results, memory accesses, and effects specified by the contract. For `PSHUFB` on 16-byte vectors, for example, each output byte is zero when the high bit of its control byte is set. Otherwise it is the input byte indexed by the low four control bits. Baseline code can compute the same mapping without executing `PSHUFB`.
4. The compiler may move dispatch to the entry of a whole kernel or cache the selected implementation pointer. A kernel-level transformation must preserve the intrinsic contract and keep the guard in force for the whole specialized path. Inlining and link-time optimization must keep optional instructions out of all paths reachable on the baseline.

SSE and SSE2 are guaranteed in the initial x86-64 build baseline. Exercising emulation for later extensions does not require changing that minimum. A supported profile with an earlier baseline would use the same selection and emulation rules for any features it lacks. The package binds to one implementation and contract. Native and emulated variants remain internal to the generated artifact. Verification evidence covers every reachable variant and the feature guard that controls entry to it.

### MMX compatibility

Defer MMX until a supported legacy execution profile or a concrete interoperability need justifies it. A 64-bit vector value or a partial block establishes no required register class. Modern x86 profiles can use XMM or scalar operations as appropriate.

A future MMX profile must guarantee the feature and register any architecture-specific primitives in `builtin`. Keep the work within a compiler-owned leaf region. MMX aliases the x87 registers and changes x87 tag state. Emit `EMMS` after the last MMX use, before subsequent x87 instructions or transfer back to ordinary ABI code. Every exit must satisfy this requirement. Start with leaf code without callbacks or unwinding. Inspect the emitted register class and cleanup and exercise x87 immediately after the region on a matching target.

### Follow-up semantics

Additional portable operations for floating-point vectors, masks and selection, saturating conversions, and reductions need their own contracts. Floating-point SIMD must specify rounding, subnormals, NaNs, and signed zero consistently with the scalar formats. Reductions also require a specified order or an explicit set of allowed results. The native extrema study illustrates why a hardware minimum or maximum instruction alone leaves observable cases underspecified.

## Alternatives and consequences

| Alternative | Trade-off |
| --- | --- |
| Ordinary arrays and scalar loops with autovectorization | Reuses existing representations and keeps the language smaller. Saturation, shuffles, bounds checks, and aliasing can inhibit vector code generation. Scalar algorithms remain useful as an independent oracle. |
| Array-shaped builtin arguments with vector lowering inside each call | Suits whole-buffer operations and avoids a new source value type. Composing small operations depends on eliminating intermediate array representations. |
| SSE and MMX opcodes as language expressions | Gives direct control and couples ordinary source, target checks, and proof models to one architecture. |
| Fixed-width language values and portable functions over `builtin` | Enables explicit composition and confines raw instruction access. It adds type validation, lowering, and contract work for each supported shape. |

The decision uses a versioned vector type component and a backend path that can keep common kernels in registers across library calls. Intrinsic-local emulation and feature dispatch add implementation and validation work for each optional extension. Both paths implement the same contract. Each operating system and architecture still needs a supported build profile.

## Implementation and acceptance criteria

1. Round-trip canonical signatures for the three concrete shapes. Reject unsupported shapes and noncanonical counts. Read older language editions under their original definitions.
2. Exercise calls through `libm` and the typed `builtin` interfaces. Reject raw references from other packages, including imported and unbound bodies. Check unsupported shapes, wrong contract hashes, and missing registry entries.
3. Compare scalar and SSE2 lowering against an independent scalar oracle at unoptimized and optimized settings on the initial Linux x86-64 test target. Exhaust every byte pair for wrapping and saturation. Cover signed boundary cases, independently varying lanes, and all 256 shuffle controls.
4. Cover lengths 0, 1, `N-1`, `N`, `N+1`, and multiple blocks plus a tail. Test all offsets modulo 16 reachable with scalar alignment. Check sentinel bytes and test at a guard page for accesses beyond the declared block.
5. Disassemble representative optimized kernels called through the public API. Confirm XMM `PADDUSB` or an equivalent packed sequence, constant-control `PSHUFD` or an equivalent shuffle, and valid unaligned accesses. Check baseline feature use and verify that the optimized fixtures have no per-block wrapper calls.
6. Compare SPG and primitive evidence before and after inlining. Change provider, contract, and effective feature inputs and verify reuse is scoped accordingly. Exercise the existing publication rule with a required proof that the verifier cannot model.
7. Validate the intrinsic inventory for SSE, SSE2, SSE3, SSSE3, SSE4.1, SSE4.2, and SSE4a. For each extension, test representative intrinsics and confirm that each published form has a registered contract, a native lowering, and coverage of its emulation on baselines where the native feature is optional.
8. Run the same artifact with optional extensions available and masked off using CPU models or physical targets that support the chosen baseline. Assert which implementation ran and compare results and observable effects against an independent reference. For SSE4a, use a feature configuration independent of SSE4.1 and SSE4.2. Audit baseline paths and feature guards in optimized artifacts, including when link-time optimization is enabled.
9. Measure aligned and unaligned buffers, short buffers, and tails against the scalar path. Record processor, compiler version, feature set, optimization flags, buffer sizes, and measurement spread. Treat results as evidence for those fixtures and profiles.

The native MCP test executes generated package code on the host and in
QEMU with optional features enabled and masked. It checks all shuffle
controls, exact block transfers against guard pages, and restoration of
MXCSR after horizontal addition. It disassembles optimized kernels and
exercises the required-proof rejection path. The standalone runtime
fixture checks CPU detection and retains the reference buffer benchmark.

[Runtime fixture](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/build/server/tests/simd_native.py) · [MCP interface test](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/build/server/tests/native_build_e2e.py)

A local buffer measurement used an Intel Xeon Platinum 8573C with
optional feature mask `0x1e`, Rust 1.85.1 and LLVM 19.1.7, release
optimization and fat LTO. Each row reports nanoseconds per call as
median [minimum, maximum] of five batches of 10,000 calls. Offset zero
is 16-byte aligned. The compiler may autovectorize the Rust scalar
reference, and cloud scheduling affects the spread. These are local
fixture results.

| Bytes | Offset | Explicit SIMD | Scalar reference |
| --- | --- | --- | --- |
| 15 | 0 | 7.1 [6.0, 168.1] | 6.0 [5.5, 8.7] |
| 15 | 1 | 6.7 [6.0, 10.9] | 6.4 [5.7, 22.3] |
| 17 | 0 | 3.6 [3.6, 6.4] | 3.7 [3.5, 3.7] |
| 17 | 1 | 3.6 [3.6, 3.6] | 4.0 [3.7, 5.9] |
| 127 | 0 | 9.5 [8.3, 120.3] | 8.4 [8.4, 9.9] |
| 127 | 1 | 9.2 [9.0, 11.2] | 8.7 [7.9, 68.5] |
| 4096 | 0 | 113.4 [110.4, 144.9] | 106.5 [90.8, 188.5] |
| 4096 | 1 | 144.9 [116.7, 169.1] | 111.0 [101.7, 131.2] |

Run the fixture with `--benchmark` to repeat the measurement and
`--qemu qemu-x86_64` to exercise the explicit CPU configurations.

## SSE and AVX admission

### Decision

#### Coverage unit and admission

Track each instruction form, including register and memory sources, operand and address widths, immediates, scalar and packed variants, implicit inputs and outputs, relevant execution modes, and alternate encodings where their behavior or feature requirements differ. Mnemonics in the coverage matrix group obligations for review. Every applicable decoded form gets its own evidence. Generate the form inventory from the pinned ISA encoding sources in the appendix and reconcile it with the vendor instruction descriptions. Resolve aliases and feature tags before treating two rows as the same form.

Each inventory entry must associate the decoded form and required capability with applicable rule IDs from this ADR, a semantic contract or an explicit outstanding contract, and the intended `builtin` interface if any. Distinguish forms available in the supported target profiles, forms whose required semantics or equivalent emulation are still open, and legacy forms which need a future execution profile. Report partial coverage explicitly while forms remain open. Claim full coverage only when every form is accounted for and every form in the declared availability scope has all required evidence.

Only the `builtin` package may reference the raw primitive. Register a form for a multi-generation profile once its contract and both applicable paths exist. A native form requiring unavailable privilege, device behavior, or processor state stays unavailable on a profile until the operation has contract-preserving emulation for that profile. A distinctly specified portable operation may expose a narrower set of observations, such as a prefetch hint with no functional effect. Its interface and evidence identify that contract.

Acceptance establishes the per-encoding, per-property verification standard. It does not admit an unverified form or assert that SSE, AVX, or any extension is fully implemented or verified. Required missing evidence blocks the particular form and claim; open forms outside that claim remain open.

#### Common verification obligations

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

#### Instruction-family obligations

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

#### Proof and validation routes

- Use bit-vector SMT for finite integer, mask, selector, flag and layout semantics. Prove absence of a counterexample under the stated preconditions. Retain the obligation, exact solver identity and result. Check a proof certificate where the route supports it. A counterexample must replay against the modeled implementation. A timeout, unmodeled operation, or inconclusive query leaves the obligation open.
- Use bit-precise floating-point semantics and explicit exception and control-state transitions where required. Use an interval or integer error-bound proof for approximations when a floating-point solver cannot express the full bound directly. NaN payloads and ISA-specific edge cases need dedicated bit-level rules if the numeric model abstracts them.
- Use ownership and memory proofs for extents, aliasing, frame conditions, and loop partitioning. Use a concurrent event model and refinement for affected ordering or publication guarantees. A sequential byte model is suitable for sequential properties, including a single load or store footprint.
- Prove dispatch under both feature outcomes and support profile changes, caches and concurrency. A cached positive result is valid only where the capability remains guaranteed across thread migration or changes to the execution context. If that premise is unavailable, recheck in the relevant context or use the baseline path. Prove thread-safe initialization and pointer publication.
- Validate optimized IR where its rules and attributes are modeled. For a linked-code claim, decode the actual executable including reachable startup, helpers, indirect branch targets, dispatch, and native and emulated paths. Track the intersection of feature guarantees at each control-flow join and check the requirements of each reachable instruction. Use actual code bytes and the pinned decoder and ISA model. Record dynamic code and callees outside modeled reachability as scoped assumptions or incomplete coverage. A report from a disassembler alone is structural evidence.
- Run differential and regression tests against independent oracles, including feature-enabled and feature-masked executions of the same artifact. Include boundary immediates and lane values, alignment, guard pages, fault paths, concurrent litmus cases where defined, floating-point edge cases and negative controls that break a guard or alter a lane, flag, access width or ordering. Tests supply observed evidence for the tested executions.

#### AVX feature and execution-state obligations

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

#### AVX form-specific obligations

- **Lane and register semantics (A, B, R).** Model all observed XMM, YMM, ZMM and opmask bits. Prove which lanes and upper bits are copied, preserved or zeroed for the exact legacy, VEX or EVEX encoding. Test lane group boundaries independently of vector width. A proof of the public lane values still requires an internal frame check for any upper bits live across the lowering.
- **Predication (A, B, F, M, R as applicable).** Derive the effective mask from the encoding and lane count. An EVEX form with an optional writemask interprets the unmasked encoding as all lanes active. A public zero mask therefore needs an actual zero-valued mask in a permitted mask register or an equivalent sequence. Prove the passthrough for merging forms and zero for zeroing forms. Prove inactive-lane behavior for floating-point exceptions, memory effects, and any result-mask bits under the specific form.
- **Memory (M, with O and R where applicable).** Prove the address, width, rights, and effect of each required access. Distinguish full-vector, scalar broadcast, and compacted memory operands. For compress and expand memory forms, prove the selected elements map in lane order to the contiguous prefix of length equal to the mask population count. Where the encoding suppresses masked accesses, prove both paths lack even a widened read, write, or fault from an inactive element. For VSIB gather and scatter, model index width and interpretation, scale, duplicate addresses, the architectural ordering constraints, and permitted partial effects and progress-mask updates on fault and restart. An all-zero mask leaves form, feature, and other applicable validity checks in force. Portable full-block wrappers still require the entire valid block.
- **Floating point (F, R).** Model the exact formats, operand order and one rounding step for fused multiply-add. Check the interpretation of embedded rounding, suppression of exceptions, and MXCSR for the allowed encoding and operand combinations. Preserve the specified state on every exit. Floating-point edge behavior and approximation bounds remain obligations of the particular contract.

#### Worked property obligations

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

#### Evidence and guarantees presented to users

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

#### Implementation and acceptance

1. Reconcile the complete instruction-form inventory against both vendor manuals and the pinned decoder tables. Check that every scoped form has an explicit coverage outcome and every admitted form has its applicable obligation set, contract and implementation paths.
2. Require representative all-input checks for each family and run the assigned obligations for every admitted form. Exercise both operand paths and all legal selector domains. Include negative controls that make each verifier route detect a meaningful mismatch.
3. Validate one x86-64 baseline artifact with native feature sets and with optional features masked. Include AMD SSE4a independently of Intel SSE4.1 and SSE4.2. Test actual path selection and compare all modeled observations. Audit the linked baseline and dispatch after optimization and LTO.
4. Verify reporting at the source, IR and linked-code boundaries. A changed provider, guard, model, feature set or code digest must prevent reuse of affected proof evidence. Exercise failed, unsupported, timed-out, assumed and checked outcomes.
5. Report coverage by extension, form and guarantee. A published operation gets claims only for its verified profile and paths. A catalog entry awaiting implementation, a model or emulation remains explicitly open.
6. For AVX through AVX-512, run the same linked SSE2-baseline artifact with AVX masked off, with AVX only, with AVX2, and with AVX-512F with and without the subsets required by the exercised forms. Include BW without VL and VL without BW to distinguish the two guards on EVEX.256 `VPADDUSB`. Record the executed path and use execution environments that enforce the selected capabilities.
7. Exercise missing CPUID leaves and subleaves, missing OSXSAVE, each missing XCR0 bit required by the relevant gate, and independent FMA3 and F16C bits. In detector model or stub tests, assert that an unavailable query is never executed and the proper fallback is chosen. Report those results separately from executions that enforce the OS-state restrictions. Include negative controls that remove a feature or state check or leak an optional instruction past a join or into baseline code.
8. Exercise zero, all-one, single-bit, and alternating masks, passthrough and zeroing, cross-group permutations, overflow and saturation, and scalar-aligned 32- and 64-byte block boundaries at guard pages. For admitted masked memory or indexed forms, verify inactive addresses, active faults and permitted partial progress where applicable. Include negative controls for an unmasked zero-mask encoding, a lane-local substitute for `VPERMD`, and an unconditional read before a masked blend.

### Alternatives and consequences

A per-mnemonic smoke test can catch API and encoding mistakes. Per-form refinement adds operand, effect and feature coverage that a smoke test cannot establish. One native trust assumption for the whole catalog would reduce bookkeeping but would conceal which clauses or paths were checked. Property-scoped reports preserve reuse while allowing exact assumptions to be discharged as validators improve. The cost is maintaining form-specific specifications, evidence and profile dependencies.

### Instruction inventory and verification matrix

#### SSE and related legacy forms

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

#### AVX through AVX-512 forms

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

## Arm and matrix intrinsics

### Decision

#### Interface and execution boundaries

Use ordinary typed `builtin` interfaces with registered `source_operation` contracts and exact package bindings. `libm` may wrap the portable operations. Only `builtin` bodies reference raw primitives. Use little-endian Linux AArch64 and Linux x86-64 as the initial target profiles. Each artifact retains its declared baseline and a contract-preserving fallback, with optional encodings confined to guarded code. This decision establishes target and operation contracts; it does not assert that any native provider is implemented or qualified.

The AArch64 provider reuses the admitted fixed-width `Vector<T,N>`, `ReadBlock<T,N>`, and `WriteBlock<T,N>` forms, including `Vector<U8,16>`, `Vector<I16,8>`, and `Vector<I32,4>`. SVE kernels take bounded borrowed memory views. Scalable vectors and predicates stay internal to lowering, and the operation's result is independent of the execution vector length. AMX tile configuration and data, SME streaming state and ZA, and any later SME2 ZT0 state are internal to compiler-owned regions. Call boundaries carry ordinary values or borrowed storage under the baseline ABI. This decision reuses the existing signature, binding, and evidence records.

#### Initial operation contracts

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

#### Matrix layouts and state transitions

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

#### Dispatch and execution context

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

#### Instruction-form inventory and verification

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

### Acceptance

1. Verify the typed wrapper paths and exact registry binding. Reconcile every scoped encoding with the vendor inventory and record the concrete coverage outcome for every form.
2. Use independent scalar oracles for all initial operations. Exercise signed extrema, unsigned values above 127, saturation before narrowing, intermediate overflow and mask edge patterns. Include negative controls for signedness swaps, premature saturation, and replacing a merged lane with zero.
3. Execute one artifact per architecture with optional paths enabled and masked where supported. Test NEON base versus optional dot products, SVE and SME at the minimum, multiple larger and unequal normal and streaming lengths where supported, and matrix tiles with non-square dimensions, strides, and every reduction remainder modulo four. Exercise denied AMX permission, the configured signal stack policy, absent AMX subfeatures, and independent VNNI variants. Report simulated feature and state cases separately from enforced executions.
4. Use guard pages and sentinels for zero lengths, short vectors, strides, matrix padding and tails. Verify that inactive or padded caller addresses are untouched. Exercise model-defined first-fault and restart cases when those forms are admitted.
5. Validate baseline and native linked paths after optimization and LTO. Check that prohibited setup effects, unavailable per-thread state, or an unestablished AMX first-use premise select an admissible fallback before caller-visible writes or leave the provider unsupported. Include negative controls for optional instructions moved before checks, stale length or permission reuse, wrong tile layout, skipped tile release, and SME return with the wrong streaming or ZA state. Test ABI preservation, and exercise signal and context-switch coverage for every such guarantee reported.

### Alternatives and consequences

Publishing scalable vectors, tiles and ZA values directly would expose machine state and complicate ABI, lifetime and cross-target proof obligations. Bounded memory interfaces and internal state allow portable contracts with ordinary calls and shared scalar oracles. Packing and layout conversion can cost more than a native kernel saves on small inputs. This design permits scalar or earlier SIMD lowering for those cases when the selected path satisfies the same contract. Add later forms once their numerical, state and effect models are adequate for the intended claims.

### References

- [Arm A-profile architecture reference](https://developer.arm.com/documentation/ddi0487/latest/) · [Arm C Language Extensions](https://arm-software.github.io/acle/main/acle.html) · [Pinned AAPCS64](https://github.com/ARM-software/abi-aa/blob/daa7a94ca55973736c0e434a67a6e4bbcd35d7fa/aapcs64/aapcs64.rst)
- [Linux v6.12 arm64 HWCAPs](https://github.com/torvalds/linux/blob/v6.12/Documentation/arch/arm64/elf_hwcaps.rst) · [SVE ABI](https://github.com/torvalds/linux/blob/v6.12/Documentation/arch/arm64/sve.rst) · [SME ABI](https://github.com/torvalds/linux/blob/v6.12/Documentation/arch/arm64/sme.rst)
- [Intel instruction reference](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html) · [Pinned Intel XED tables](https://github.com/intelxed/xed/tree/65b44abb914477fa25fbe78f0dcc6abd4d6586f1/datafiles) · [Linux v6.12 x86 extended state](https://github.com/torvalds/linux/blob/v6.12/Documentation/arch/x86/xstate.rst)
