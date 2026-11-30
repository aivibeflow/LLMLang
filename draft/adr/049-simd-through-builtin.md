# ADR-049 — Expose portable SIMD through builtin primitives

- **Status** — Proposed
- **Date** — 2026-11-30
- **Scope** — Portable SIMD, the SSE intrinsic families, runtime selection with instruction emulation, and conditions for future MMX support
- **Related decisions** — [Exact calls](020-immutable-objects-and-implhash-calls.md) · [Caller-scoped obligations](029-caller-scoped-verification-obligations.md) · [Builtin visibility](034-built-in-function-prefix.md) · [Binding targets](036-canonical-platform-identifiers.md) · [Language components](038-composite-language-version.md) · [Native primitive contracts](040-native-primitive-contracts.md) · [Floating-point formats](043-versioned-binary-floating-point-formats.md) · [x87 extended floating-point type](047-x87-extended-floating-point.md) · [Builtin specialization](045-generic-builtin-interfaces.md)
- **Design sources** — [Provider identity and specialization](../../research/semantic-representation/RT-05/RT-05-GENERIC-PROVIDER-BINDING-2026-11-25.md) · [Backend semantic preservation](../../research/compiler-and-translation/RT-13/RESEARCH-SCENARIO-96-LLVM-UB-POISON-AND-SEMANTIC-PRESERVATION.md) · [Native floating-point extrema](../../research/semantic-representation/RT-05/RT-05-NATIVE-F64-MINMAX-2026-11-25.md) · [Intel instruction reference](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html)

## Context

Kernels for pixels, audio samples, and fixed-width integer buffers often apply the same operation to independent elements. SSE2 can perform several of those operations in one XMM instruction. Packed addition with unsigned saturation, for example, clamps each of sixteen byte sums independently. A scalar loop can express the same arithmetic, but selection of the packed instruction depends on whether the backend recognizes the pattern.

The accepted builtin visibility rule reserves direct references and calls to compiler primitives for bodies owned by the `builtin` package. The toolchain already checks implementation ownership during ChangeSet validation and package import, including dependency and unbound bodies. SIMD primitives use this existing rule. LLMLang also resolves calls against a package version, exact implementation, and contract before lowering. This lets verification reports identify the implementation and assumptions after inlining. [ADR-034](034-built-in-function-prefix.md)

## Proposal

### Language, library, and toolchain responsibilities

| Layer | Responsibility |
| --- | --- |
| Language component | Defines and type-checks fixed-width vector values. Existing call syntax is sufficient for operations on them. |
| Standard library | Offers portable SIMD operations through ordinary interfaces. It can also implement higher-level loop helpers in LLMLang. |
| `builtin` package | Owns all raw `builtin__simd_*` references and exposes typed wrappers through ordinary package interfaces. |
| Toolchain | Checks ownership, resolves exact bindings and contracts, lowers operations for the build profile, and records verification evidence. |

Use `stdlib::simd_add_sat_u8x16` and `builtin::simd_add_sat_u8x16` as illustrative qualified names. The standard library wrapper calls the typed `builtin` interface under normal dependency and binding rules. Clients can also call that typed interface directly. The raw name `builtin__simd_add_sat_u8x16` denotes a compiler-recognized operation subject to the existing builtin visibility and registered source-operation rules, including when validation reaches an implementation through an exact pin.

```mermaid
flowchart LR
    U["User package"] -->|ordinary interface call| S["Standard library SIMD function"]
    S -->|ordinary interface call| B["Typed builtin wrapper"]
    U -->|ordinary interface call| B
    B -->|raw builtin__simd operation| C["Toolchain registry and lowering"]
    C --> D["Intrinsic dispatch in one binary"]
    D -->|feature available| X["Native SSE implementation"]
    D -->|feature unavailable| R["Emulation using available instructions"]
    C --> E["SPG obligations and primitive evidence"]
```

Both call routes reach the typed wrapper. The same executable contains the implementations needed to run on different CPU generations. The toolchain records the binding and contract even when it inlines the selected intrinsic path.

### Vector values and versioning

The proposed canonical type spelling is `Vector<T,N>`, with no spaces between type arguments in stored signatures. A concrete type identifies the scalar lane type `T` and the lane count `N`, written as a positive decimal literal without leading zeros. The first language component admits `Vector<U8,16>`, `Vector<I16,8>`, and `Vector<I32,4>`. These are distinct types. Each value contains exactly `N` initialized lanes indexed from zero. Each lane follows the value semantics of its scalar type.

The compiler recognizes these three concrete forms. The change requires neither general compile-time value parameters nor user-defined generic functions. Concrete wrappers use existing signature and implementation records. The canonical vector type participates in signature and implementation identity under the owning language version and component registry. Register the type constructor in a new language component revision and reuse the existing SPG table layouts.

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

A block parameter denotes a borrow of exactly `N` consecutive scalars. For example, `&[U8; 16]` illustrates a readable block and `&mut [U8; 16]` illustrates a writable block. The implementation must use the language edition's checked block representation and establish length, initialization, scalar alignment, and borrow validity before lowering a memory access. If that representation requires new borrowing rules, specify them before publishing the load and store interfaces.

