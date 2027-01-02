# ADR-019 — Native library interoperability and embedded contracts

- **Status** — Accepted design
- **Source decisions** — [ADR-019](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/019-bidirectional-native-library-abi.md) · [ADR-025](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/025-optional-embedded-library-contract.md)
- **Scope** — Native import and export interoperability and contract metadata embedded in shared libraries.

## Decision

1. **Import native libraries.** The Toolchain must resolve imported declarations to symbols in OS or third-party libraries for the selected target. Imported declarations must identify the provider, ABI, and linking mode. Where a symbol version is relevant, include it in the binding. Model foreign behavior through explicit contracts or assumptions. A header supplies declarations and layout information.
2. **Compile and export native libraries.** The Toolchain must compile explicitly exported LLMLang interfaces into artifacts that independently built callers can link to or load. Produce static archives and shared libraries for the modes supported by the target profile, with public declarations such as C headers and the link and runtime requirements needed by consumers. Export only ABI-representable types or provide explicit adapters.
3. **Bind both directions to a target profile.** A profile identifies the OS, architecture, ABI, binary format, and applicable SDK, toolchain, and deployment constraints. Start with the platform C ABI as the common interoperability baseline. Add platform-specific adapters where needed. Publish support per target, direction, and linking mode.
4. **Validate the boundary.** Check the exported or imported symbols, calling convention, sizes, alignment, layouts, and argument and return representations. Make ownership, allocator pairing, lifetimes, error handling, and callback rules explicit when applicable. Reject unsupported signatures and incompatible target or ABI selections with diagnostics. Define how panics or exceptions are contained or translated at the boundary.
5. **Identify implementations independently of their public names.** Match native calls through the ABI declarations and symbols. Record the exact provider and artifact identity in build and verification evidence. ABI checks establish binary interoperability. Behavioral claims require evidence for the corresponding contract and assumptions.

## Boundaries and consequences

A common C ABI surface lets consumers use their own toolchains. Each artifact targets a declared profile. Support for C++ or managed-runtime ABIs, version-to-version ABI guarantees, and runtime loading on platforms with deployment restrictions require separate validation and decisions. The same-version compatibility guarantee in ADR-023 applies to LLMLang builds. This ADR specifies an explicit foreign binary boundary for the profiles and artifacts tested.

LLMLang declares the C ABI through typed imports and exports. The compiler
and linker implement the target calling convention, representation, symbols,
and generated entry code. Project-provided libraries and their C-facing
adapters have LLMLang bodies in packages. The native implementation uses
existing language facilities, atomics, and `syscalls` wherever they can
carry the required checked contract. The toolchain emits target-specific
lowering for the machine operations that require it. Hosted providers can
bootstrap incomplete profiles. Explicit foreign imports support external
libraries and independently built ABI fixtures. Publish each artifact's
runtime dependencies and their initialization and cleanup requirements.
[Primitive admission](034-built-in-function-prefix.md) · [ADR-023](023-immutable-components-and-toolchain-compatibility.md)

## Foreign declarations and calling conventions

Declare `callingConvention` on every foreign function and include it in canonical implementation identity.

```json
{"canonicalBody":{"foreign":{"library":"System","type":"shared_library_only","symbol":"write","callingConvention":"C"}}}
```

