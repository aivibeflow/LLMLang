# Architecture Decisions

<!-- begin ADR list -->
- [ADR-014: Git repository representation and semantic merge](adr/014-git-semantic-merge.md) — Accepted on 2026-11-25.
- [ADR-015: Toolchain Server and semantic development API](adr/015-toolchain-server-semantic-api.md) — Accepted on 2026-11-25.
- [ADR-016 — Bootstrap the LLMLang compiler from source](adr/016-compiler-bootstrap.md) — Accepted on 2026-11-25.
- [ADR-017 — Default object format for agent interaction through MCP](adr/017-mcp-agent-object-format.md) — Accepted on 2026-11-23.
- [ADR-018 — Formal verification backends](adr/018-formal-verification-backends.md) — Accepted on 2026-11-25.
- [ADR-019 — Bidirectional native library interoperability](adr/019-bidirectional-native-library-abi.md) — Accepted on 2026-11-25.
- [ADR-020 — Immutable semantic objects and calls pinned by ImplHash](adr/020-immutable-objects-and-implhash-calls.md) — Accepted on 2026-11-25.
- [ADR-021 — Structures and target data layout](adr/021-structures-and-data-layout.md) — Accepted on 2026-11-25.
- [ADR-022 — Syntax dialects with shared semantics](adr/022-syntax-dialects-and-shared-semantics.md) — Accepted on 2026-11-25.
- [ADR-023 — Immutable components and single-version Toolchain compatibility](adr/023-immutable-components-and-toolchain-compatibility.md) — Accepted on 2026-11-20.
- [ADR-024 — Package directories and indexed Protobuf dumps](adr/024-package-directory-and-protobuf-dumps.md) — Accepted on 2026-11-26.
- [ADR-025 — Optional embedded library contracts](adr/025-optional-embedded-library-contract.md) — Accepted on 2026-11-26.
- [ADR-026 — Structure contracts and invariant verification](adr/026-structure-contracts-and-invariant-verification.md) — Accepted on 2026-11-26.
- [ADR-027 — Relational projection for the scalar SPG](adr/027-scalar-spg-relational-projection.md) — Accepted on 2026-11-26.
- [ADR-028 — Relational projection for structures](adr/028-structure-relational-projection.md) — Accepted on 2026-11-26.
- [ADR-029 — Caller-scoped verification obligations](adr/029-caller-scoped-verification-obligations.md) — Accepted on 2026-11-26.
- [ADR-030 — Per-table package dumps and optional JSON text dumps](adr/030-per-table-package-dumps.md) — Accepted on 2026-11-26.
- [ADR-031 — LLMLang Server and MCP package authoring for the MVP](adr/031-llmlang-server-mcp-package-authoring.md) — Accepted on 2026-11-26.
- [ADR-032 — Program packages with bound `main` or `_entry` interfaces](adr/032-program-package-main.md) — Accepted on 2026-11-26.
- [ADR-033 — Store function signatures in a separate table](adr/033-function-signature-storage.md) — Accepted on 2026-11-27.
- [ADR-034 — Prefix built-in function names with `builtin__`](adr/034-built-in-function-prefix.md) — Accepted on 2026-11-27.
- [ADR-035 — Select platform-specific implementations through bindings](adr/035-platform-specific-bindings.md) — Accepted on 2026-11-27.
- [ADR-036 — Split binding targets into architecture and operating system](adr/036-canonical-platform-identifiers.md) — Accepted on 2026-11-27.
- [ADR-037 — Define the scalar function contract language](adr/037-scalar-contract-language.md) — Accepted on 2026-11-28.
- [ADR-038 — Version LLMLang through language components](adr/038-composite-language-version.md) — Accepted on 2026-11-28.
- [ADR-039 — Compile and verify one versioned LLMLang program](adr/039-unified-compilation-and-contract-verification.md) — Accepted on 2026-11-29.
- [ADR-040 — Record native primitive contracts and trust at the verification boundary](adr/040-native-primitive-contracts.md) — Accepted on 2026-11-29.
- [ADR-041 — Record executable entry-point observations as process cases](adr/041-entry-point-process-cases.md) — Accepted on 2026-11-29.
- [ADR-042 — Require proofs for implicit fixed-width integer narrowing](adr/042-fixed-width-integer-conversions.md) — Accepted on 2026-11-29.
- [ADR-043 — Specify versioned binary floating-point formats](adr/043-versioned-binary-floating-point-formats.md) — Accepted on 2026-11-29.
- [ADR-044 — Verify floating-point function contracts](adr/044-floating-point-contract-verification.md) — Accepted on 2026-11-29.
- [ADR-045 — Bind and specialize generic builtin interfaces](adr/045-generic-builtin-interfaces.md) — Accepted on 2026-11-29.
- [ADR-046 — Define parametric user functions](adr/046-generic-user-functions.md) — Accepted on 2026-12-08.
- [ADR-047 — Add the x87 extended floating-point type](adr/047-x87-extended-floating-point.md) — Accepted on 2026-11-30.
- [ADR-048 — Use U-prefixed fixed-width unsigned integers](adr/048-unsigned-integer-type-spelling.md) — Accepted on 2026-11-30.
- [ADR-049 — Expose portable SIMD through libm](adr/049-simd-through-builtin.md) — Accepted on 2026-11-30.
- [ADR-050 — Scope function implementations to build targets](adr/050-function-target-scopes.md) — Accepted on 2026-11-30.
- [ADR-051 — Verify SSE and AVX intrinsic contracts and CPU dispatch](adr/051-verify-sse-intrinsics.md) — Accepted on 2026-12-08.
- [ADR-052 — Define ownership and the shared-memory model](adr/052-ownership-and-memory-model.md) — Accepted on 2026-12-08.
- [ADR-053 — Define threads, coroutines, and local storage](adr/053-threads-coroutines-and-local-storage.md) — Accepted on 2026-12-08.
- [ADR-054 — Define structure operations and object behavior](adr/054-structure-operations-and-object-behavior.md) — Accepted on 2026-12-08 for the synchronous profile and parameter-type discovery.
- [ADR-055 — Specify NEON, SVE, AMX, SME, and VNNI operations and verification](adr/055-neon-sve-amx-sme-vnni.md) — Accepted on 2026-12-08.
- [ADR-056 — Account for resources across task scopes](adr/056-resource-accounting-and-attribution.md) — Accepted on 2026-12-08.
- [ADR-057 — Enforce hierarchical resource limits and policies](adr/057-resource-limits-and-policy.md) — Accepted on 2026-12-08.
- [ADR-058 — Specify AES-NI, SHA-NI, and PCLMULQDQ contracts and verification](adr/058-x86-crypto-intrinsics.md) — Accepted on 2026-12-08.
- [ADR-059 — Record Linux syscall result domains](adr/059-linux-syscall-result-domains.md) — Accepted on 2026-11-30.
- [ADR-060 — Define synchronous file I/O in stdlib.io](adr/060-stdlib-io-sync-files.md) — Accepted on 2026-12-01.
- [ADR-061 — Select package dependencies by exact binding version](adr/061-exact-package-dependency-versions.md) — Accepted on 2026-12-01.
- [ADR-062 — Declare package-private static variables in `static_variables`](adr/062-package-private-static-variables.md) — Accepted on 2026-12-02.
- [ADR-063 — Define automatic cleanup for owned structures](adr/063-structure-cleanup.md) — Accepted on 2026-12-08.
- [ADR-064 — Put call-site safety obligations in contracts](adr/064-callable-safety.md) — Accepted on 2026-12-08.
- [ADR-065 — Track affine resource authority in contracts](adr/065-affine-resource-contracts.md) — Accepted on 2026-12-08. The general checker is open.
- [ADR-066 — Declare package constants and closed enums](adr/066-closed-enums.md) — Accepted on 2026-12-08.
- [ADR-067 — Declare UTF-8 string values as named constants](adr/067-utf8-constant-values.md) — Accepted on 2026-12-08.
- [ADR-068 — Per-field byte order in structure layouts](adr/068-network-byte-order-in-structure-layouts.md) — Accepted on 2026-12-07.
- [ADR-069 — Store verification run history in package tables](adr/069-package-verification-run-history.md) — Accepted.
- [ADR-070 — Declare and check scheduling effects in function contracts](adr/070-scheduling-effect-contracts.md) — Accepted on 2026-12-08.
- [ADR-071 — Schedule CPU-heavy stackful tasks with execution permits](adr/071-heavy-fiber-scheduling.md) — Accepted on 2026-12-08.
- [ADR-072 — Define asynchronous file I/O in stdlib.aio](adr/072-stdlib-aio-async-files.md) — Proposed.
- [ADR-073 — Unified imports, target-reachable package dependencies and foreign calling conventions](adr/073-unified-imports-and-foreign-calling-conventions.md) — Accepted on 2026-12-10.
- [ADR-074 — Canonical AST body identity and advisory duplicate discovery](adr/074-bodyhash-and-duplicate-discovery.md) — Accepted on 2026-12-10.
- [ADR-075 — Content-addressed binding versions](adr/075-content-addressed-binding-versions.md) — Accepted on 2026-12-10.
- [ADR-076 — Textual target capabilities and feature-restricted contracts](adr/076-target-profile-capability-bitset.md) — Accepted on 2026-12-10.
- [ADR-077 — Pin the required contract in a callback type](adr/077-checked-callback-contract-syntax.md) — Accepted on 2026-12-10.
- [ADR-078 — Function descriptions and caller contract derivations](adr/078-function-descriptions-and-caller-derivations.md) — Accepted on 2026-12-10.
- [ADR-079 — Support package migration only between releases](adr/079-release-only-package-migration.md) — Accepted on 2026-12-15.
- [ADR-080 — Target ABI word integers](adr/080-target-abi-word-integers.md) — Accepted on 2026-12-15.
- [ADR-081 — Size-aware optimization policy for the LLMLang LLVM backend](adr/081-size-aware-llvm-optimization.md) — Accepted on 2026-12-15.
- [ADR-082 — Own the Verification IR and verification condition generator](adr/082-native-verification-ir-and-vcg.md) — Accepted on 2026-12-18.
- [ADR-083 — Self-hosted SAT/SMT solver and certified proof checking](adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) — Accepted on 2026-12-18.
- [ADR-084 — End-to-end seL4 x86-64 verification research](adr/084-sel4-x64-end-to-end-verification.md) — Proposed.
- [ADR-085 — Compose function contracts in SPG packages](adr/085-function-contract-composition.md) — Proposed.
<!-- end ADR list -->