Loads and stores access exactly the designated elements under existing aliasing and synchronization rules. Scalar alignment suffices, including for addresses unaligned to 16 bytes. Selection of an aligned XMM instruction requires evidence of the stronger alignment. Raw pointer, masked, volatile, and atomic accesses are separate operations.

A slice kernel computes the largest multiple of `N` within the slice length, processes that prefix in full blocks, and applies the same scalar operation to the remaining elements. A shorter slice takes the scalar path. An empty slice performs zero accesses. A multi-buffer kernel establishes each required length and borrow before forming block views. Neither path reads or writes beyond its view, including when the final element is adjacent to a page boundary.

The portable saturation wrapper takes two vectors and returns one. The
following signature and body illustrate the normal bound call from
`stdlib` to `builtin`. The package stores these as SPG records.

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

1. Resolve the ordinary interface under the caller's dependency version and build target. Record the exact selected implementation, required contract, and binding in the caller-scoped compatibility obligation. The standard library wrapper also records its own obligation to the builtin wrapper.
2. Check the wrapper's exact `ImplHash`, provided contract, raw primitive name, concrete signature, and target against the toolchain registry. Validate vector shapes and memory operands before lowering. Report missing entries and mismatched declarations as unsupported.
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

Package bindings retain the existing `arch` and `os` keys. A SIMD provider valid across supported OS targets can use an architecture-only binding such as `arch = "x86_64", os = ""`. The toolchain still checks the primitive registry against the concrete build target. CPU features belong to the build profile. Cross-compilation derives them from the requested profile and requires the generated artifact to run within its declared baseline.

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

The table gives examples rather than the complete operation catalog. Maintain an instruction-form inventory per extension with signatures, required features, published contracts, native implementations, and emulation implementations. Distinguish forms when operand types, immediate operands, or effects change the contract. Describe architectural effects such as rounding, floating-point exception behavior, and memory ordering wherever the interface exposes them. A form can be registered only after an equivalent emulation path exists for every supported baseline that lacks the feature. Record forms that require unresolved contracts or runtime facilities in the inventory so version coverage and instruction-form coverage can be reviewed independently. The portable library may expose a smaller API.

### One binary for multiple CPU generations

Build one executable for a declared minimum feature set. Include both the native and emulated implementations of each reachable intrinsic whose native instruction requires an optional feature. The intrinsic owns the choice. Users call the same typed interface and receive the same contract regardless of which implementation runs. An absent optional CPU feature selects emulation. On a profile that guarantees the native feature, the compiler may fold the check and omit the redundant path.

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

The proposal requires a versioned vector type component and a backend path that can keep common kernels in registers across library calls. Intrinsic-local emulation and feature dispatch add implementation and validation work for each optional extension. Both paths implement the same contract. Each operating system and architecture still needs a supported build profile.

## Implementation and acceptance criteria

1. Round-trip canonical signatures for the three concrete shapes. Reject unsupported shapes and noncanonical counts. Read older language editions under their original definitions.
2. Exercise calls through the standard library and typed builtin interfaces. Reject raw references from other packages, including imported and unbound bodies. Check unsupported shapes, wrong contract hashes, and missing registry entries.
3. Compare scalar and SSE2 lowering against an independent scalar oracle at unoptimized and optimized settings on the initial Linux x86-64 test target. Exhaust every byte pair for wrapping and saturation. Cover signed boundary cases, independently varying lanes, and all 256 shuffle controls.
4. Cover lengths 0, 1, `N-1`, `N`, `N+1`, and multiple blocks plus a tail. Test all offsets modulo 16 reachable with scalar alignment. Check sentinel bytes and test at a guard page for accesses beyond the declared block.
5. Disassemble representative optimized kernels called through the public API. Confirm XMM `PADDUSB` or an equivalent packed sequence, constant-control `PSHUFD` or an equivalent shuffle, and valid unaligned accesses. Check baseline feature use and verify that the optimized fixtures have no per-block wrapper calls.
6. Compare SPG and primitive evidence before and after inlining. Change provider, contract, and effective feature inputs and verify reuse is scoped accordingly. Exercise the existing publication rule with a required proof that the verifier cannot model.
7. Validate the intrinsic inventory for SSE, SSE2, SSE3, SSSE3, SSE4.1, SSE4.2, and SSE4a. For each extension, test representative intrinsics and confirm that each published form has a registered contract, a native lowering, and coverage of its emulation on baselines where the native feature is optional.
8. Run the same artifact with optional extensions available and masked off using CPU models or physical targets that support the chosen baseline. Assert which implementation ran and compare results and observable effects against an independent reference. For SSE4a, use a feature configuration independent of SSE4.1 and SSE4.2. Audit baseline paths and feature guards in optimized artifacts, including when link-time optimization is enabled.
9. Measure aligned and unaligned buffers, short buffers, and tails against the scalar path. Record processor, compiler version, feature set, optimization flags, buffer sizes, and measurement spread. Treat results as evidence for those fixtures and profiles.
