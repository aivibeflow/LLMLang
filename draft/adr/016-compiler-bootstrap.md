# ADR-016 — Bootstrap the LLMLang compiler from source

- **Status** — Accepted
- **Accepted** — 2026-11-25
- **Date** — 2026-11-20
- **Decision owners** — LLMLang project
- **Related research** — [RT-21 — Self-Development, Bootstrap, and Migration Roadmap](../../research/toolchain-and-collaboration/RT-21/RT-21-LLMLANG-SELF-DEVELOPMENT-AND-BOOTSTRAP-ROADMAP.md)
- **Scope** — The compiler bootstrap sequence and the C11 interface required by that sequence.

## Context

A clean machine needs a way to build the compiler written in LLMLang without an installed LLMLang compiler. RT-21 proposes a small compiler and runtime built with an existing toolchain. It leaves the implementation language and the initial LLMLang subset open.

The bootstrap compiler needs a front end that validates a versioned subset of LLMLang and a backend that preserves its semantics. The language used to implement the bootstrap compiler and the format it emits are independent choices. Using the same language for both can reduce the toolchains needed for a clean build. LLVM IR is an output format and requires a host language for the front end.

## Decision

Prototype a small bootstrap compiler written in Rust that emits Rust source from a validated LLMLang representation. Build the bootstrap compiler with `cargo`, then use the same pinned Rust toolchain and the declared platform linker to compile the generated source. Keep the runtime support small and specify its observable behavior alongside the bootstrap profile. The profile should cover the LLMLang features used to implement the compiler and report unsupported constructs before code generation.

The Rust reference build proceeds in three stages:

1. **Stage 0** — Build the Rust bootstrap compiler from the checkout using the declared host tools and pinned dependencies. Provide a documented build command that can run without fetching dependencies once the declared inputs have been prepared.
2. **Stage 1** — Use stage 0 to translate the LLMLang compiler sources to Rust. Build the generated Rust and runtime to obtain the first compiler implemented in LLMLang.
3. **Stage 2** — Use stage 1 to build the same LLMLang compiler sources again. Compare stage 1 and stage 2 on the bootstrap conformance suite. Compile those sources with both compilers and compare the Rust they emit under identical inputs.

The initial self-hosted compiler also emits Rust, so `rustc` remains part of the build chain. Once the same-revision rebuild is verified, building a later compiler revision requires the new sources to stay within the preceding compiler's supported profile or to provide an explicit intermediate revision. The first hosted target is Linux x86-64 System V.

### Translator and compiler responsibilities

The Rust seed checks above establish the reference route. The C11 and
Rust source translators must each translate any well-formed package in
the common bootstrap subset, including their own sources and the same
`llmlang-compiler-bootstrap` source. Decide eligibility from the resolved
typed program, target profile and selected providers. Package names,
versions, hashes and lists of known bodies cannot serve as an allowlist.
Exact pins still identify inputs for reproducibility and evidence.

The subset constrains how the bootstrap compiler is written. That
compiler must compile the complete resolved source of
`llmlang-compiler-full`, including the adopted features it uses outside
the subset, by emitting direct LLVM IR and linking the first full
compiler. The full compiler must then independently rebuild itself
through direct LLVM IR. Neither translator has to translate sources
outside the subset. Direct LLVM IR is mandatory for the first native full
compiler and its self-rebuild in this plan. Qualification of the
production backend configuration and additional targets remains separate.

### Bootstrap reservation failure

Preserve the selected source operation's fatal reservation semantics on
both C11 and Rust routes. When required storage for an owned buffer cannot
be reserved, the operation traps and does not return to the caller. This
applies to allocation for a copy and growth before extension. Neither
route may return a recoverable allocation error, an empty success or a
partial result in place of that trap. Preserve ordinary source rejection
paths separately. Check both successful execution and forced reservation
failure on each route under the selected host assumptions.

A recoverable denial interface would require a separate decision.
Explicitly fallible source operations retain their own contracts.

### Minimal hosted C11 interface

Use the standard C allocator for owned buffers and the platform file
implementation for `File` on hosted C11. The following operations define
the observable boundary for generated code. Rust must preserve the same
source behavior. A future bare-metal target must supply equivalent
providers for the operations it needs before it can use this route.

- **Allocate.** A zero-size request produces an empty buffer with no
  allocation to release. For a positive reservation, check the required
  byte size before allocating. Success gives one owner of storage with
  an initialized length of zero. Only bytes below that length may be read.
- **Grow.** Check length addition and conversion to the required storage
  size before extending. Zero additional space or a request already
  covered by capacity leaves the reservation unchanged. Do not call
  the allocator for these cases or depend on zero-size allocator behavior.
  Growth preserves the initialized prefix and length, even if storage
  moves. Only the resulting owner can release the storage. Respect
  scoped borrows and expose new bytes only after initialization.
  An unrepresentable required reservation or failed allocation or growth
  takes the fatal path above. Preserve earlier source checks and their
  ordinary failure results.
- **Release.** Consume the live buffer and release its allocation once
  through the matching provider. Empty storage without an allocation
  needs no provider call. Zero logical length alone does not cancel
  ownership of reserved storage.