## Adoption of the unified SPG profile

ADR-073, ADR-074 and ADR-075 are accepted. Section 10 of the unified
profile design specifies separate adoption gates. The library recognizes the format and the
server can rehearse conversion on an offline copy. The
[conformance build](docs/server.md#author-a-unified-profile-package)
exercises edition `2.5.8.1.1`. The default server rejects unified
authoring, import, publication and builds with `UnsupportedProfile`.

| Scope | Implementation boundary |
| --- | --- |
| Identity (AG-1) | The profile identifier equals the language version. Section 4.6 uses the owner-approved generic ContentHash revision for each package-local name. Section 3.1 separates package selection from exact replay. The [reference vectors](../tools/check_unified_vectors.py) exercise the candidate encodings. |
| Edition coverage (AG-2 and AG-3) | Semantic equivalence with the historical frontend and complete AST family admission for the edition remain open. See the [coverage inventory](build/server/tests/fixtures/package_equivalence_snapshot.json). |
| Publication (AG-4) | The [server](src/server/publication.rs) validates the candidate's multi-target publication closure and reconstructs it on import. The build traverses the dependencies reached for its selected target. Closure checks cover the admitted constructs. |
| Verification (ADR-069 and ADR-073) | The [dependency checks](src/server/dependency_upgrade.rs) compare caller and provider contracts for supported scalar calls. Unsupported or inconclusive obligations block publication. [Native build receipts](src/server/unified_native.rs) record artifact and ABI choices. Foreign contracts remain assumptions. |

The [glossary](GLOSSARY.md#unified-spg-profile-terminology) distinguishes
the three identities and the two closures. ADR-079 limits
[supported package migration](docs/server.md#package-migration-support) to transitions between designated
releases. The [offline rehearsal](docs/server.md#unified-profile-migration-of-an-offline-copy)
does not designate a release.

## Acceptance order for memory, concurrency, and object semantics

ADR-052 establishes the shared-memory model. ADR-053 establishes the runtime
model, and ADR-054 accepts the synchronous object profile independently of
runtime implementation. The object model's suspension and concurrent-observation
integration remains separate; it uses the accepted runtime rules when those
features are enabled.

```mermaid
flowchart LR
    M["052 — Ownership and memory model"] --> T["053 — Threads, coroutines, TLS and FLS"]
    M --> O["054 — Structures and object behavior"]
    T --> P["plan-threads — Runtime implementation"]
    T --> S["054 — Suspension integration"]
    O --> S
    P --> L["plan-libc — Coroutine integration gates"]
```

| Decision | Acceptance prerequisite | Review focus |
| --- | --- | --- |
| ADR-052 | Accepted | Ownership, transfer, publication, and atomic ordering. |
| ADR-053 | Accepted; built on ADR-052 | Scheduler and task lifetimes, cancellation, TLS/FLS, and compatibility with the existing process-case boundary. |
| ADR-054 | ADR-052 and the automatic-cleanup decision for synchronous integration; ADR-053 before enabling object operations that suspend. | Ordinary calls and discovery, structure identity, invariant observation, and managed publication. |

This order applies to ADR acceptance and separately to integration. The C
ABI and basic libc slice can be implemented ahead of coroutine-dependent
checks. The threads plan owns coroutine implementation, and the libc
plan consumes that runtime. [Threads plan](../plan-threads.md) · [libc plan](../plan-libc.md) · [Classes plan](../plan-classes.md)

## Acceptance order for resource accounting and limits

ADR-056 depends on the task, execution interval, and invocation
boundaries of ADR-053. ADR-057 depends on the metric and attribution
model of ADR-056 and the synchronization model of ADR-052. The first
integration uses a logical read budget after the basic executor and
cancellation tasks. Validate migration, provider measurements, and
durable policy at their respective integration gates. [Threads
plan](../plan-threads.md)