`C` means the target's default C calling convention. Define precise
semantics for each additional convention. The
[unified profile](../spec/unified-spg-profile.md#43-functions) specifies
the supported conventions and restrictions by edition.
Reject unsupported or incompatible conventions without fallback.
Different symbols in the same library can use different conventions.
Function pointers and callbacks crossing the native boundary must retain
compatible convention information in their ABI/type representation.

Compute the concrete Function ABI Contract during build from the full target profile, calling convention, exact signature and target-selected layouts. Account for argument/result passing, alignment, data model, variadic rules where supported, and ABI attributes; do not treat OS and architecture alone as a sufficient ABI specification. The logical library name resolves to a target-compatible provider through deterministic toolchain configuration; no silent host substitution. Identical library names do not prove ABI or behavioral compatibility. Record the resolved provider identity, ABI, symbol and relevant assumptions in build receipts and verification evidence. Foreign implementation claims remain external assumptions unless established by applicable evidence.

Express each external ABI guarantee used by a source proof in the contract
of the corresponding function declared in the LLMLang package. Keep OS
and architecture specifics out of universal built-in semantics. For the
declared scope, treat the guarantee as an explicit `ASSUMED` axiom after
checking the callee's preconditions at the call site. Carry the exact
assumption into the proof result. This conditional proof leaves the
external implementation unproved. Derive the concrete Function ABI
Contract at build time and retain all separate provider and execution
checks.

Version the classification formula per target in each Function ABI Contract. For `macos-aarch64-c` formula 2, `variadic_after` splits the named signature prefix from the anonymous arguments. Apply the ordinary Darwin register and spill rules to the prefix. Put each admitted, explicitly promoted anonymous scalar or pointer in an eight-byte, eight-aligned slot after the named argument spills, even when registers are free. Record each anonymous slot's offset from the outgoing argument area and its size separately from the argument's own size and alignment. Linux x86-64 System V keeps formula 1. Historical receipts retain their recorded data. Active builds compare the resolved ABI contract with the expected receipt and reject a stale formula or placement.

A checked LLMLang callable contract does not supply or change a native callback's ABI, calling convention, or capture lifetime. Resolve the signature and contract references through the pinned closure, and validate any foreign adaptation at its own boundary. See [the checked callback source syntax](077-checked-callback-contract-syntax.md).

## Validation required before claiming support

- Build a LLMLang program that calls an actual OS-provided library on the declared target and a controlled native library that exercises the supported boundary.
- Independently build a C consumer that calls a compiled LLMLang library. Exercise static and shared variants wherever the profile claims both, including the platform loader for shared artifacts.
- Inspect the exact artifacts and compare observed calls against the declared ABI and contract. Include negative cases for mismatched calling conventions or layouts, missing symbols, and invalid ownership transfers where supported.
- Record the target, SDK, toolchain, artifact identity, and results in the [support and evidence matrix](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/PLAN.md#66-cross-platform-native-interoperability-and-bidirectional-ffi-cross-cutting).

## Embedded shared-library contracts

### Decision

**The LLMLang build toolchain must embed `llmlang_contract` by default in each supported native shared-library output.** Build authors can explicitly disable embedding per library output.

1. When enabled, embed one index with a record for every public interface revision the build implements. Each record identifies the interface revision, includes the public contract and the public definitions needed to interpret it offline, and identifies how its operations bind to the target application binary interface (ABI). The build derives the records from the same interface inventory and declarations it uses to build the library.
2. Store `llmlang_contract` as metadata in the native library file. The logical name is shared across platforms. The initial carriers are an ELF note for Linux `.so`, a PE `RCDATA` resource for Windows `.dll`, and a Mach-O section for macOS `.dylib`. In a universal Mach-O library, each architecture slice carries the records and bindings for that slice.
3. Embed before signing and verify the metadata in the final output after any release transformations. An enabled build fails with a diagnostic if the target lacks support, the interface inventory is incomplete, or the final file lacks valid embedded metadata.
4. When explicitly disabled, produce the library without `llmlang_contract`. Toggling the setting changes the artifact bytes and build cache key. Public exports, the callable ABI and contract identity are independent of the packaging choice.

The diagram shows the two paths for a supported target. The default path checks the final artifact so that a strip or packaging step cannot silently remove the contract.

```mermaid
flowchart TD
    A["Build a native shared library"] --> B{"Embed llmlang_contract?"}
    B -->|Explicitly disabled| C["Produce the library without embedded contract metadata"]
    B -->|Default or explicitly enabled| D["Generate one record per implemented public interface revision"]
    D --> E["Embed the index using the target's native carrier"]
    E --> F["Finish the release output and verify the embedded index"]
    F -->|Valid| G["Produce the library with llmlang_contract"]
    F -->|Invalid| H["Fail the build with a diagnostic"]
```

### Alternatives and consequences

Always embedding the index would make every artifact self-describing and would require every distribution to carry the contract bytes. Sidecar-only publication allows separate delivery and requires the consumer to obtain and match a second artifact. Embedding by default lets consumers inspect a standalone library in the usual build. An explicit opt-out lets build authors omit the metadata for a particular distribution.

A reader can extract the declared contract before loading library code. A successfully extracted contract describes the publisher's claims. Evidence of implementation conformance is checked separately. The build option's exact CLI or manifest syntax, the serialized metadata schema and locator IDs, and support for static archives and additional targets require separate specification. The RT-12 fixture checks carrier feasibility. Toolchain implementation, native signing validation and platform release coverage remain to be verified.