- **Acquire a File.** Successful acquisition establishes one owner of
  that acquisition. Ordinary acquisition failure returns the selected
  source error and creates no live owner. Borrowing a stream transfers
  no authority to close it.
- **Close a File.** With exclusive access, clear the live ownership
  state before attempting the platform close. An empty owner performs
  no close. Consume a valid owned file exactly once even on a late
  close error. Never retry or close it again during cleanup. Preserve
  the selected explicit close result mapping. Automatic cleanup discards
  the result. A borrowed stream must never be closed by its borrower.

Apply deterministic synchronous cleanup on ordinary exits, including
early returns and errors. Follow moves, omit moved-out slots and clean
only initialized parts of an incomplete owner in reverse completion
order. Preserve the selected edition's destruction order. Fatal traps
provide no unwind guarantee. These operations define no new language
feature, public ABI, general runtime grant or aggregate lowering.
Reject unsupported reachable uses before emission. Provider selection
alone cannot qualify a translator or admit the bootstrap profile.

See [destruction order](054-structure-operations-and-object-behavior.md#lifetime-and-release) and
[acquisition identity](065-affine-resource-contracts.md).

[Owned-buffer alternatives](https://github.com/aivibeflow/LLMLang/blob/87c041238c81dbcee25992018fb14b9d77df32f7/tools/bootstrap/host-boundary/owned-buffer-proposal.md) record the design discussion.

## Alternatives considered

| Candidate | Role in bootstrap | Benefits | Main costs |
| --- | --- | --- | --- |
| C | Host implementation, generated source, or both | Broad availability of compilers. Generated C can represent explicit layouts, control flow, and a small runtime interface. | The compiler and runtime must manage memory and keep generated code clear of undefined behavior, including overflow, alignment, and aliasing hazards. |
| C++ | Host implementation, generated source, or both | Standard containers and RAII help implement the front end and runtime. Native toolchains provide code generation and linking. | Generated code must account for C++ object lifetimes, implicit conversions, and exception behavior. ABI and standard-library choices add build inputs where they affect the runtime boundary. |
| Rust | Host implementation, generated source, or both | A single Rust toolchain can build the front end and generated program. Rust makes memory-safe implementation practical for much of the initial toolchain. | Code generation must express LLMLang ownership and aliasing correctly under Rust's borrow checker. Incompatible semantics may require explicit representations or runtime helpers. |
| Go | Host implementation, generated source, or both | Go's standard library, garbage collector, and build tools support a compact bootstrap front end and can simplify generation for a managed subset. | Generated Go carries the Go runtime. Resource cleanup, pointer behavior, and any explicit layout requirements need careful translation. |
| LLVM IR | Generated IR with a front end implemented in a host language | Existing LLVM tools provide optimization and native code generation. Explicit control over layout and calling conventions can help if the bootstrap profile needs low-level features. | The project must implement lowering for representation, control flow, ABI, and runtime calls. The build must pin a compatible LLVM toolchain, and generated IR must respect LLVM's rules for undefined behavior. |

Rust is the first prototype because one toolchain can build the bootstrap executable and compile the generated Rust. The bootstrap plan also requires C11 source emission and a separate direct LLVM IR path for the full compiler.

## Consequences

- A source checkout and the declared build inputs are sufficient to start the chain. The bootstrap compiler and generated artifacts can be inspected independently.
- The bootstrap compiler still implements the LLMLang semantics for the supported subset. The Rust compiler verifies the generated Rust according to Rust's own rules. LLMLang conformance tests verify that translation preserves the specified behavior.
- The Rust toolchain, linker, bootstrap source, dependencies, and runtime are part of the bootstrap trust boundary. Rebuilding to a fixed point checks consistency within that chain.
- Changes to the bootstrap profile, runtime, or host toolchain require repeating the clean-machine build and conformance checks.

The accepted [ADR-076](076-target-profile-capability-bitset.md) defines `target_profile = bootstrap` as the all-of combination of the pinned `c-lang` and `rust-lang` source-emission profiles. Its common allowlist and per-route ABI/host gates are specified in the [bootstrap implementation plan](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/plan-bootstrap.md). In that plan, the generated C11 and Rust artifacts reproduce `llmlang-compiler-bootstrap`. That compiler builds `llmlang-compiler-full`, whose source is not restricted to the bootstrap subset. This distinction does not replace the Rust seed or the same-revision conformance gates below.

## Implementation validation

1. Document the supported LLMLang input form, language subset, runtime operations, host tools, and dependency versions. Demonstrate that the compiler sources fit the declared profile.
2. Run the full chain in clean CI with no LLMLang executable or cached build outputs. Once the declared inputs are available, run the build without network access.
3. Run the same positive and negative conformance cases through stage 0 and the self-hosted compiler. Cover observable behavior at the translation boundary, including integer overflow, aliasing and mutation, error handling, and resource lifetime where these features are part of the profile.
4. Verify that stage 1 and stage 2 emit identical Rust source for the same compiler inputs and target, with toolchain, flags, and environment fixed. Run the same compiler tests on both executables. Define any native binary reproducibility requirement separately, with its full build inputs documented.
