# ADR-049 — Expose portable SIMD through builtin primitives

- **Status** — Accepted
- **Accepted** — 2026-11-30
- **Date** — 2026-11-30
- **Scope** — Portable SIMD, SSE intrinsics, a proposed AVX through AVX-512 extension, runtime selection with instruction emulation, and conditions for future MMX support
- **Related decisions** — [Exact calls](020-immutable-objects-and-implhash-calls.md) · [Caller-scoped obligations](029-caller-scoped-verification-obligations.md) · [Builtin visibility](034-built-in-function-prefix.md) · [Binding targets](036-canonical-platform-identifiers.md) · [Language components](038-composite-language-version.md) · [Native primitive contracts](040-native-primitive-contracts.md) · [Floating-point formats](043-versioned-binary-floating-point-formats.md) · [x87 extended floating-point type](047-x87-extended-floating-point.md) · [Builtin specialization](045-generic-builtin-interfaces.md)
- **Design sources** — [Provider identity and specialization](../../research/semantic-representation/RT-05/RT-05-GENERIC-PROVIDER-BINDING-2026-11-25.md) · [Backend semantic preservation](../../research/compiler-and-translation/RT-13/RESEARCH-SCENARIO-96-LLVM-UB-POISON-AND-SEMANTIC-PRESERVATION.md) · [Native floating-point extrema](../../research/semantic-representation/RT-05/RT-05-NATIVE-F64-MINMAX-2026-11-25.md) · [Intel instruction reference](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html)

## Context

Kernels for pixels, audio samples, and fixed-width integer buffers often apply the same operation to independent elements. SSE2 can perform several of those operations in one XMM instruction. Packed addition with unsigned saturation, for example, clamps each of sixteen byte sums independently. A scalar loop can express the same arithmetic, but selection of the packed instruction depends on whether the backend recognizes the pattern.

The accepted builtin visibility rule reserves direct references and calls to compiler primitives for bodies owned by the `builtin` package. The toolchain already checks implementation ownership during ChangeSet validation and package import, including dependency and unbound bodies. SIMD primitives use this existing rule. LLMLang also resolves calls against a package version, exact implementation, and contract before lowering. This lets verification reports identify the implementation and assumptions after inlining. [ADR-034](034-built-in-function-prefix.md)

## Decision

### Language, library, and toolchain responsibilities

| Layer | Responsibility |
| --- | --- |
| Language component | Defines and type-checks fixed-width vector values. Existing call syntax is sufficient for operations on them. |
| `libm` package | Exposes the portable fixed-width vector operations, including the block loads and stores used to compose numeric kernels. |
| `builtin` package | Owns all raw `builtin__simd_*` references and exposes typed wrappers through ordinary package interfaces. |
| Toolchain | Checks ownership, resolves exact bindings and contracts, lowers operations for the build profile, and records verification evidence. |

Use `libm::simd_add_sat_u8x16` and `builtin::simd_add_sat_u8x16` as the qualified names for byte saturation. Any package with a `builtin` dependency can call its typed interfaces under the ordinary binding rules. The raw name `builtin__simd_add_sat_u8x16` denotes a compiler-recognized operation subject to the existing builtin visibility and registered source-operation rules, including when validation reaches an implementation through an exact pin.

```mermaid
flowchart LR
    U["User package"] -->|ordinary interface call| S["libm SIMD function"]
    S -->|ordinary interface call| B["Typed builtin wrapper"]
    U -->|ordinary interface call| B
    B -->|raw builtin__simd operation| C["Toolchain registry and lowering"]
    C --> D["Intrinsic dispatch in one binary"]
    D -->|CPU and OS state permit| X["Native intrinsic implementation"]
    D -->|native path unavailable| R["Emulation using available instructions"]
    C --> E["SPG obligations and primitive evidence"]
```

