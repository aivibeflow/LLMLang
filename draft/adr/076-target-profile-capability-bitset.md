# ADR-076 — Textual target capabilities and feature-restricted contracts

- **Status** — Proposed
- **Date** — 2026-12-10
- **Scope** — Named target capabilities, automatically derived function metadata, compile-time feature allowlists and freestanding target profiles
- **Related decisions** — [ADR-026](026-structure-contracts-and-invariant-verification.md), [ADR-029](029-caller-scoped-verification-obligations.md), [ADR-036](036-canonical-platform-identifiers.md), [ADR-037](037-scalar-contract-language.md), [ADR-038](038-composite-language-version.md), [ADR-049](049-simd-through-builtin.md), [ADR-050](050-function-target-scopes.md), [ADR-053](053-threads-coroutines-and-local-storage.md), [ADR-060](060-stdlib-io-sync-files.md), [ADR-072](072-stdlib-aio-async-files.md) (proposed), [ADR-073](073-unified-imports-and-foreign-calling-conventions.md), [ADR-075](075-content-addressed-binding-versions.md)
- **Research** — [RT-13 target capability analysis](../../research/compiler-and-translation/RT-13/TRANSLATION-AND-TARGET-BACKENDS.md#33-analyze-target-capabilities), [RT-37 freestanding firmware](../../research/runtime-and-systems/RT-37/README.md), [RT-38 kernels](../../research/runtime-and-systems/RT-38/README.md)

## Context

An agent targeting a kernel, board or WebAssembly host needs to know which source constructs are available and which interfaces from the selected package versions can run there. Architecture and OS names do not describe the runtime, hardware or host grants. A linear feature level cannot represent independent capabilities. Function authors should not need to maintain capability annotations, and the kernel project must be able to enforce its subset across dependencies, not just in its entry point's source.

## Proposed decision

### Textual feature registry

A feature flag is a stable, case-sensitive ASCII name such as `hw.mmio`. The grammar is `(hw|lang|os)\.[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)*`. The registry identifies each feature by its full name. **No flag has a bit position, ordinal, or numeric encoding.** Every persisted or exchanged feature set is a unique array of complete strings sorted by ASCII bytes; this includes SPG-derived metadata, profiles, contract payloads, indexes and receipts. Text names remain strings inside binary containers. New names do not renumber or silently change existing names. An empty set means a completed result with no features; unknown analysis is represented separately. Reject unregistered names, duplicates in contract source, aliases, and noncanonical stored lists. The exact registry revision is pinned by digest in analysis, profiles and evidence; a change to the meaning of an existing name requires explicit migration or a new name. The list below is the initial vocabulary, not a closed numeric address space.

| Group | Stable name | What the profile must supply when required |
| --- | --- | --- |
| Hardware | `hw.mmio` | Access to admitted memory-mapped device registers |
| Hardware | `hw.interrupts` | Delivery and handling of admitted hardware interrupts |
| Language/runtime | `lang.indirect_call` | Reachable indirect calls left after lowering or specialization |
| Language/runtime | `lang.recursion` | Reachable recursion left after lowering |
| Language/runtime | `lang.task_stackless` | A stackless-task executor |
| Language/runtime | `lang.fiber_stackful` | A stackful-fiber executor |
| Language/runtime | `lang.fls` | Fiber-local storage under the selected execution contract |
| OS/host | `os.mem` | A heap allocator supplied by the selected OS, host, or runtime outside the resolved code; does not imply virtual memory or prohibit internal allocation |
| OS/host | `os.threads` | Host or OS thread creation and execution |
| OS/host | `os.tls` | Thread-local storage under the selected thread/ABI contract |
| OS/host | `os.time.monotonic` | An admitted monotonic clock |
| OS/host | `os.time.wall_clock` | An admitted civil-time clock source |
| OS/host | `os.fs.sync.read` | Synchronous regular-file reads through an admitted provider |
| OS/host | `os.fs.sync.write` | Synchronous regular-file writes through an admitted provider |
| OS/host | `os.fs.async.read` | Asynchronous regular-file reads under the selected completion contract |
| OS/host | `os.process.spawn` | Creation of a separate process |
| OS/host | `os.ffi.native` | Calls through an admitted native ABI |
| OS/host | `os.dynamic_load` | Dynamic loading of libraries at runtime |
| OS/host | `os.fs.async.write` | Asynchronous regular-file writes under the selected completion contract |

Numeric formats, optional SIMD and ordinary atomics do not have platform flags simply because a backend uses them. A contract-preserving software substitute does not require the capability it has replaced, but its own calls and requirements still count. Exact instructions, memory orders, lock-free guarantees, interrupt context, device identities, memory maps, ABIs, and resource limits remain typed checks. Synchronous and asynchronous reads and writes are four independent features: an async-read-only provider never authorizes a sync read or any write. Native ABI calls use `os.ffi.native`; exact foreign symbols and calling conventions are still validated. Network access uses the normal exact library, import and device resolution rules; no generic network or protocol flags are defined. A policy that forbids network access must check the applicable effects of reachable code and foreign providers. Passing `only_features` alone does not establish that no network effect occurs. Host imports are a separate exact list of module, name, signature and required behavior/grants, not a general flag. The freestanding profiles below forbid unresolved or external execution-host imports; this does not forbid ordinary exact calls to linked LLMLang packages.

### Automatic inference at SPG insertion

On every function insertion or replacement, the Toolchain type-checks the canonical body under the package edition and derives its **direct** features immediately, in the same authoring transaction. Walk typed operations and classify intrinsics and foreign calls against exact reviewed provider metadata. For a conditional body, the direct summary includes features from any arm not ruled out in that analysis context. Summaries do not depend on author-supplied feature lists. Recompute affected direct summaries if the canonical implementation, applicable edition, rules, or declarations change; recompute resolved summaries when binding, specialization, target, toolchain, startup or reachable dependencies change. An authorized authoring draft may retain an incomplete analysis with diagnostics; an incomplete summary is never a compatibility claim and cannot satisfy an applicable `only_features` check.

The proposed persistent SPG projection `FUNCTION_FEATURES` is Toolchain-written, reconstructible, and separate from authoritative function semantics. Its full logical row is below. Do not add a duplicate authoritative feature field to `FUNCTIONS`: direct use depends on the analysis context, and transitive use depends on target, bindings and dependencies. A query may join the projection and return read-only feature metadata beside the function.

| Column | Type | Constraints |
| --- | --- | --- |
| `impl_hash` | SHA-256 digest | Required; foreign key to the exact implementation in `FUNCTIONS`; part of the primary key |
| `analysis_context_digest` | SHA-256 digest | Required; part of the primary key; commits to the source edition, component and feature registries, inference rules/toolchain and exact declaration/primitive metadata used by direct analysis |
| `status` | `complete` or `incomplete` | Required; `incomplete` never admits a build claim |
| `direct_features` | array of ASCII strings or null | Required field; canonical textual set when complete, including an explicit empty array; null when incomplete |
| `diagnostics` | array of UTF-8 strings | Required; nonempty when incomplete; deterministic ordering by source location and diagnostic code before rendering |

The primary key is `(impl_hash, analysis_context_digest)`. Store feature names as text in every codec; reject stale rows or rederive them from authoritative inputs. The canonical direct summary is derived and is not an input to ImplHash, VersionHash or ContractHash. The author-written `only_features` clause itself is contract semantics and does participate in ContractHash. No physical SPG encoding is registered by this proposal.

The exact build profile pins `arch`, `os`, edition, toolchain, backend/ABI, board or execution environment, runtime, exact grants and the feature registry. Its `available_features` is a canonical textual set supported by checked admission evidence for that profile. A resolved closure receipt binds the root, selected interfaces and implementations, dependency versions/snapshots, exact imports, profile and toolchain digests, rule/registry revisions, and the final reachable features. Cache only that exact context. The catalog query returns eligible public interfaces after resolving the same profile and selected package versions, not just after inspecting a function's direct summary.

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

1. Resolve exact implementations and reachable imports using existing binding priority. Include direct and indirect calls, all possible selected indirect callees (or refuse if their set cannot be bounded), instantiated generic bodies, required startup and static initializers, implicit cleanup, runtime helpers and backend-introduced operations. For recursion or cycles, compute reachability and a monotone set union to a fixed point. Do not treat unknown or opaque edges as empty. A foreign or runtime summary is admissible only when exact implementation and evidence or recorded trust apply to this profile; any trust remains visible in the receipt. Report assumption-dependent results separately from checked closure. A trust-only summary can support a conditional preview, but cannot discharge a strict `only_features` build or publication gate.
2. Compute the resolved textual feature set from the actual retained code and its dependencies. A fast path eliminated at specialization can be omitted. For a runtime guard, any still-reachable accelerated arm counts if it uses a registered feature. A CPU-feature probe must itself be valid on the target. For every applicable `only_features` clause, check `reachable_features ⊆ allowed_features` on the complete reachable closure of the executable subject governed by that clause. Separately check `reachable_features ⊆ available_features` and all exact target and import requirements. Neither containment check replaces ABI, contract, compiler or deployment validation.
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

For example, the kernel entry-point clause above rejects a dependency on an external heap allocator when its feature `os.mem` is reached only through a static initializer. It also rejects a file write hidden in cleanup. It does not reject a package merely because another unreachable export needs files. A checked build with full evidence establishes that this exact reachable image stays within the allowlist. The allowlist alone cannot make a kernel buildable: a chosen machine still needs compatible startup, ABI, linker, interrupt/MMIO support and other necessary target guarantees.

### Candidate `arch/os` profiles

Keep the existing selector keys and explicit priority. `os = "bare-metal"` is a proposed nonempty value for freestanding targets, not a wildcard or implicit RTOS. A pair identifies a family, not a guarantee of any feature. An exact native machine must pin hardware or emulator, ISA/ABI, startup, memory map, interrupt provider and runtime. `thumbv7m` and `thumbv7em` refer to the STM32F103 and STM32F407 pilot families; `xtensa-lx6` refers to original ESP32 pilot work, and `riscv32` still needs an exact SoC and ISA. For `i686` and `x86_64`, port I/O is an exact requirement distinct from MMIO; for `aarch64`, exception level, interrupt controller and machine memory map are exact predicates. Propose separate `wasm32` environments `bare-metal`, `browser` and `wasi`: an import-free WebAssembly core module still needs an engine, but no host services. See [WebAssembly core modules](https://webassembly.github.io/spec/core/syntax/modules.html) and [WASI](https://github.com/WebAssembly/WASI).

These are proposed **example available sets**, not currently supported declarations. Real profiles may be smaller and require proof of each advertised capability.

| Profile | Textual `available_features` |
| --- | --- |
| `bare_compute` | `lang.indirect_call`, `lang.recursion` |
| `bare_board` | `hw.interrupts`, `hw.mmio`, `lang.indirect_call`, `lang.recursion` |
| `mcu` | `hw.interrupts`, `hw.mmio` |
| `desktop` | `lang.indirect_call`, `lang.recursion`, `os.dynamic_load`, `os.ffi.native`, `os.fs.sync.read`, `os.fs.sync.write`, `os.mem`, `os.process.spawn`, `os.threads`, `os.time.monotonic`, `os.time.wall_clock`, `os.tls` |
| `mobile` | `lang.indirect_call`, `lang.recursion`, `os.ffi.native`, `os.fs.sync.read`, `os.fs.sync.write`, `os.mem`, `os.threads`, `os.time.monotonic`, `os.time.wall_clock`, `os.tls` |
| `wasi` | `lang.indirect_call`, `lang.recursion`, `os.fs.sync.read`, `os.fs.sync.write`, `os.time.monotonic`, `os.time.wall_clock` |
| `browser` | `lang.indirect_call`, `lang.recursion` |
| `wasm_freestanding` | `lang.indirect_call`, `lang.recursion` |
| `desktop_tasks` | `lang.fiber_stackful`, `lang.fls`, `lang.indirect_call`, `lang.recursion`, `lang.task_stackless`, `os.dynamic_load`, `os.ffi.native`, `os.fs.sync.read`, `os.fs.sync.write`, `os.mem`, `os.process.spawn`, `os.threads`, `os.time.monotonic`, `os.time.wall_clock`, `os.tls` |

| `arch` | `os` | Example profile | Status or condition |
| --- | --- | --- | --- |
| `x86_64` | `linux` | `desktop` | Existing pair; proposed profile |
| `aarch64` | `linux` | `desktop` | Existing pair; proposed profile |
| `i686` | `linux` | `desktop` | Existing pair; proposed profile |
| `x86_64` | `windows` | `desktop` | Existing pair; proposed profile |
| `aarch64` | `windows` | `desktop` | Existing pair; proposed profile |
| `aarch64` | `macos` | `desktop` | Existing pair; proposed profile |
| `x86_64` | `macos` | `desktop` | Existing pair; proposed profile |
| `aarch64` | `android` | `mobile` | Existing pair; proposed profile |
| `armv7` | `android` | `mobile` | Existing pair; proposed profile |
| `x86_64` | `android` | `mobile` | Existing pair; proposed profile |
| `i686` | `android` | `mobile` | Existing pair; proposed profile |
| `aarch64` | `ios` | `mobile` | Existing pair; proposed profile |
| `aarch64` | `ios-simulator` | `mobile` | Existing pair; proposed profile |
| `x86_64` | `ios-simulator` | `mobile` | Existing pair; proposed profile |
| `thumbv7m` | `bare-metal` | `mcu` | Proposed pair; board required |
| `thumbv7em` | `bare-metal` | `mcu` | Proposed pair; board required |
| `xtensa-lx6` | `bare-metal` | `mcu` | Proposed pair; board required |
| `riscv32` | `bare-metal` | `mcu` | Proposed pair; board required |
| `wasm32` | `bare-metal` | `wasm_freestanding` | Proposed pair; import-free module |
| `wasm32` | `browser` | `browser` | Proposed pair; explicit browser host |
| `wasm32` | `wasi` | `wasi` | Proposed pair; WASI Preview 1 with specified grants |
| `i686` | `bare-metal` | `bare_compute` or `bare_board` | Proposed native target; exact machine profile required |
| `x86_64` | `bare-metal` | `bare_compute` or `bare_board` | Proposed native target; exact machine profile required |
| `aarch64` | `bare-metal` | `bare_compute` or `bare_board` | Proposed native target; exact machine profile required |

- `bare_compute` admits indirect calls and recursion only after validating the exact ABI and required stack properties; `bare_board` also admits MMIO and interrupts on the selected machine. Neither assumes filesystem, heap, networking or executors. A profile supplying an allocator explicitly may add `os.mem`. A linked allocator that needs no provider is not itself a requirement for `os.mem`.
- `desktop` and `mobile` include synchronous file read/write only after admitting the corresponding providers; `mobile` does not assume process spawn or dynamic loading. Neither assumes async file I/O or executors; `desktop_tasks` is an explicit executor variant.
- The example `wasi` uses Preview 1 with admitted clocks and synchronous regular-file read/write grants; read-only removes `os.fs.sync.write`, and no-file removes both. The `browser` profile relies on the exact browser import list and does not promise generic file or socket services. Equal feature sets do not make those import environments interchangeable.

## Alternatives and consequences

A numeric bitmap makes ordering and encoding part of the format without helping authors read contracts or introducing capabilities safely. A ladder hides incomparable targets. Checking only the entry point's syntax misses dependencies and generated effects. Inferring direct textual features once, then validating the exact closure, supports quick discovery without weakening build checks. The cost is a versioned classifier and auditable lowering and provider summaries.

## Validation before acceptance

- Verify deterministic textual round-trips, index queries, empty/unknown distinction, rejection of duplicate or unknown names, and no numeric feature serialization.
- Insert or edit a function with no user annotation and verify immediate direct inference. Invalidate the summary and closure when their exact inputs change.
- Accept the sample allowlist for a fully resolved freestanding closure. Check a public-interface restriction against its provider and a structure/domain restriction against governed operations, including cases with intersecting allowlists and unavailable executable bindings. Reject disallowed transitive calls, an implicit cleanup edge, startup that reaches `os.mem`, unbounded indirect calls, and a backend that adds a disallowed feature. Report assumption-dependent cases separately.
- Exercise a guarded accelerator, a software substitute and a deliberately unsupported CPU probe; check separate sync/async read/write, import-free WebAssembly and wrong host imports. Preserve exact binding priority and no silent substitution.
- Validate a pinned machine before adopting its profile. Do not treat this proposal as evidence that any new target boots.
