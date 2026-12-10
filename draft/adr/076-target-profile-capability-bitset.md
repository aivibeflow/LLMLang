# ADR-076 — Target profile capability bitset

- **Status** — Proposed
- **Date** — 2026-12-10
- **Scope** — Function compatibility discovery, target profile admission, and freestanding target identifiers
- **Related decisions** — [ADR-036](036-canonical-platform-identifiers.md), [ADR-038](038-composite-language-version.md), [ADR-049](049-simd-through-builtin.md), [ADR-050](050-function-target-scopes.md), [ADR-053](053-threads-coroutines-and-local-storage.md), [ADR-060](060-stdlib-io-sync-files.md), [ADR-072](072-stdlib-aio-async-files.md) (proposed), [ADR-073](073-unified-imports-and-foreign-calling-conventions.md), [ADR-075](075-content-addressed-binding-versions.md)
- **Research** — [RT-37 freestanding firmware](../../research/runtime-and-systems/RT-37/README.md), [RT-13 target capability analysis](../../research/compiler-and-translation/RT-13/TRANSLATION-AND-TARGET-BACKENDS.md#33-analyze-target-capabilities)

## Context

An agent targeting a specific board or WebAssembly host needs two answers: which source constructs it can use and which interfaces from the selected package versions can run there. Architecture and OS names do not describe the selected compiler, SDK, runtime, device configuration or host grants. A linear feature level cannot represent independent capabilities. A portable implementation should not be excluded because it has an optional hardware fast path.

## Proposed decision

Use `capabilities.v1` as a fixed registry of **22 meaningful bits**, indexed 0 through 21. Names use `hw.` for hardware, `lang.` for language/runtime, or `os.` for OS and host services. The registry table groups entries by prefix; explicit indices define mask positions. `os.mem` retains index 4. Bus addresses, instruction sets, peripheral identifiers, exact ABIs and host-import signatures remain typed facts. A bit is an obligation on, or a guarantee of, the exact build profile. It is not a permission grant, a proof status, a statement about hardware acceleration or an edition selector.

Represent a mask logically as an unsigned integer in `0..0x3fffff`. Canonical interchange is `0x` followed by six lowercase hexadecimal digits, with bit 0 least significant. The high two positions of the text encoding are padding and must be zero; there are no reserved capability slots. Require the registry identifier alongside each mask. Reject malformed, out-of-range or unknown-registry masks; do not silently truncate or translate them. An admitted zero mask means no requirements in this registry, not unknown metadata. Changing the registry requires an explicit new registry version.

| Bit | Group | Stable name | What the profile must supply if required |
| --- | --- | --- | --- |
| 0 | Hardware | `hw.mmio` | Access to admitted memory-mapped device registers |
| 1 | Hardware | `hw.interrupts` | Delivery and handling of admitted hardware interrupts |
| 2 | Language/runtime | `lang.indirect_call` | Reachable indirect calls left after lowering or specialization |
| 3 | Language/runtime | `lang.recursion` | Reachable recursion left after lowering |
| 5 | Language/runtime | `lang.task_stackless` | A stackless-task executor |
| 6 | Language/runtime | `lang.fiber_stackful` | A stackful-fiber executor |
| 7 | Language/runtime | `lang.fls` | Fiber-local storage under the selected execution contract |
| 4 | OS/host | `os.mem` | A heap allocator supplied by the selected OS, host, or runtime outside the resolved code; does not imply virtual memory or prohibit internal allocation |
| 8 | OS/host | `os.threads` | Host or OS thread creation and execution |
| 9 | OS/host | `os.tls` | Thread-local storage under the selected thread/ABI contract |
| 10 | OS/host | `os.time.monotonic` | An admitted monotonic clock |
| 11 | OS/host | `os.time.wall_clock` | An admitted civil-time clock source |
| 12 | OS/host | `os.fs.sync.read` | Synchronous regular-file reads through an admitted provider |
| 13 | OS/host | `os.fs.sync.write` | Synchronous regular-file writes through an admitted provider |
| 14 | OS/host | `os.fs.async.read` | Asynchronous regular-file reads under the selected completion contract |
| 15 | OS/host | `os.net.tcp` | TCP through the selected provider |
| 16 | OS/host | `os.net.udp` | UDP through the selected provider |
| 17 | OS/host | `os.process.spawn` | Creation of a separate process |
| 18 | OS/host | `os.ffi.native` | Calls through an admitted native ABI |
| 19 | OS/host | `os.host_imports` | Explicit imports from the execution host |
| 20 | OS/host | `os.dynamic_load` | Dynamic loading of libraries at runtime |
| 21 | OS/host | `os.fs.async.write` | Asynchronous regular-file writes under the selected completion contract |

The four file bits are independent. Set a bit only when the exact provider and its grants admit that operation in that mode. An async-read-only provider exposes bit 14, not synchronous reads or either write. An async-write-only provider exposes bit 21, not asynchronous reads. An adapter may advertise an additional mode only after it satisfies that mode's completion, scheduling, and applicable cancellation and ownership contracts. In particular, a blocking operation behind an asynchronous-looking wrapper is not sufficient. The mask is a coarse capability guarantee and does not authorize access to any particular path or handle.

There are no bits for numeric formats, SIMD instruction sets or ordinary atomics. Report source-type and lowering support under the selected language edition and toolchain. A contract-preserving software implementation does not require the capability it replaces. Include any other dependencies of that implementation. A direct ISA requirement, a lock-free guarantee or a required atomic memory order remains an exact predicate, even if the mask is zero. Hardware availability, resource budgets and authorization are checked separately.

### Target names and candidate masks

Propose the explicit `os = "bare-metal"` for freestanding targets. It is not the empty OS wildcard, not a Linux process, and not an implicit RTOS profile. Keep the existing binding keys. Propose the native architecture spellings in the matrix below; the board/SoC, ISA details, ABI, startup, memory map and runtime are resolved separately. `thumbv7m` covers the STM32F103 pilot, `thumbv7em` covers the STM32F407 pilot, and `xtensa-lx6` covers original ESP32 pilot work, not all ESP32 products. The `riscv32` row requires an exact SoC, ISA extensions and ABI; it does not imply support for all ESP32-C3/C6 devices.

Propose `wasm32` with `bare-metal` for an import-free freestanding module, and distinct `browser` and `wasi` OS-column values for named execution environments. The freestanding module still needs a WebAssembly engine, but assumes no host services and must have no imports. Browser and WASI rows must never substitute for each other. [WebAssembly core modules](https://webassembly.github.io/spec/core/syntax/modules.html) define the import boundary; [WASI](https://github.com/WebAssembly/WASI) defines a separate system interface.

The following are proposed baseline **profile targets**, not current Toolchain or device support. They are reusable test vectors. A build must still resolve an exact admitted profile, with evidence for every advertised bit, before it can use the mask. A missing admitted profile yields unknown availability. A pair alone must not grant the baseline.

| Profile | Set bits | Mask |
| --- | --- | --- |
| `desktop` | 2, 3, 4, 8, 9, 10, 11, 12, 13, 15, 16, 17, 18, 20 | `0x17bf1c` |
| `mobile` | 2, 3, 4, 8, 9, 10, 11, 12, 13, 15, 16, 18 | `0x05bf1c` |
| `mcu` | 0, 1 | `0x000003` |
| `freestanding` | 2, 3 | `0x00000c` |
| `browser` | 2, 3, 19 | `0x08000c` |
| `wasi` | 2, 3, 10, 11, 12, 13, 19 | `0x083c0c` |
| `desktopTasks` | 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 15, 16, 17, 18, 20 | `0x17bffc` |

| `arch` | `os` | Baseline profile | Mask | Status or condition |
| --- | --- | --- | --- | --- |
| `x86_64` | `linux` | `desktop` | `0x17bf1c` | Existing pair; proposed profile |
| `aarch64` | `linux` | `desktop` | `0x17bf1c` | Existing pair; proposed profile |
| `i686` | `linux` | `desktop` | `0x17bf1c` | Existing pair; proposed profile |
| `x86_64` | `windows` | `desktop` | `0x17bf1c` | Existing pair; proposed profile |
| `aarch64` | `windows` | `desktop` | `0x17bf1c` | Existing pair; proposed profile |
| `aarch64` | `macos` | `desktop` | `0x17bf1c` | Existing pair; proposed profile |
| `x86_64` | `macos` | `desktop` | `0x17bf1c` | Existing pair; proposed profile |
| `aarch64` | `android` | `mobile` | `0x05bf1c` | Existing pair; proposed profile |
| `armv7` | `android` | `mobile` | `0x05bf1c` | Existing pair; proposed profile |
| `x86_64` | `android` | `mobile` | `0x05bf1c` | Existing pair; proposed profile |
| `i686` | `android` | `mobile` | `0x05bf1c` | Existing pair; proposed profile |
| `aarch64` | `ios` | `mobile` | `0x05bf1c` | Existing pair; proposed profile |
| `aarch64` | `ios-simulator` | `mobile` | `0x05bf1c` | Existing pair; proposed profile |
| `x86_64` | `ios-simulator` | `mobile` | `0x05bf1c` | Existing pair; proposed profile |
| `thumbv7m` | `bare-metal` | `mcu` | `0x000003` | Proposed pair; board required |
| `thumbv7em` | `bare-metal` | `mcu` | `0x000003` | Proposed pair; board required |
| `xtensa-lx6` | `bare-metal` | `mcu` | `0x000003` | Proposed pair; board required |
| `riscv32` | `bare-metal` | `mcu` | `0x000003` | Proposed pair; board required |
| `wasm32` | `bare-metal` | `freestanding` | `0x00000c` | Proposed pair; import-free module |
| `wasm32` | `browser` | `browser` | `0x08000c` | Proposed pair; explicit browser host |
| `wasm32` | `wasi` | `wasi` | `0x083c0c` | Proposed pair; WASI Preview 1 with specified grants |

- `desktop` requires a hosted runtime with the listed services, including a loader and process creation. `mobile` limits file and socket services to its admitted sandbox providers; it does not advertise process creation or dynamic loading. Neither baseline assumes async file I/O or a LLMLang task executor. `desktopTasks` is an optional runtime variant with both executor models and FLS, only after admitting those providers. None of these rows claims unrestricted OS access.
- `mcu` requires a validated board runtime with MMIO and interrupts. With no board/runtime admission, those bits are not available. No heap, executor, clock, networking or filesystem service is presumed. A BSP may supply additional capabilities in a distinct profile; for example, the same board with an admitted monotonic clock has mask `0x000403`. An RTOS configuration requires its own admission policy and is not inferred from the MCU name.
- `browser` assumes an explicit host-import contract, not generic file, socket or clock access. `wasi` is a Preview 1 profile with admitted realtime and monotonic clocks and a configured directory with synchronous regular-file read and write grants. Read-only variants remove the synchronous write bit (`0x081c0c`); profiles without those file grants remove both synchronous file bits (`0x080c0c`). Neither variant gains asynchronous file bits. Both profiles still check exact imports and grants.

### Profile identity and requirement summaries

No semantic SPG table, binding key, ImplHash or VersionHash field is added. These are logical Toolchain records and derived evidence, not authored function metadata.

| Profile field | Logical type | Constraint |
| --- | --- | --- |
| `profile_id` | nonempty ASCII identifier | Unique name for a selected content pin within a Toolchain catalog snapshot |
| `profile_digest` | SHA-256 digest | Primary identity; computed over the canonical, domain-separated content excluding this digest |
| `arch`, `os` | nonempty ASCII identifiers | Required registered pair; no wildcards |
| `environment_digest` | SHA-256 digest | References the exact environment definition: backend target and ABI, SDK/runtime/BSP or host adaptors, grants, board/startup facts where applicable |
| `toolchain_digest` | SHA-256 digest | Pins the producer and its lowering implementation and capability rules |
| `language_version` | exact language version | Required; resolve with the component registry digest using ordinary edition rules |
| `language_component_registry_digest` | SHA-256 digest | Required exact component registry |
| `capability_registry` | identifier | Exactly `capabilities.v1` |
| `available_mask` | v1 mask | Required; set only for admitted guarantees of this profile |
| `admission_receipt_digest` | SHA-256 digest | Required reference to checked evidence for the environment, toolchain, edition and advertised mask |

The profile digest uses the canonical typed encoding of the adopting Toolchain profile with domain `llmlang-target-profile-v1`; compare the complete canonical payload on reuse. A receipt is verified against the asserted fields other than the digest of the receipt itself and the enclosing profile digest, avoiding self-reference. Changes to toolchain inputs, runtime grants or relevant providers require a new pin.

For catalog discovery, a requirement result is scoped to an exact interface revision and selected `ImplHash` in the exact `profile_digest`, with the resolved dependency and lifecycle closure digest. It contains a status (`compatible`, `incompatible`, or `unknown`), a nullable `required_mask` in the profile's registry (null when it could not be derived), and the list of missing bits or unresolved exact requirements. No incomplete derivation is reported as compatible. The closure digest commits to the selected reachable implementations, dependency versions/snapshots, foreign bindings and startup/initializer/cleanup paths required by the build. Results for one exact dependency closure must not stand in for another.

### Build and discovery rules

1. Resolve the requested profile and select bindings under the existing exact/partial/wildcard priority. Preserve ambiguity diagnostics and exact direct-call restrictions. An incompatible binding at the selected priority does not silently select a lower-priority provider.
2. Derive and union mandatory bits from the typed, target-resolved reachable closure of the selected implementation, including statics, implicit cleanup, runtime routines and foreign calls. Drop code only when the specialization or an admitted guard justifies it. For an optional accelerated path, the backend must check that the guard dominates the operation and preserves the same contract with its fallback. A routine that probes CPU features must itself be valid on the target; an unconditionally emitted `CPUID` cannot be admitted on a non-x86 target just because the probed fast path has a fallback.
3. Check `required_mask & available_mask == required_mask`. Validate exact typed predicates as well, including target instructions, ABI, host grants, scope of device access, resources and all applicable behavioral contracts. Fail closed if a mandatory dependency or unknown condition cannot be established. A static bit never substitutes for runtime permission or a verified contract.
4. Expose a source-support query for the selected edition/profile and an interface-discovery query against exact selected package versions. The latter reports the eligible implementation and why it is compatible or not, or why the answer is unknown. Use the same resolver for discovery and build. A cached index can over-return candidates, but only exact validation may report a match.

```mermaid
flowchart LR
    T["Exact admitted target profile"] --> R["Resolve scoped bindings"]
    P["Selected package versions"] --> R
    R --> D["Derive requirements over the reachable closure"]
    D --> M["Check mask and exact predicates"]
    T --> M
    M --> A["Report compatible, incompatible, or unknown"]
```

The mask is a cheap test inside the resolver. It does not choose providers or replace exact deployment validation.

## Alternatives and consequences

A ladder such as `L0..Ln` hides incomparable profiles, such as a board with MMIO and a browser host with imports. Tagging whole platforms on each function duplicates provider metadata and does not model software fallbacks. An unrestricted predicate language would be more expressive but is not necessary for the first catalog filter. This proposal keeps the stable, small mask while retaining typed exact facts for decisions the mask cannot encode.

## Validation before acceptance

- Verify that all 22 names and positions are unique and contiguous; recompute all matrix masks from their bit lists; reject wrong registries, excess width and wildcard build targets.
- Exercise all registered hosted pairs and proposed freestanding/hosted-Wasm pairs as profile-resolution fixtures. Reject an MCU request without an admitted board profile and a browser/WASI mix-up. Test read-only WASI, async-read-only and async-write-only providers, and a missing exact import. Reject a sync read on an async-only provider, and an async write when the profile only provides async reads or sync writes. Verify all numeric baseline masks remain unchanged when async bits are unset.
- Check a software fallback, a guarded native fast path, an unsupported unconditional CPU probe, and equivalent decision results for catalog discovery and build. Check a missing transitive capability, a change to the selected provider version, and a dependency needed only by initialization or cleanup.
- Preserve exact binding priority and no silent fallback. Check that evidence for one profile, toolchain, runtime grant set or dependency closure cannot be applied to another. Treat these acceptance tests as pending; adding this proposal does not admit a target or change the compiler.