Both call routes reach the typed wrapper. The same executable contains the implementations needed to run on different CPU generations. The toolchain records the binding and contract even when it inlines the selected intrinsic path.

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
    builtin::simd_add_sat_u8x16(a, b)
}
```

Arithmetic and shuffle operations are pure. If two byte blocks contain 250 and 10 in the same lane, `add_sat` places 255 there and `add_wrap` places 4 there. Existing checked scalar arithmetic retains its own semantics.

### Call resolution, contracts, and evidence

1. Resolve the ordinary interface under the caller's dependency version and build target. Record the exact selected implementation, required contract, and binding in the caller-scoped compatibility obligation. The `libm` wrapper also records its own obligation to the builtin wrapper.
2. Check the typed `builtin` wrapper's exact `ImplHash`, provided contract, raw primitive name, concrete signature, and target against the toolchain registry. Validate vector shapes and memory operands before lowering. Report missing entries and mismatched declarations as unsupported.
3. Use the existing `source_operation` outcome with a registered operation identifier. Its model defines lane results, admissible operands, and effects. Pure operations have empty effect lists. Model the read footprint of a load and the write footprint of a store as one block, including the existing receiver mutation effect for stores. Lowering must preserve both footprints.
4. Retain call edges and contract digests through specialization and inlining. Scope artifact reuse to the implementations and runtime sources consumed by lowering, the language and compiler definitions, the requested target, and its effective feature set. Evidence that depends on these inputs shares that scope.
5. Report native primitive conformance as a scoped `ASSUMED` boundary. A proof route can model pure concrete operations as finite sequences of fixed-width values. Loads and stores require a route that also models the relevant memory and borrow effects. A missing required proof remains unsupported and blocks publication under the existing policy. Differential tests and instruction inspection supply test evidence for the assumed boundary.

### Target features and lowering

The first build baseline targets `x86_64`, where SSE2 is part of the architecture baseline. Lowering is eligible when the execution profile supports use and preservation of XMM state. The same instruction selection applies across supported OS targets that meet these conditions. An OS target supplies its ABI and build environment. The current Rust emitter targets `x86_64-unknown-linux-gnu`, so the initial implementation and execution checks use that target.

The Rust emitter can lower registered primitives through `core::arch::x86_64`. The compiler-generated code is responsible for meeting intrinsic preconditions on target features, memory, and alignment. An emulation path can use earlier SIMD instructions, general-purpose scalar instructions, or a combination of both. It must satisfy the same contract as the native path.

| Operation | Representative SSE2 lowering |
| --- | --- |
| Wrapping addition on `U8×16`, `I16×8`, or `I32×4` | `PADDB`, `PADDW`, or `PADDD` using XMM operands |
| Saturating addition on `U8×16` or `I16×8` | `PADDUSB` or `PADDSW` using XMM operands |
| Four-lane shuffle with a compile-time constant control | `PSHUFD` with an immediate byte |
| Four-lane shuffle with a runtime control | An equivalent instruction sequence or scalar expansion |
| Full-block load or store with scalar alignment | An unaligned 128-bit access such as `MOVDQU` where applicable |

When Rust emission uses an intrinsic with a constant operand, expose a
known selector to that intrinsic as a literal or const argument. Use the
dynamic lowering for other selectors. This preserves the public call
signature for both cases.

The portable contract permits equivalent sequences, fused memory operands, and constant folding. Assess optimized code through the ordinary library interface so that extra calls or spills are visible in the acceptance fixtures.

Package bindings and the selected function retain their `arch` and `os` fields. A SIMD provider valid across supported OS targets can use an architecture-only binding such as `arch = "x86_64", os = ""`. The toolchain still checks the primitive registry against the concrete build target. CPU features belong to the build profile. Cross-compilation derives them from the requested profile and requires the generated artifact to run within its declared baseline.

### SSE intrinsic coverage

Provide registered intrinsics in `builtin` for every SSE extension in the following inventory. SSE4a is an independent AMD extension with its own feature check. Each example identifies one instruction form whose operands and observable behavior the intrinsic catalog must specify.

| Extension | Example intrinsic behavior | Native instruction |
| --- | --- | --- |
| SSE | Select packed single-precision lanes from two operands | `SHUFPS` |
| SSE2 | Add packed unsigned bytes with saturation | `PADDUSB` |
| SSE3 | Add adjacent packed binary64 lanes | `HADDPD` |
| SSSE3 | Shuffle and zero packed bytes according to a byte mask | `PSHUFB` |
| SSE4.1 | Multiply packed 32-bit integers and return the low 32 bits of each result | `PMULLD` |
| SSE4.2 | Update a CRC-32C accumulator | `CRC32` |
| SSE4a | Extract a bit field from the low 64 bits of an XMM value | `EXTRQ` |

`libm 0.5.6` exposes the 15 portable forms above.
`builtin 0.3.1` exposes the same forms and six additional instruction forms.
The typed inventory and exact registry entries are part of
the toolchain. Each row below adds a pure `source_operation` contract.

| Builtin interface | Signature shape | Contract and emulation |
| --- | --- | --- |
| `simd_shufps_bits_i32x4` | `(I32×4, I32×4, U8) -> I32×4` | Select low two result lanes from the first input and high two from the second. Use the two-bit selector at each result position. Preserve all bits. Constant control uses SSE `SHUFPS` or an equivalent packed instruction. Dynamic control uses lane selection. |
| `simd_haddpd_bits_i32x4` | `(I32×4, I32×4) -> I32×4` | Each input carries two binary64 values as low word then high word. Add the two values of each input. Return the first sum followed by the second. Use nearest-even rounding, gradual underflow, and positive canonical quiet NaN `0x7ff8000000000000`. Preserve the caller's floating-point environment. SSE3 `HADDPD` and SSE2 unpack plus packed addition implement the same rule. |
| `simd_pshufb_u8x16` | `(U8×16, U8×16) -> U8×16` | Zero each output with high control bit set. Otherwise select using the low four bits. Dispatch to SSSE3 `PSHUFB` or scalar selection. |
| `simd_mul_wrap_i32x4` | `(I32×4, I32×4) -> I32×4` | Multiply corresponding lanes modulo 2³². Dispatch to SSE4.1 `PMULLD` or scalar wrapping multiplication. |
| `simd_crc32c_u32` | `(U32, U32) -> U32` | Update the accumulator with the word from its least significant byte. Use reflected Castagnoli polynomial `0x82f63b78` without initial or final complement. Dispatch to SSE4.2 `CRC32` or bitwise reduction. |
| `simd_extrq_u64` | `(U64, U8, U8) -> U64` | Use the low six bits of index and length. Length zero denotes 64 bits. Clamp the resulting width to the bits available from the index to bit 63. Extract and shift down into the low bits. Dispatch to SSE4a `EXTRQ` or scalar shift and mask. |
| `simd_try_extrq_u64` | `(U64, U8, U8) -> Option<U64>` | Return `Some(field)` if SSE4a is available, index is below 64, and width is in `1..=64-index`. Otherwise return `None`. |

The `simd_extrq_u64` LLMLang body normalizes the index and length, tries
the hardware primitive, and uses a shift and mask on `None`. The
hardware primitive validates its inputs and checks the cached SSE4a
feature before entering the isolated assembly function. Its contract is
reported as a scoped native assumption.

Additional forms require individual contracts and equivalent emulation.
The remaining inventory includes floating-point masks and arithmetic,
packing and conversions, and special memory or ordering operations.
The compiler pins the current Linux x86-64 baseline to SSE2 and uses the
OS ABI's XMM support. It caches individually detected optional CPUID
features with an atomic initialization. The SSE4a instruction is
isolated in a non-inlined assembler function on stable Rust.
[Typed inventory](../src/server/simd.rs) · [Primitive registry](../src/server/primitive_contracts.json)

### One binary for multiple CPU generations

Build one executable for a declared minimum feature set. Include both the native and emulated implementations of each reachable intrinsic whose native instruction requires an optional feature. The intrinsic owns the choice. Users call the same typed interface and receive the same contract regardless of which implementation runs. An absent optional CPU feature selects emulation. On a profile that guarantees the native feature, the compiler may fold the check and omit the redundant path.

1. Generate startup code, the feature check, and baseline emulation using the declared minimum feature set. Isolate native implementations with function-level target features. A build-machine setting such as `target-cpu=native` is unsuitable for an artifact intended to run on the declared baseline.
2. Detect the exact required feature and any execution-state prerequisites before entering the native implementation. Check feature bits individually rather than using an inferred SSE version or CPU vendor. Cache detected features once per execution context where those guarantees remain valid. Use thread-safe initialization when caching results shared by threads.
3. When native execution is unavailable, emulate the intrinsic with instructions guaranteed by the baseline or with additional instructions whose availability has already been established. Emulation preserves all observable results, memory accesses, and effects specified by the contract. For `PSHUFB` on 16-byte vectors, for example, each output byte is zero when the high bit of its control byte is set. Otherwise it is the input byte indexed by the low four control bits. Baseline code can compute the same mapping without executing `PSHUFB`.
4. The compiler may move dispatch to the entry of a whole kernel or cache the selected implementation pointer. A kernel-level transformation must preserve the intrinsic contract and keep the guard in force for the whole specialized path. Inlining and link-time optimization must keep optional instructions out of all paths reachable on the baseline.

SSE and SSE2 are guaranteed in the initial x86-64 build baseline. Exercising emulation for later extensions does not require changing that minimum. A supported profile with an earlier baseline would use the same selection and emulation rules for any features it lacks. The package binds to one implementation and contract. Native and emulated variants remain internal to the generated artifact. Verification evidence covers every reachable variant and the feature guard that controls entry to it.

### AVX through AVX-512 (proposed extension)

The extension uses the same typed wrappers, exact bindings, and
`source_operation` contracts as SSE. The Linux x86-64 artifact targets
the SSE2 baseline and can execute the AVX, AVX2, or AVX-512 variants that
its execution context permits. The current registered forms remain the
SSE catalog described above. The wider types and new forms below require
implementation and validation before publication.

#### Wide vectors and initial contracts

| Width | Admitted `(T,N)` pairs for `Vector<T,N>`, `ReadBlock<T,N>`, and `WriteBlock<T,N>` |
| --- | --- |
| 256 bits | `(U8,32)`, `(I16,16)`, `(I32,8)` |
| 512 bits | `(U8,64)`, `(I16,32)`, `(I32,16)` |

Register these additional shapes in a subsequent type-system component
version. The canonical spelling and SPG signature representation carry
over. Existing packages retain the shape set of their language version.
Provide `splat`, `add_wrap`, `load`, and `store` for every new shape
and `add_sat` for the `U8` and `I16` shapes. Use the existing concrete
name scheme, such as `libm::simd_add_sat_u8x64` calling
`builtin::simd_add_sat_u8x64`. Loads and stores still access exactly
`N` consecutive initialized scalars in lane order. Scalar alignment
suffices for both widths. A 256-bit full-block move can use VEX
`VMOVUPS` as a bit-preserving transfer under AVX. A 512-bit move can use
EVEX `VMOVDQU32` under AVX-512F. Wrapping and saturating byte and word
addition use AVX2 forms at 256 bits and AVX-512BW forms at 512 bits.
Wrapping dword addition uses AVX2 and AVX-512F forms, respectively.
Elementwise operations can split into guarded narrower operations and
reassemble in lane order. Permutations that cross those boundaries
must preserve the original selectors.

The following pure additions to the `builtin` catalog use only value
operands. Here `T×N` abbreviates `Vector<T,N>`. A mask is an unsigned
integer in which bit `i` controls lane `i`, starting at bit zero.
Every mask value is valid. A zero mask selects no lanes. Native lowering
must preserve that meaning when choosing an EVEX mask register, since
the unmasked encoding executes all lanes.

| Builtin interface | Signature shape | Native register form and feature | Contract and emulation |
| --- | --- | --- | --- |
| `simd_vxorps_bits_i32x8` | `(I32×8, I32×8) -> I32×8` | VEX.256 `VXORPS`, AVX | XOR corresponding 32-bit words. Treat every input as bits, including floating-point NaN encodings. Emulate with two 128-bit XORs or scalar XOR. |
| `simd_permute_i32x8` | `(I32×8, I32×8) -> I32×8` | VEX.256 `VPERMD`, AVX2 | The second vector supplies indices. Output lane `i` selects lane `indices[i] & 7` of the first vector. Selection spans all eight lanes. Emulate by indexing the full input. |
| `simd_mask_add_wrap_i32x16` | `(I32×16, U16, I32×16, I32×16) -> I32×16` | EVEX.512 `VPADDD {k}`, AVX-512F | Arguments are passthrough, mask, left, and right. Add active lanes modulo 2³² and copy the passthrough in inactive lanes. Emulate by per-lane addition and selection. |
| `simd_maskz_add_wrap_i32x16` | `(U16, I32×16, I32×16) -> I32×16` | EVEX.512 `VPADDD {k}{z}`, AVX-512F | Add active lanes modulo 2³² and return zero in inactive lanes. Emulate by per-lane addition and selection. |
| `simd_maskz_add_sat_u8x32` | `(U32, U8×32, U8×32) -> U8×32` | EVEX.256 `VPADDUSB {k}{z}`, AVX-512F + BW + VL | Clamp active lane sums to 255 and return zero in inactive lanes. Emulate by per-lane saturation and selection. |

#### Instruction-form inventory

Use the pinned decoder tables to enumerate VEX and AVX-512 EVEX forms
in the families below. Each entry must identify the exact encoding,
operand kinds and widths, architectural state effects, valid immediate
and modifier combinations, feature predicate, and coverage. Record
which forms have native lowering and equivalent emulation and which
await a contract, a model, or an implementation. The table provides
representative forms. Reconcile the encoding inventory and feature
predicates against the vendor manuals.
[Pinned Intel XED instruction and CPUID tables](https://github.com/intelxed/xed/tree/65b44abb914477fa25fbe78f0dcc6abd4d6586f1/datafiles) · [Intel instruction reference](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html) · [AMD media instructions](https://www.amd.com/content/dam/amd/en/documents/processor-tech-docs/programmer-references/26568.pdf)

| Family or independently detected extension | Representative forms |
| --- | --- |
| AVX | `VADDPS`, `VXORPS`, `VSHUFPS`, `VPERM2F128`, `VMOVUPS`, `VMASKMOVPS`, `VZEROUPPER`, `VZEROALL` |
| AVX2 | YMM `VPADDD`, `VPADDUSB`, `VPSHUFB`, `VPERMD`, `VPSLLVD`, `VPGATHERDD` |
| FMA3 and F16C | VEX `VFMADD132PS`, `VCVTPH2PS`, `VCVTPS2PH` |
| AVX-512F | ZMM `VPADDD`, `VADDPS`, `VPTERNLOGD`, `VPCMPD`, `VCOMPRESSPS`, `VEXPANDPS`, `VPGATHERDD`, `VPSCATTERDD`, `VMOVDQU32`, and `KANDW` |
| AVX-512CD, DQ, BW, VL | `VPCONFLICTD`, `VPMULLQ`, ZMM `VPADDUSB`, and the narrower EVEX `VPADDD` or `VPADDUSB` forms that require VL |
| AVX-512IFMA, VBMI, VBMI2 | `VPMADD52LUQ`, `VPERMB`, `VPSHLDVD` |
| AVX-512VNNI, BITALG, VPOPCNTDQ | `VPDPBUSD`, `VPOPCNTB`, `VPOPCNTD` |
| AVX-512BF16, FP16, VP2INTERSECT | `VCVTNEPS2BF16`, `VADDPH`, `VP2INTERSECTD` |
| AVX-512ER, PF, 4FMAPS, 4VNNIW | `VEXP2PS`, `VGATHERPF0DPS`, `V4FMADDPS`, `VP4DPWSSD` |
| GFNI, VAES, VPCLMULQDQ | VEX and EVEX `VGF2P8AFFINEQB`, `VAESENC`, `VPCLMULQDQ`, with per-form feature checks |

For each permutation specify whether indexing is within each 128-bit
group or across the vector. For instance, VEX.256 `VPSHUFB` takes the
source group from the output position and uses the low four bits of
each selector within that group, with bit 7 selecting zero. VEX.256
`VPERMD` has a different selector domain. Record which destination
lanes and upper register bits are written, preserved, or cleared by
each encoding. Upper-register cleanup such as `VZEROUPPER` belongs
inside a feature-gated compiler-owned region and must preserve all
values live according to the calling convention.

Memory forms need their own footprint and fault rules, including
alignment, broadcast width, inactive lanes, and any partial progress or
restart semantics. A masked store, gather, or scatter may use only
addresses justified by its own contract. Emulation may not read an
inactive address to blend the result later. A full-block borrow still
requires all `N` scalars to exist, even when a separate instruction form
can suppress some accesses. Exposure of masked tails and indexed
memory operations requires separate range, borrow, overlap, and fault
contracts. Floating-point forms require rules for the observable
rounding, subnormals, NaNs, signed zero, exceptions, and approximation
where applicable. A fused multiply-add contract rounds once. An
unfused multiply followed by add cannot serve as its emulation.

#### CPU features and OS state

Read CPUID only for supported leaves and subleaves. On x86-64, AVX
requires the XSAVE, OSXSAVE, and AVX bits in `CPUID.1:ECX[26:28]`.
Execute `XGETBV(0)` only after confirming XSAVE and OSXSAVE. The AVX
path requires `(XCR0 & 0x06) == 0x06` for XMM and upper YMM state.
AVX2 adds `CPUID.7.0:EBX[5]`. VEX FMA3 and F16C use their own bits in
`CPUID.1:ECX[12]` and `[29]`, respectively, with the AVX state check.

For an AVX-512 path, require AVX usability, `AVX512F`
(`CPUID.7.0:EBX[16]`), and `(XCR0 & 0xe6) == 0xe6`. Bits 5, 6, and 7
enable opmask, upper ZMM, and high-16 ZMM state. Check the additional
features for the selected form and any instructions in its helper.
For example, EVEX.256 `VPADDUSB` requires BW and VL
(`CPUID.7.0:EBX[30]` and `[31]`). It needs the AVX-512 state even at
256 bits. Derive VL requirements from the encoding. For example,
scalar EVEX `VADDSS` does not require VL. An AVX2 or AVX-512 CPUID
bit alone provides no OS-state guarantee.

The dispatcher and baseline emulation use the baseline ABI and
instruction set. Pass wide values across the dispatch boundary in
baseline-compatible storage and construct native register values inside
the gated helpers. Each helper runs only under a guarantee covering all
its instructions, including compiler-generated code. Cache positive
results only where the CPU features and OS state remain valid for the
scope of reuse, including thread migration. Cross-builds derive any
static feature guarantees from the requested execution profile.

#### Acceptance for the extension

1. Check wide signature round-trips and version gating, and verify all new forms through the public package entry points and exact registry contracts.
2. Compare native and fallback results against an independent oracle. Exercise all-zero, all-one, and single-bit masks, both inactive-lane policies, arithmetic boundaries, and selectors crossing 128-bit groups. Test 32- and 64-byte blocks at scalar-aligned offsets and guard pages. Require separate inactive-access and fault tests for any admitted masked memory form.
3. Run the same baseline artifact with AVX unavailable, AVX only, AVX2, and AVX-512 feature combinations including F without BW or VL. Exercise OSXSAVE absent, missing YMM state, and each missing AVX-512 state bit in feature-predicate tests. Use execution targets or emulators that enforce the features and state being tested. Record simulation coverage separately from execution coverage.
4. Audit the optimized linked artifact, including LTO, from startup and dispatch through every reachable helper. Match each optional encoding to a dominating feature and state guard or a build-profile guarantee. Bind the contract and evidence to the exact form, path, target, ISA model, and artifact. Keep native ISA conformance scoped as `ASSUMED` where no checked correspondence discharges it.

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

The local runtime fixture executes the same test binary on the host and
with QEMU CPU flags masked, including a configuration exposing SSE4a
while masking SSE4.1 and SSE4.2. It exercises the scalar and native
routes at O0 and O3, audits optional instructions under fat LTO, and
checks block boundaries and guard pages. The MCP test disassembles
optimized kernels generated from ordinary package calls and exercises
the required-proof rejection path. The draft proof backend records
SIMD primitive assumptions. General SIMD and borrow proofs remain open.
[Runtime fixture](../build/server/tests/simd_native.py) · [MCP interface test](../build/server/tests/native_build_e2e.py)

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
