# ADR-076 — Textual target capabilities and feature-restricted contracts

- **Status** — Accepted
- **Accepted** — 2026-12-10
- **Date** — 2026-12-10
- **Scope** — Named target capabilities, automatically derived function metadata, compile-time feature allowlists and freestanding target profiles
- **Related decisions** — [ADR-026](026-structure-contracts-and-invariant-verification.md), [ADR-029](029-caller-scoped-verification-obligations.md), [ADR-035](035-platform-specific-bindings.md#binding-selection), [ADR-037](037-scalar-contract-language.md), [ADR-038](038-composite-language-version.md), [ADR-043](043-versioned-binary-floating-point-formats.md), [ADR-046](046-generic-user-functions.md), [ADR-043](043-versioned-binary-floating-point-formats.md#x87-extended-precision), [ADR-049](049-simd-through-builtin.md), [ADR-035](035-platform-specific-bindings.md#function-implementation-scopes), [ADR-052](052-ownership-and-memory-model.md), [ADR-053](053-threads-coroutines-and-local-storage.md), [ADR-054](054-structure-operations-and-object-behavior.md), [ADR-060](060-stdlib-io-sync-files.md), [ADR-054](054-structure-operations-and-object-behavior.md#automatic-cleanup), [ADR-066](066-closed-enums.md), [ADR-066](066-closed-enums.md#utf-8-string-constants), [ADR-021](021-structures-and-data-layout.md#declaration-layout-and-named-type), [ADR-072](072-stdlib-aio-async-files.md) (proposed), [ADR-061](061-exact-package-dependency-versions.md#unified-imports-and-foreign-declarations), [ADR-061](061-exact-package-dependency-versions.md#content-addressed-versions-and-replay)
- **Research** — [RT-13 target capability analysis](../../research/compiler-and-translation/RT-13/TRANSLATION-AND-TARGET-BACKENDS.md#33-analyze-target-capabilities), [RT-37 freestanding firmware](../../research/runtime-and-systems/RT-37/README.md), [RT-38 kernels](../../research/runtime-and-systems/RT-38/README.md)

## Context

An agent targeting a kernel, board or WebAssembly host needs to know which source constructs are available and which interfaces from the selected package versions can run there. Architecture and OS names do not describe the runtime, hardware or host grants. A linear feature level cannot represent independent capabilities. Function authors should not need to maintain capability annotations, and the kernel project must be able to enforce its subset across dependencies, not just in its entry point's source.

## Decision

### Textual feature registry

A feature flag is a stable, case-sensitive ASCII name such as `lang.recursion`. The grammar is `(hw|lang|os)\.[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)*`. The registry identifies each feature by its full name. **No flag has a bit position, ordinal, or numeric encoding.** Every persisted or exchanged feature set is a unique array of complete strings sorted by ASCII bytes; this includes SPG-derived metadata, profiles, contract payloads, indexes and receipts. Text names remain strings inside binary containers. New names do not renumber or silently change existing names. An empty set means a completed result with no features; unknown analysis is represented separately. Reject unregistered names, duplicates in contract source, aliases, and noncanonical stored lists. The exact registry revision is pinned by digest in analysis, profiles and evidence; a change to the meaning of an existing name requires explicit migration or a new name. The list below is the initial vocabulary, not a closed numeric address space.

### Universal core and mandatory flags

**Every language capability that is not guaranteed by every runtime profile admitted for the selected language edition must have a textual flag.** The universal core is an explicit edition contract, backed by coverage for its admitted profiles; neither popularity nor a lack of contrary examples makes a capability universal. A new profile that omits an existing core guarantee cannot silently join that edition's core profile set. Admit it only under an explicitly versioned compatibility boundary. Do not silently drop a flag or reinterpret a contract when the supported profile set changes.

Classify the full surface of the edition, including typed operations, exposed types and layouts, control-flow and execution mechanisms, generated lifecycle hooks and foreign-boundary language constructs. The classification must be exhaustive: a capability is either guaranteed by the universal core or mapped to one or more registered flags, with a precise semantic scope. Different independently supported guarantees get distinct names; a family name must not hide a partially supported operation. A missing classification is an incomplete analysis, not an empty feature set. Record for each admitted profile how it implements each capability it advertises, and validate the claimed conformance.

A conforming software implementation may advertise the same flag as a native implementation. For example, a backend can advertise `lang.type.f64` after demonstrating LLMLang's binary64 contract in software. A function that uses binary64 semantics still requires that textual flag if binary64 is outside the universal core. If every admitted runtime guarantees a capability, it may belong to the unflagged core regardless of how each runtime implements it. Instruction selection, optional accelerators and an FPU are exact target facts, not alternative spellings for a language capability. Transformed JS continuations may advertise a native stackful capability only if they meet its complete published contract; equivalent output on one example is not enough.

### Capability classification

**Unflagged core.** Require the same typed meaning on every admitted runtime: Boolean and unit values; edition-defined scalar integers through 32 bits and their declared arithmetic/error rules; local values and bindings; ordinary control flow and direct typed calls; target-independent aggregates (ordinary records and fixed-size arrays without native layout commitments); static name/type checking, ownership and borrow rules; and standard contract attachment and verification policy. Statically specialized generics do not by themselves require a runtime feature: count the actual types and operations of the specialization. A core guarantee concerns the selected source semantics, not whether a particular optimization or proof backend is available. These are core admission requirements, not evidence that every target already implements them. Closed nominal enums, payload checks and exhaustive matching are part of the unflagged core. `ReadBlock<T,N>` and `WriteBlock<T,N>` are unflagged fixed-extent borrows of initialized elements. Preserve read-only or exclusive access, element order and bounds. A scalar implementation is valid and does not require SIMD; a backend that cannot enforce the borrow semantics cannot claim core conformance. Explicit field byte order is an unflagged typed-layout rule: a backend may implement it with byte operations. Validate any exact C ABI or MMIO access separately. The source memory model, including its race and publication rules, is not a switch. Check whether a target supplies any required shared storage through the selected execution/provider binding; flag only the specific atomic language operations the program uses.

**Optional language semantics.** These names describe what the compiler must preserve even if the implementation is entirely in software. A family that varies independently by type, operation or width uses exact registered names rather than a blanket family flag.

| Flag | Direct language guarantee |
| --- | --- |
| `lang.indirect_call` | Invocation through a typed callable value when it can select its callee at runtime; a direct call does not use this flag |
| `lang.recursion` | Reachable self or mutual recursion, including when implemented with a trampoline |
| `lang.task_stackless` | Language-defined `async`/`await` and frame suspension/resumption with the specified lifetime and cleanup rules |
| `lang.task_stackful` | The stackful suspension contract, including ordinary `suspends` calls and required lifetime guarantees |
| `lang.cleanup` | Compiler-generated automatic cleanup of owned objects, including required order and exits |
| `lang.utf8.constant` | Named immutable `Utf8` constants and their read-only value/view semantics |
| `lang.static.package` | Package-private static storage with edition-defined initialization and identity |
| `lang.type.i64` | Signed 64-bit integer representation and required exact arithmetic under the edition |
| `lang.type.u64` | Unsigned 64-bit integer representation and required exact arithmetic under the edition |
| `lang.type.f8e4m3fn` | The edition's E4M3FN representation, arithmetic and conversions |
| `lang.type.f8e5m2` | The edition's E5M2 representation, arithmetic and conversions |
| `lang.type.f16` | The edition's binary16 representation, arithmetic and conversions |
| `lang.type.f32` | The edition's binary32 representation, arithmetic and conversions |
| `lang.type.f64` | The edition's binary64 representation, arithmetic and conversions |
| `lang.type.f80` | The edition's F80 representation, arithmetic and conversions, regardless of hardware provider |
| `lang.vector.u8x16` | Fixed-width vector value representation and typed parameter/result passing |
| `lang.vector.i16x8` | Fixed-width vector value representation and typed parameter/result passing |
| `lang.vector.i32x4` | Fixed-width vector value representation and typed parameter/result passing |

### Atomic flags

ADR-052 defines atomic operations and memory ordering as language semantics. Register the concrete names below; `lang.atomic.*` is prose shorthand, never a flag or an allowlist wildcard. Flag the actual operation and width. A program that creates an `Atomic<U32>` and stores to it uses `lang.atomic.value.32` and `lang.atomic.store.32`; that does not admit a load, a CAS, or a 64-bit store. An adopting edition advertises a name on a profile only after checking the exact operations, signedness and applicable memory orders it promises. A flag never makes an operation legal for a type not admitted by the edition. For signed/unsigned min and max the operation names remain distinct; no Boolean fetch/RMW arithmetic is claimed by this registry.

| Exact textual flags | Direct language guarantee |
| --- | --- |
| `lang.atomic.value.8`, `lang.atomic.value.16`, `lang.atomic.value.32`, `lang.atomic.value.64`, `lang.atomic.value.bool` | Construct or use the declared atomic value representation |
| `lang.atomic.load.8`, `lang.atomic.load.16`, `lang.atomic.load.32`, `lang.atomic.load.64`, `lang.atomic.load.bool` | Atomic load |
| `lang.atomic.store.8`, `lang.atomic.store.16`, `lang.atomic.store.32`, `lang.atomic.store.64`, `lang.atomic.store.bool` | Atomic store |
| `lang.atomic.cas.8`, `lang.atomic.cas.16`, `lang.atomic.cas.32`, `lang.atomic.cas.64`, `lang.atomic.cas.bool` | Weak/strong compare-exchange with legal ordering pairs |
| `lang.atomic.exchange.8`, `lang.atomic.exchange.16`, `lang.atomic.exchange.32`, `lang.atomic.exchange.64`, `lang.atomic.exchange.bool` | Atomic exchange |
| `lang.atomic.fetch.add.8`, `lang.atomic.fetch.add.16`, `lang.atomic.fetch.add.32`, `lang.atomic.fetch.add.64` | Atomic integer read-modify-write: add |
| `lang.atomic.fetch.sub.8`, `lang.atomic.fetch.sub.16`, `lang.atomic.fetch.sub.32`, `lang.atomic.fetch.sub.64` | Atomic integer read-modify-write: sub |
| `lang.atomic.fetch.and.8`, `lang.atomic.fetch.and.16`, `lang.atomic.fetch.and.32`, `lang.atomic.fetch.and.64` | Atomic integer read-modify-write: and |
| `lang.atomic.fetch.or.8`, `lang.atomic.fetch.or.16`, `lang.atomic.fetch.or.32`, `lang.atomic.fetch.or.64` | Atomic integer read-modify-write: or |
| `lang.atomic.fetch.xor.8`, `lang.atomic.fetch.xor.16`, `lang.atomic.fetch.xor.32`, `lang.atomic.fetch.xor.64` | Atomic integer read-modify-write: xor |
| `lang.atomic.fetch.min_signed.8`, `lang.atomic.fetch.min_signed.16`, `lang.atomic.fetch.min_signed.32`, `lang.atomic.fetch.min_signed.64` | Atomic integer read-modify-write: min signed |
| `lang.atomic.fetch.max_signed.8`, `lang.atomic.fetch.max_signed.16`, `lang.atomic.fetch.max_signed.32`, `lang.atomic.fetch.max_signed.64` | Atomic integer read-modify-write: max signed |
| `lang.atomic.fetch.min_unsigned.8`, `lang.atomic.fetch.min_unsigned.16`, `lang.atomic.fetch.min_unsigned.32`, `lang.atomic.fetch.min_unsigned.64` | Atomic integer read-modify-write: min unsigned |
| `lang.atomic.fetch.max_unsigned.8`, `lang.atomic.fetch.max_unsigned.16`, `lang.atomic.fetch.max_unsigned.32`, `lang.atomic.fetch.max_unsigned.64` | Atomic integer read-modify-write: max unsigned |
| `lang.atomic.fence` | Standalone atomic fence under the edition's memory model |

Support from software is valid only if it preserves the complete applicable operation contract. Lock-free execution, ISR safety, device-memory support, or any extra progress guarantee are separate exact checks. Shared storage supplied by the selected execution environment is not itself a language flag. The memory model applies whenever sharing occurs.

### Explicit hardware interface flags

Hardware flags are separate from source-language flags. Their purpose is to let a profile and `only_features` describe **direct, explicitly exposed hardware access** of a selected implementation. They do not enumerate devices or change what qualifies as an optional language capability.

| Flag | What must be exposed by the selected provider | Exact checks that the flag does not replace |
| --- | --- | --- |
| `hw.mmio` | Direct register access through memory-mapped I/O | Device, mapping and address range, access width, ordering and side effects |
| `hw.port_io` | Direct access to a separate I/O port address space, such as x86 port instructions | ISA support, execution domain, permitted port range, widths and runtime authorization |
| `hw.interrupts` | Direct interrupt handling through an admitted entry/return or controller interface | Handler ABI, interrupt controller and line, registration rights and execution context |

Infer the appropriate hardware flag when the reachable typed operations or a selected provider's exact checked boundary expose direct hardware access to that code. An ordinary call to a Linux driver that mediates device access does not acquire a raw hardware flag merely because the implementation of the OS driver touches hardware. If the interface exposes direct access, for example an exact device mapping handed to the caller, validate the applicable flag and grant at that boundary. A wrapper cannot hide direct port I/O behind a different function name. Hardware flags identify classes of access; neither an allowed flag nor a binding match grants access.

For x86, `arch = "x86_64", os = "linux"` does not imply `hw.port_io`. A regular userspace profile excludes it; an explicitly authorized userspace provider requires evidence for the requested port scope and runtime permissions. A kernel or bare-metal profile may admit it for an exact machine; do not infer it from x86 alone. See [Linux I/O port permissions](https://man7.org/linux/man-pages/man2/ioperm.2.html) and [Linux device I/O documentation](https://docs.kernel.org/driver-api/device-io.html).

### What belongs to packages and bindings

Do not register ordinary interfaces or native providers as language capabilities. Device-specific MMIO implementations, interrupt controllers and handler installation, timers, allocators, threads, schedulers, TLS/FLS services, files, sockets, processes, dynamic loading, C/host imports and exports, startup code, register assembly, and concrete hardware acceleration belong to packages, exact interfaces and target bindings. The three hardware flags above classify raw access at those boundaries; they do not replace the providers. C declaration metadata and calling conventions remain subject to exact ABI checks; they are not extra source-language flags. Vector value types may require flags; fixed-size block borrows do not. Lane arithmetic exposed by `libm`, SSE/NEON instructions and their dispatch paths are package/provider choices. A library may still use optional language semantics internally and thus contribute those flags through its resolved body or verified boundary summary. For example, an async file library that uses language-level stackless suspension contributes `lang.task_stackless`; choosing its file provider and granting access do not.

The initial vocabulary uses `lang.` for optional language semantics and `hw.` for explicitly exposed direct hardware access. No generic OS/library service flags are introduced. A system service or a piece of hardware being present does not itself justify admitting a profile feature. Keep the coverage gate: any further nonuniversal language mechanism must acquire an exact name before admission.

Exact instruction forms, atomic memory orders, lock-free guarantees, interrupt context, device identities, memory maps, ABI and resource limits remain typed checks. Explicit host imports carry a separate exact list of module, name, signature and required behavior or grants. An empty feature set does not authorize or deny those imports or say that the program has no externally observable effects.

### Automatic inference at SPG insertion

On every function insertion or replacement, the Toolchain type-checks the canonical body under the package edition and derives its **direct** features immediately, in the same authoring transaction. Walk typed signatures, types and operations and classify intrinsics and foreign calls against the edition's complete capability mapping and exact reviewed provider metadata. For a conditional body, the direct summary includes features from any arm not ruled out in that analysis context. Summaries do not depend on author-supplied feature lists. Recompute affected direct summaries if the canonical implementation, applicable edition, rules, or declarations change; recompute resolved summaries when binding, specialization, target, toolchain, startup or reachable dependencies change. An authorized authoring draft may retain an incomplete analysis with diagnostics; an incomplete summary is never a compatibility claim and cannot satisfy an applicable `only_features` check.

The persistent logical SPG projection `FUNCTION_FEATURES` is Toolchain-written, reconstructible, and separate from authoritative function semantics. Its full logical row is below. Do not add a duplicate authoritative feature field to `FUNCTIONS`: direct use depends on the analysis context, and transitive use depends on target, bindings and dependencies. A query may join the projection and return read-only feature metadata beside the function.

| Column | Type | Constraints |
| --- | --- | --- |
| `impl_hash` | SHA-256 digest | Required; foreign key to the exact implementation in `FUNCTIONS`; part of the primary key |
| `analysis_context_digest` | SHA-256 digest | Required; part of the primary key; commits to the source edition, component and feature registries, inference rules/toolchain and exact declaration/primitive metadata used by direct analysis |
| `status` | `complete` or `incomplete` | Required; `incomplete` never admits a build claim |
| `direct_features` | array of ASCII strings or null | Required field; canonical textual set when complete, including an explicit empty array; null when incomplete |
| `diagnostics` | array of UTF-8 strings | Required; nonempty when incomplete; deterministic ordering by source location and diagnostic code before rendering |

The primary key is `(impl_hash, analysis_context_digest)`. Store feature names as text in every codec; reject stale rows or rederive them from authoritative inputs. The canonical direct summary is derived and is not an input to ImplHash, VersionHash or ContractHash. The author-written `only_features` clause itself is contract semantics and does participate in ContractHash. Physical SPG encoding and edition/profile registration remain implementation work.

The exact build profile pins `arch`, `os`, edition, toolchain, backend/ABI, board or execution environment, runtime, exact grants and the feature registry. Its `available_features` is a canonical textual set supported by checked admission evidence for that profile. A resolved closure receipt binds the root, selected interfaces and implementations, dependency names, versions and resolved bindings, exact imports, profile and toolchain digests, rule/registry revisions, and the final reachable features. Cache only that exact context. The catalog query returns eligible public interfaces after resolving the same profile and selected package versions, not just after inspecting a function's direct summary.

### The `only_features` contract

Add a compile-time rule available to any contract kind. The rule does not require the subject to be a function. The source rendering uses backtick-delimited feature names:

```text
only_features(`hw.mmio`, `hw.interrupts`, `lang.indirect_call`, `lang.recursion`)
```

This is a static allowlist, not a runtime predicate or permission grant. Accept at most one clause of this kind per contract. `only_features()` is valid and permits no registered feature. Omission imposes no extra allowlist; ordinary target and contract checks still apply. The clause's canonical rule payload is `{ "kind": "only_features", "allowed_features": [...] }`, with the required canonical textual set. Argument order is immaterial. An unknown feature or duplicate name is rejected. Adding, removing or changing an allowed name changes contract identity, but authoring the clause does not change inferred metadata. An applicable public-interface allowlist constrains the exact provider closure; a broader or absent provider declaration is not accepted as evidence of refinement. Check the actual resolved closure. When several contracts apply to the same executable subject, enforce every applicable rule; for the same closure the effective allowlist is their intersection. No rule releases restrictions imposed by another applicable contract.

A contract rule is checked when the contract is applied to an executable subject. The normal contract-binding rules identify its exact roots:

- For a function or public interface, check the selected implementation and its reachable program. An entry-point contract includes the complete startup and shutdown closure of the selected application.
- For a structure or domain contract, check each executable operation to which that contract applies at its defined boundary, including the relevant invariant checks, initialization or cleanup. Mere mention of a structure type does not impose unrelated domain constraints. Do not union unrelated operations into a consumer's closure.
- A contract declaration with no selected executable subject may be stored and checked for well-formedness; it does not yield a satisfied feature obligation. If the contract applies but its executable roots cannot be identified, verification is incomplete and the strict gate fails.

For each required root under a selected profile:

For a checked callable, the type's contract reference does not by itself bound indirect targets. Apply a callback contract's feature allowlist to each exact governed provider closure, and independently include those reachable targets in the invoking function's feature analysis. See [the checked callback source syntax](077-checked-callback-contract-syntax.md).

1. Resolve exact implementations and reachable imports using existing binding priority. Include direct and indirect calls, all possible selected indirect callees (or refuse if their set cannot be bounded), instantiated generic bodies, required startup and static initializers, implicit cleanup, runtime helpers and backend-introduced operations. For recursion or cycles, compute reachability and a monotone set union to a fixed point. Do not treat unknown or opaque edges as empty. A foreign or runtime summary is admissible only when exact implementation and evidence or recorded trust apply to this profile; any trust remains visible in the receipt. Report assumption-dependent results separately from checked closure. A trust-only summary can support a conditional preview, but cannot discharge a strict `only_features` build or publication gate.
2. Compute the resolved textual feature set from the reachable typed semantics and the final lowering/runtime closure. A compile-time branch that is absent from the selected specialization does not contribute. A still-reachable language capability remains a requirement even when lowered to software, erased by an optimizer or implemented by a different representation. A runtime guard does not hide a still-reachable optional semantic capability; hardware acceleration implementing the same capability is checked as an exact target fact. A CPU-feature probe must itself be valid on the target. For every applicable `only_features` clause, check `reachable_features ⊆ allowed_features` on the complete reachable closure of the executable subject governed by that clause. Separately check `reachable_features ⊆ available_features` and all exact target and import requirements. Neither containment check replaces ABI, contract, compiler or deployment validation.
3. Enforce the obligation in verification, build and publication for each advertised target. Fail closed on missing analysis, unresolved reachable calls, incompatible imports or a feature outside the allowlist. Name the offending feature and show a shortest known chain from the restricted executable subject to its source, including generated operations. Check the final lowering/runtime closure against the analysis so a backend cannot silently introduce a forbidden capability.

```mermaid
flowchart LR
    W["Insert typed SPG function"] --> D["Infer and store direct textual features"]
    T["Exact target and dependency selections"] --> C["Resolve reachable program"]
    D --> C
    C --> U["Collect features, including startup and cleanup"]
    A["Entry-point only_features"] --> G["Enforce allowlist and profile checks"]
    P["Admitted profile feature set"] --> G
    U --> G
    G --> R["Checked result or exact diagnostic"]
```

This example permits MMIO and interrupts through the selected bare-metal interfaces. It does not permit direct port I/O; a kernel that needs it must add `hw.port_io` and separately pass machine and access checks. The example kernel entry-point clause rejects a reachable stackful suspension even when it is hidden in a helper or generated cleanup. A freestanding profile separately rejects an unresolved file, clock, networking or allocator provider reached through a static initializer; a feature allowlist does not prove absence of those effects. A project that forbids heap allocation or filesystem access even when a provider exists must set an exact dependency or effect policy in addition to the allowlist. Neither check rejects a package merely because an unreachable export requires different capabilities. Checked success applies only to the exact reachable image and target. The machine still needs compatible startup, ABI, linker, interrupt/MMIO support and every other exact build requirement.

### Registered `arch/os` targets and example profiles

The OS-column values are `linux`, `windows`, `macos`, `android`, `ios`, `ios-simulator`, `bare-metal`, `browser`, `wasi`, `js-lang`, `c-lang` and `rust-lang`. `browser` and `wasi` identify WebAssembly environments. Values classify the binding environment; they need not name a physical operating system. Only pairs in the target matrix are registered by this design. Registration does not admit a specific implementation or execution profile.

Keep the existing selector keys and explicit priority. `os = "bare-metal"` is a nonempty value for freestanding targets, not a wildcard or implicit RTOS. A pair identifies a family, not a guarantee of any feature. An exact native machine must pin hardware or emulator, ISA/ABI, startup, memory map, interrupt provider and runtime. `thumbv7m` and `thumbv7em` refer to the STM32F103 and STM32F407 pilot families; `xtensa-lx6` refers to original ESP32 pilot work, and `riscv32` still needs an exact SoC and ISA. For `i686` and `x86_64`, port I/O is an exact requirement distinct from MMIO; for `aarch64`, exception level, interrupt controller and machine memory map are exact predicates. Use separate `wasm32` environments `bare-metal`, `browser` and `wasi`: an import-free WebAssembly core module still needs an engine, but no host services. See [WebAssembly core modules](https://webassembly.github.io/spec/core/syntax/modules.html) and [WASI](https://github.com/WebAssembly/WASI).

For source emission, use `arch = ""` and one of `os = "js-lang"`, `os = "c-lang"` or `os = "rust-lang"`. Here the empty `arch` in the **build request** means architecture is not applicable; it is not a request-side wildcard. Require it for every registered source-emission OS value and reject a nonempty `arch` on those targets, including invented architecture aliases. Native and WebAssembly execution targets still require a nonempty registered `arch/os` pair. An empty `os` is never valid in a build request.

For source-emission selection, a function scope or binding with a nonempty `arch` is ineligible. A row with `arch = ""` and the selected source-emission `os` takes precedence over a fully portable row with both fields empty. A row with a different nonempty `os` is ineligible. Empty columns in native binding rows retain their existing wildcard semantics. The binding key and native selection rules follow [ADR-035](035-platform-specific-bindings.md).

For `("", "c-lang")`, the source output is not pinned to one processor architecture. It may be compiled for any architecture whose C implementation satisfies the selected emission profile. If that profile is C11, C11 conformance is necessary but may not be sufficient: for example, exact-width typedefs such as `uint32_t` are conditional in [C11 draft N1570 §7.20.1.1](https://www.open-std.org/jtc1/sc22/wg14/www/docs/n1570.pdf), and the emitted source may additionally require a particular ABI or an explicitly admitted runtime provider. Treat these as explicit profile requirements, not assumptions implicit in `arch = ""`. A portability claim covers only the declared assumptions and evidence. This does not turn the empty input selector into a wildcard for native binding rows.

Source emission does not replace the exact artifact execution target. C11 and Rust profiles pin their language edition, toolchain, runtime and eventual native target/ABI separately. Check native-only providers against that independently pinned execution target; do not make a native `arch` row eligible for the source-emission request itself. JavaScript pins the ECMAScript edition, engine/runtime and exact host imports or grants where applicable. Browser and Node.js are different host profiles under the same `("", "js-lang")` selector. WebAssembly remains a separate output family.

### Source-only publication

Allow a source-only publication for explicitly selected roots of
`("", "c-lang")` or `("", "rust-lang")`. Use existing function and binding
scopes and the configured member profile. Resolve the exact package
revision, imports, versions, interfaces, signatures and required contracts.
Check all reachable source definitions, their provided contracts and
applicable refinements. Preserve exact direct-call pins. A missing source
binding, unresolved contract or failed required source check blocks that
publication. No new build feature-set parameter or platform grant follows.

Distinguish three claims in the evidence. Keep the existing proof
statuses and report their scope. A source-only result cannot convert a
failed native qualification into a success.

- **Source admission.** Identify the member, roots, resolved source
  closure, proof premises and actual check outcomes. Callers may rely on
  the public guarantees of exact dependency contracts. Preserve every
  source and scope check even when the execution host is known.
- **Conditional guarantees.** Identify each external obligation still
  required for execution and retain the assumptions actually consumed.
  A checked caller does not prove an external implementation. Do not
  upgrade a conditional result, unknown proof or unsupported operation.
- **Executable qualification.** Independently resolve and validate the
  actual binding, concrete provider and its refinement, execution target,
  ABI, toolchain, runtime and applicable trust evidence against the
  recorded premises. Include generated operations and reachable cleanup.
  Missing or incompatible evidence blocks qualification. A replacement
  provider needs its own evidence even when a caller proof remains valid.

This separation does not discharge a strict `only_features` gate with
an incomplete closure or trust-only summary. It leaves the all-of
bootstrap gate, native publication checks and discovery semantics intact.
See [function scope](035-platform-specific-bindings.md#source-only-publication-scope)
and [primitive evidence](040-native-primitive-contracts.md#source-proofs-and-execution-providers).

Built-in language declarations and semantics are independent of
architecture and OS. Check the source operation under its language rule.
Qualify the selected backend and runtime realization separately. Neither
the source selector nor the name of a built-in establishes correspondence.

### Shared C/Rust bootstrap profile

Define `target_profile = bootstrap` as a named composite profile with **all-of** admission, not a third source-emission target. Its two required members are an admitted `c-lang` profile and an admitted `rust-lang` profile. Both use `arch = ""` for source selection. The named profile selects compatible admitted members under the common LLMLang edition and feature registry; it does not prescribe package versions, a compiler revision, a toolchain version, or fixed member or artifact hashes. Resolve the actual members and allowlist for each invocation. Existing verification and evidence rules apply to the resolved inputs of that invocation, not to the named profile as a hard-coded identity. Missing or incompatible members make the profile incomplete; never fall back to one member. The name `bootstrap` is neither an `os` identifier nor an `arch/os` binding row.

Use the intersection as the common `available_features`, then resolve and verify the same `llmlang-compiler-bootstrap` source against each member independently. A composite result succeeds only if both do, and its receipt identifies both member results and the exact composite input. A request to emit a specific artifact still names the member route whose output is wanted; checking the composite does not invent a combined C/Rust output format.

The [bootstrap plan](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/plan-bootstrap.md) uses the accepted Rust seed/reference route and requires `llmlang-compiler-bootstrap` and both source translators to fit the common bootstrap subset. Check the same supplied bootstrap compiler source on both routes for a comparison; the profile also applies to other well-formed packages in that subset. The bootstrap compiler must compile the actual resolved source closure of `llmlang-compiler-full`, which may use the full adopted release profile. Its forward lowering coverage is separate from the features used in its implementation. The bootstrap tools run on one thread, use synchronous host I/O, and use explicitly owned storage with scoped borrows and no shared-mutable memory requirement. This execution baseline does not limit the concurrency or other adopted features of the full compiler they produce. Establish independently that both routes satisfy the selected execution target and ABI, initially Linux x86-64 System V.

Let `C` and `R` be the optional feature sets admitted by the selected C11 and Rust emission profiles. The required minimum is `M = {lang.type.i64, lang.type.u64}`. Require `M ⊆ B ⊆ C ∩ R`, where `B` is the project bootstrap allowlist. Each member must provide both signed and unsigned 64-bit semantics; admitting a core-only source profile with `[]` does not satisfy `bootstrap`. Add a feature beyond the minimum only for a demonstrated reachable requirement supported by both routes. Apply its `only_features(...)` rule to the bootstrap compiler entry points on **both** source-emission routes and to the translator source packages. Do not apply that source allowlist to `llmlang-compiler-full` or `llmlang-server`; validate the handoff against the source actually used by the full compiler. Check each route's resolved closure against `B`, including initialization, cleanup and backend-introduced operations. Resolve and validate the separate layouts, integer/error rules, exact imports, host interface, runtime and linker inputs for each route. Reject a feature admitted on only one route when the shared bootstrap compiler package needs it, and reject output that would change LLMLang semantics (for example signed overflow accidentally emitted as C undefined behavior).

The set intersection is a necessary gate, not evidence that the whole compiler package fits it. Use the same typed SPG inputs and conformance cases to compare observable behavior across C11 and Rust. Compare deterministic emitted sources within the same route, not C text against Rust text. This decision does not change the Rust seed decision, the C11 self-rebuild gate, or the later independent LLVM path. JavaScript is not part of this bootstrap intersection.

### Automatic cleanup in bootstrap

Implement deterministic synchronous automatic cleanup for owned objects
on both C11 and Rust routes. Keep the source program intact. Derive the
live owners and destruction order at every normal return, early return
and ordinary error exit, including implicit and generated paths. A move
transfers the obligation without destroying the moved-out value. End
borrows before destruction. Destroy each live owner exactly once, invoking
its selected cleanup with exclusive access if it has one.

For a complete owner, cleanup precedes component destruction. Edition
`2.5.8.1.1` destroys parents then fields in layout declaration order.
The adopting order destroys fields in reverse declaration order then
parents in reverse declaration order. Apply the selected edition
recursively. On construction error, omit cleanup of the incomplete root,
destroy initialized parts in reverse completion order, then still-owned
input parameters in reverse signature order. A fatal trap carries no
new unwinding or cleanup guarantee.

If either source closure needs automatic cleanup, admission requires
`lang.cleanup` in B and in both qualified member sets. Verify each route against the required exit
traces, including partial construction, transfer and provider effects.
Withhold admission if either route lacks applicable evidence. A declaration
or host grant cannot establish support. The example minima remain unchanged.
This decision introduces no garbage collector, asynchronous cleanup,
provider grant or change of memory model or ABI.

For a reachable owned buffer or File operation, check the actual
provider, ownership effects and failure behavior on each member route.
Hosted C11 uses the standard allocator and platform file implementation.
Require evidence for the selected operations, including fatal reserve
failure and consuming close on a late error where applicable. A borrowed
stream confers no close authority. Keep these checks separate from the
feature intersection and from the availability of unrelated host services.

See the [host interface](016-compiler-bootstrap.md#minimal-hosted-c11-interface).
The [lifetime rules](054-structure-operations-and-object-behavior.md#lifetime-and-release) govern both routes. See the [review checklist](https://github.com/aivibeflow/LLMLang/blob/632a82fda2ff26f3a5f1c0f8878ae4a752a32d94/tools/bootstrap/cleanup-profile-checklist.md) for the original implementation question.

### Profile examples

These are **example feature sets** for the listed profile slices, not complete support declarations. They omit optional numeric, atomic and other features until the corresponding exact profiles pass admission for them. Real profiles may be smaller; guarantee every name they advertise.

| Profile | Textual `available_features` |
| --- | --- |
| `bare_compute` | `lang.indirect_call`, `lang.recursion` |
| `bare_board` | `hw.interrupts`, `hw.mmio`, `lang.indirect_call`, `lang.recursion` after provider admission |
| `bare_board_port_io` | `hw.interrupts`, `hw.mmio`, `hw.port_io`, `lang.indirect_call`, `lang.recursion` after provider admission on the exact x86 target |
| `mcu` | `hw.interrupts`, `hw.mmio` after provider admission; the core-only profile without those providers is `[]` |
| `core` | `lang.indirect_call`, `lang.recursion` |
| `core_tasks` | `lang.task_stackful`, `lang.indirect_call`, `lang.recursion`, `lang.task_stackless` |
| `js_core` | `[]`; candidate host-independent language core for direct ECMAScript output |
| `c_source_core` | `[]`; candidate core source-emission slice, not the full bootstrap allowlist |
| `rust_source_core` | `[]`; candidate core source-emission slice, not the full bootstrap allowlist |
| `c_bootstrap` | C11 member minimum: `lang.type.i64`, `lang.type.u64` |
| `rust_bootstrap` | Rust member minimum: `lang.type.i64`, `lang.type.u64` |
| `bootstrap` | Both member profiles must admit `lang.type.i64` and `lang.type.u64`; enforce the project allowlist within their intersection |

| `arch` | `os` | Example profile | Status or condition |
| --- | --- | --- | --- |
| `x86_64` | `linux` | `core` | Registered pair; example profile only |
| `aarch64` | `linux` | `core` | Registered pair; example profile only |
| `i686` | `linux` | `core` | Registered pair; example profile only |
| `x86_64` | `windows` | `core` | Registered pair; example profile only |
| `aarch64` | `windows` | `core` | Registered pair; example profile only |
| `aarch64` | `macos` | `core` | Registered pair; example profile only |
| `x86_64` | `macos` | `core` | Registered pair; example profile only |
| `aarch64` | `android` | `core` | Registered pair; example profile only |
| `armv7` | `android` | `core` | Registered pair; example profile only |
| `x86_64` | `android` | `core` | Registered pair; example profile only |
| `i686` | `android` | `core` | Registered pair; example profile only |
| `aarch64` | `ios` | `core` | Registered pair; example profile only |
| `aarch64` | `ios-simulator` | `core` | Registered pair; example profile only |
| `x86_64` | `ios-simulator` | `core` | Registered pair; example profile only |
| `thumbv7m` | `bare-metal` | `mcu` | Registered pair; board required |
| `thumbv7em` | `bare-metal` | `mcu` | Registered pair; board required |
| `xtensa-lx6` | `bare-metal` | `mcu` | Registered pair; board required |
| `riscv32` | `bare-metal` | `mcu` | Registered pair; board required |
| `wasm32` | `bare-metal` | `core` | Registered pair; import-free module |
| `wasm32` | `browser` | `core` | Registered pair; explicit browser host |
| `wasm32` | `wasi` | `core` | Registered pair; WASI Preview 1 with specified grants |
| `""` | `js-lang` | `js_core` | Registered pair; direct JS output with separately admitted host profiles |
| `""` | `c-lang` | `c_source_core` or `c_bootstrap` | Registered pair; pin language standard, C toolchain and eventual execution target; C11 for the bootstrap candidate |
| `""` | `rust-lang` | `rust_source_core` or `rust_bootstrap` | Registered pair; pin Rust edition, toolchain and eventual execution target |
| `i686` | `bare-metal` | `bare_compute`, `bare_board` or `bare_board_port_io` | Registered native pair; exact machine profile required |
| `x86_64` | `bare-metal` | `bare_compute`, `bare_board` or `bare_board_port_io` | Registered native pair; exact machine profile required |
| `aarch64` | `bare-metal` | `bare_compute` or `bare_board` | Registered native pair; exact machine profile required |

- `bare_compute` admits indirect calls and recursion only after validating the exact ABI and required stack properties; `bare_board` has the same language feature set plus `hw.mmio` and `hw.interrupts` once it supplies the exact providers. For x86, `bare_board_port_io` adds `hw.port_io` only when explicitly admitted. They do not implicitly supply any hosted providers. A freestanding profile must link its actual startup/runtime and reject any reachable hosted dependency it does not explicitly supply.
- `core` can have identical feature names on Linux, a mobile target and WebAssembly without making their libraries interchangeable. `core_tasks` is an optional expansion for runtimes that validate both forms of suspension; a stackless-only profile adds only `lang.task_stackless`. Local storage, clocks and other runtime contracts are checked separately.
- A WASI Preview 1 profile with read-only grants can pass the same language-feature test as a writable profile. Only the exact dependency and grant checks can approve a regular-file write. Browser and import-free WebAssembly also share the core feature set without sharing either provider.

### Read-only source profile discovery

Expose a dedicated read-only MCP query with input and output schemas in
`tools/list`. Keep existing inspection, parameter search and native target
selection unchanged. Use the following logical schema. Fields are required
unless conditional. The advertised schema supplies the wire spelling.

| Record | Fields and constraints |
| --- | --- |
| Request | Visible unified package name (text), expected publication version (hash), expected imports (complete map from slot key to exact version hash or null) and one selector. Select a source member by the empty architecture string and OS text `c-lang` or `rust-lang`, or select the composite by `target_profile = bootstrap`. |
| Response scope | Resolved package name, version and imports as above, configuration revision (opaque identifier when configured), completion state (complete or incomplete), compilation status `Unsupported` and an array of configured members keyed by source selector, restricted to the requested selection. Include the normalized declaration digest (hash) when a declaration can be formed. For incomplete results identify missing or incompatible prerequisites in diagnostics. |
| Member | Empty architecture, OS as above, exact profile digest (hash), LLMLang edition (version text), language component registry digest and feature registry digest (hashes), and declared available features (array of names). The profile reference binds the toolchain, runtime and execution target/ABI. Provider grants remain separate. |
| Complete composite | Exactly one C and one Rust member in that order, their declared intersection and the distinct configured project allowlist B (both arrays of names). Each member must match the publication edition and registries. Both signed and unsigned 64-bit features are required in B and B must fit the intersection. |

Use lowercase hexadecimal SHA-256 identities and unique feature names sorted by ASCII
bytes. Resolve declarations from the pinned configuration with publication
read access. Reject unauthorized access, stale pins and caller overrides.
Availability follows the selected profile. Package pins establish the
read context and confer no fixed release entitlement. Missing or incompatible
configuration yields no usable composite filter. Never infer availability
from registry membership, example minima or a single member.
Reject duplicate selectors and unknown or noncanonical feature lists.
Do not advertise a usable pair when either member is absent or stale.

The query changes no state and triggers no verification, publication or
build. A complete declaration alone cannot establish a candidate match or
authorize emission. Admission requires independent evidence for each
member on the same resolved source, including reachable cleanup. The
minimum remains `lang.type.i64` and `lang.type.u64`. Discovery alone
cannot qualify automatic cleanup.

[Discovery proposal](https://github.com/aivibeflow/LLMLang/blob/821b580ae0b04936d198bfbc6d144c67baf31a27/tools/bootstrap/source-profile-discovery-proposal.md) records the design discussion.

## Alternatives and consequences

A numeric bitmap makes ordering and encoding part of the format without helping authors read contracts or introducing capabilities safely. A ladder hides incomparable targets. Checking only the entry point's syntax misses dependencies and generated effects. Inferring direct textual features once, then validating the exact closure, supports quick discovery without weakening build checks. The cost is a versioned classifier and auditable lowering and provider summaries.

## Implementation and validation gates

- Enumerate the edition's complete typed capability surface and classify every entry as universal core or registered optional. Reject a missing mapping, a profile missing an advertised guarantee, and attempts to admit an incompatible profile as universal. Compare conforming native and software implementations of an optional format: they must require and advertise the same semantic flag. Test that optimization does not remove a source-semantic flag from `only_features` verification.
- Verify deterministic textual round-trips, index queries, empty/unknown distinction, rejection of duplicate or unknown names, and no numeric feature serialization.
- Insert or edit a function with no user annotation and verify immediate direct inference. Invalidate the summary and closure when their exact inputs change.
- Accept the sample allowlist for a fully resolved freestanding closure. Check a public-interface restriction against its provider and a structure/domain restriction against governed operations, including cases with intersecting allowlists and unavailable executable bindings. Reject disallowed transitive calls, an implicit cleanup edge, a startup-injected feature outside the allowlist, unbounded indirect calls, and a backend that adds a disallowed feature. Report assumption-dependent cases separately.
- Exercise a guarded accelerator, a software substitute and a deliberately unsupported CPU probe; check separate sync/async read/write, import-free WebAssembly and wrong host imports. Preserve exact binding priority and no silent substitution.
- Check all three source-emission OS values with empty `arch`. Reject a nonempty `arch` in source-emission requests and rows, a missing `arch` in native/WebAssembly requests, and an empty request `os`. Verify that the exact source-emission row wins over a fully portable row and that a native-only row cannot match. Reject browser/Node.js provider substitutions. Compare the same import-free generated ES module across the selected JS engines against the reference core semantics before admitting the `js_core` profile; do not infer support for optional features.
- Verify that an architecture-independent C11 output can be checked against separate native compilation profiles. Reject a nominally conforming C11 implementation that lacks a required typedef or provider unless the emitter supplies an admitted equivalent. Reject use of a feature available only to one emitter in the shared C/Rust bootstrap. Accept a common feature only with passing evidence on both routes. Exercise overflow, evaluation order, ownership, cleanup and equivalent observable outcomes on the same typed closure.
- Reject `target_profile = bootstrap` if either member is absent, unadmitted or fails the same input. Confirm that the composite receipt preserves both selected member identities and results. Reject a member missing either 64-bit type and verify exact boundary values, checked overflow, conversions and division on both routes. Exercise a different compatible member selection without changing the named profile or hard-coding the compiler package.
- Compare two profiles with the same language feature set but different hardware bindings, file grants or allocators; their provider checks must differ. Reject raw port I/O in ordinary Linux userspace and a profile with no port authorization. Verify that a mediated device call does not inherit raw port I/O and that adding `hw.port_io` to an allowlist alone cannot grant access. A freestanding build with a reachable unavailable hosted provider fails even if the feature allowlist passes.
- Validate a pinned machine before adopting its profile. Do not treat identifier registration or this accepted design as evidence that any new target boots.
