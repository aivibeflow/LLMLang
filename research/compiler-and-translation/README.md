# Compilers, backends and translation

- [Real pipe EOF and close replay](RT-13/PIPE-EOF-PORTABILITY-01/REPORT.md) compares read, EOF and close across four exact execution profiles and records host descriptor closure and missing-import refusal in WASI.

- [Linked read-occurrence slice replay](RT-13/RT-13-PRODUCTION-READ-OCCURRENCE-SLICES.md) checks exact optimized IR and native traces over 81 observations per seed with an independent model.

- [Positioned descriptor effect replay](RT-13/POSITIONED-DESCRIPTOR-PORTABILITY-01/REPORT.md) compares two-cursor behavior in 56 executions across four target profiles and records changed read position under both seek controls.

- [RT-13 raw Linux descriptor lifecycle](RT-13/RT-13-REAL-DESCRIPTOR-RAW-LINUX.md) exercises native x86-64 and emulated AArch64 system call conventions without libc.

- [RT-13 real descriptor lifecycle under Linux user emulation](RT-13/RT-13-REAL-DESCRIPTOR-LINUX-USER.md) matches AArch64 and RV64GC guest effects with native Linux results.

- [RT-13 real descriptor lifecycle](RT-13/RT-13-REAL-DESCRIPTOR-LIFECYCLE.md) compares real descriptor effects on native Linux and Wasm32/WASI.
- [RT-13 JavaScript-hosted Wasm descriptor lifecycle](RT-13/RT-13-JS-HOST-DESCRIPTOR.md) measures the same actual file effects and refusals as native Linux.
- [RT-13 shared-slot atomics](RT-13/RT-13-SHARED-SLOT-ATOMIC.md) compares actual pthread and Wasm worker handoffs using a common C source.
- [RT-13 AArch64 atomic handoff](RT-13/RT-13-AARCH64-SHARED-SLOT.md) compares exclusive and LSE machine instructions and checks the unsupported target feature on a pinned CPU model.
- [RT-13 RV64GC atomic handoff](RT-13/RT-13-RV64GC-SHARED-SLOT.md) compares the linked Linux-user instructions and effects and measures compiler refusal without extension A.
- [RT-13 origin refresh](RT-13/RT-13-MODE-ORIGIN-REFRESH.md) measures changed source-origin and debug artifacts while checking AOT and JIT behavior.
- [RT-13 ordinary read occurrences](RT-13/RT-13-PRODUCTION-READ-OCCURRENCES.md) checks effect order across actual O0 and O3 artifacts.

- [RT-13 repository workloads and generated LLVM boundaries](RT-13/RT-13-REPOSITORY-LLVM-WORKLOADS.md) compares actual package and generated AOT runs at matched optimization intents and documents the supported build entry points.
- [RT-13 matched Debug, Release and JIT modes](RT-13/RT-13-MATCHED-BACKEND-MODES.md) checks linked callback origins and the same checked-add corpus across six profiles.
- [RT-13 ordinary compiler checked add](RT-13/RT-13-PRODUCTION-CHECKED-ADD.md) checks exact SPG inputs, final code observations and callback visibility at O0 and O3.

[Research index](../README.md) · [Research taxonomy](../research-management/RESEARCH-TAXONOMY.md) · [Dependency map](../research-management/RESEARCH-DEPENDENCY-MAP.md)

This direction groups related research studies without changing their RT identifiers, research status, or accepted decisions.

## Browse by topic

- [RT-13 LLVM memory32 replay on macOS](RT-13/RT-13-DARWIN-WASM-REPLAY-2026-12-18.md) compares exact output bytes and view observations.
- [Compiler architecture and IR](compiler-and-ir/README.md) · RT-09
- [Target backends and implementation](backends-and-implementation/README.md) · RT-13, RT-29
- [Cross-language translation and migration](translation-and-migration/README.md) · RT-28, RT-30

## Studies

| ID | Scope |
|---|---|
| [RT-09](RT-09/) | Compiler architecture and intermediate representations |
| [RT-13](RT-13/) | Target backends and interoperability |
| [RT-28](RT-28/) | Incremental polyglot migration and semantic mirroring |
| [RT-29](RT-29/) | Rust capability and implementation foundation |
| [RT-30](RT-30/) | Bidirectional semantic translation across LLMLang, C, C++, Go, and Rust |

## Dedicated research artifacts

- [RT-09 detached i686 word-local replay](RT-09/WORD-LOCAL-I686-01/REPORT.md) compares exact emitted word-local cases at O0 and O3 under a bounded x86-32 emulator.
- [RT-09 fixed-extent exclusive ABI loans](RT-09/RT-09-FIXED-ABI-LOANS.md) — candidate evidence for caller-owned aligned arrays at returning ABI calls, with bounded geometry and replay checks.
- [RT-13 web deployment and browser JavaScript](RT-13/RT-13-LLMLANG-WEB-DEPLOYMENT-AND-BROWSER-JS.md) — research proposal for a native host and independently deployed site packages with optional server Wasm and generated browser JS.
- [RT-13 rule proof and translation validation](RT-13/RT-13-RULE-PROOF-AND-TRANSLATION-VALIDATION-2026-11-25.md) — compares a checked store swap with validation of an exact emitted target.
- [RT-13 state/Result mutation coverage](RT-13/RT-13-STATE-RESULT-MUTATION-COVERAGE-2026-11-25.md) — checks which generators and projections expose seeded rewrite faults.
- [Exhaustive evidence boundary](RT-13/RT-13-EXHAUSTIVE-EVIDENCE-BOUNDARY-2026-11-25.md) — exact domains, observation coverage and requirements for a broader claim.
- [Graph occurrence preservation](RT-13/RT-13-GRAPH-OCCURRENCE-PRESERVATION-2026-11-25.md) — typed graph sharing and correspondence with the executable state/Result reference.
- [LLVM validator and choice scope](RT-13/RT-13-LLVM-VALIDATOR-CHOICE-SCOPE-2026-11-25.md) — structural, Alive2, Vellvm and native scope with a freeze discriminator.
- [Differential shrinking](RT-13/RT-13-DIFFERENTIAL-SHRINKING-2026-11-25.md) — admissible generation and witness reduction preserving the disputed observation.
- [Compiler pass composition](RT-13/RT-13-COMPILER-PASS-COMPOSITION-2026-11-25.md) — intermediate binding and domain transport for checked preservation.
- [Optimization research replay](RT-13/RT-13-OPTIMIZATION-REPLAY-2026-11-25.md) — the CI command and its exact graph, proof and differential fixtures.
- [PROTOTYPES](PROTOTYPES/)

## Cross-direction evidence

- [RT-28 native build handoff](RT-28/RT-28-NATIVE-BUILD-HANDOFF-2026-11-25.md) checks timestamp freshness, exact build receipts and typed Python use of a C shared artifact.
- [RT-28 mixed-language settlement](RT-28/RT-28-MIXED-LANGUAGE-SETTLEMENT-2026-11-25.md) compares native C, a Python adapter and a mirror prototype with distinct seeded failure controls.
- [RT-28 source occurrences and mirror bindings](RT-28/RT-28-SOURCE-OCCURRENCE-AND-MIRROR-BINDING-2026-11-25.md) checks incremental C and Python reconciliation over fourteen immutable Git revisions.

- [RT-13 cross-node state forwarding](RT-13/RT-13-CROSS-NODE-STATE-FORWARDING-2026-11-25.md) verifies an intervening callback and preserved prefix effects on failure.
- [RT-13 stateful implementation change](RT-13/RT-13-STATEFUL-IMPLEMENTATION-CHANGE-2026-11-25.md) checks state preservation and future traces across provider changes.
- [RT-13 profile-guided cost ranking](RT-13/RT-13-PROFILE-GUIDED-COST-RANKING-2026-11-25.md) checks scope-bound cost intervals and switching thresholds on synthetic workload mixes.
- [RT-13 multiversion guards](RT-13/RT-13-MULTIVERSION-GUARDS-2026-11-25.md) checks overlapping specialized routes, candidate priority and refusal without eligible coverage.
- [RT-13 static and runtime binding](RT-13/RT-13-STATIC-AND-RUNTIME-BINDING-2026-11-25.md) checks replacement, stale admission and an in-flight provider lease with native loading.
- [RT-13 typed selection constraints](RT-13/RT-13-TYPED-SELECTION-CONSTRAINTS-2026-11-25.md) checks exact profiles, capability inclusion, authority and scope-specific performance gates.
- [RT-13 catalog discovery and binding](RT-13/RT-13-CATALOG-DISCOVERY-AND-BINDING-2026-11-25.md) separates exact catalog membership from a current, materialized target binding.
- [RT-13 shared JIT conformance](RT-13/RT-13-SHARED-JIT-CONFORMANCE-2026-11-25.md) checks equivalent adversarial variants against one complete observation projection.
- [RT-13 fresh-process JIT pilot](RT-13/RT-13-JIT-FRESH-PROCESS-2026-11-25.md) reports paired process duration, materialization and peak RSS for four checked-add profiles.
- [RT-13 backend benchmark protocol](RT-13/RT-13-BACKEND-BENCHMARK-PROTOCOL-2026-11-25.md) specifies measurement boundaries and pins a shared executable starter corpus.
- [RT-13 Wasm memory64 profiles](RT-13/RT-13-WASM-MEMORY64-PROFILES-2026-11-25.md) compares full-width byte-view arithmetic and engine admission for LLVM and WAT.
- [RT-13 direct native backend threshold](RT-13/RT-13-DIRECT-NATIVE-BACKEND-THRESHOLD-2026-11-25.md) compares exact linked code for a dynamic rounding gap and scopes the costs of a separate backend.
- [RT-13 JIT unwind and callback origins](RT-13/RT-13-JIT-UNWIND-AND-CALLBACK-ORIGINS-2026-11-25.md) checks native frame traversal, registration lifetime and offline source attribution.
- [RT-13 target support evidence matrix](RT-13/RT-13-TARGET-SUPPORT-EVIDENCE-MATRIX-2026-11-25.md) records implemented and unverified architecture, ABI and runtime profiles.
- [RT-13 Wasm host effect boundary](RT-13/RT-13-WASM-HOST-EFFECT-BOUNDARY-2026-11-25.md) compares direct and LLVM modules across host bindings and argument admission.
- [RT-13 LLVM progress and divergence](RT-13/RT-13-LLVM-PROGRESS-AND-DIVERGENCE-2026-11-25.md) checks exact optimizer consequences of source progress promises.
- [RT-13 LLVM eager definedness](RT-13/RT-13-LLVM-EAGER-DEFINEDNESS-2026-11-25.md) distinguishes poison masking from guarding immediate undefined operations.
- [RT-13 Rust optional ABI](RT-13/RT-13-RUST-NONZERO-OPTIONAL-ABI-2026-11-25.md) checks the documented nonzero niche and a tagged FFI carrier.
- [RT-13 C++ destructor ABI](RT-13/RT-13-CPP-DESTRUCTOR-ABI-2026-11-25.md) checks equal record layouts with different by-value return carriers.
- [RT-13 Go deferred resource capture](RT-13/RT-13-GO-DEFERRED-RESOURCE-CAPTURE-2026-11-25.md) checks exact handle identity under versioned loop binding.
- [RT-13 common subset backend receipts](RT-13/RT-13-COMMON-SUBSET-BACKEND-RECEIPTS-2026-11-25.md) verifies the implemented scalar backend gate across archived profiles.
- [RT-13 cross-backend rollback](RT-13/RT-13-ORDERED-ROLLBACK-CROSS-BACKEND-2026-11-25.md) compares results, cleanup errors, post-state and ordered effects on one corpus.
- [Hosted cancellation cleanup replay](RT-13/RT-13-HOSTED-CANCEL-CLEANUP-PORTABILITY.md) compares ownership and trace outcomes in native C++ and Node Wasm, including six cases where matching scalar results hide different retained owners.
- [Floating-point environment scope replay](RT-13/RT-13-FENV-SCOPE-PORTABILITY.md) checks strict addition and exception flag restoration on native x86-64 and emulated AArch64 and RV64GC.
- [matched warm-loop replay](RT-13/RT-13-MODE-WARM-LOOP.md) compares steady-state call costs for LLVM AOT O0, AOT O3 and ORC O3 through the same oracle-checked host driver.
- [Matched AArch64 guest replay](RT-13/RT-13-MODE-AARCH64-PORTABILITY.md) executes all three LLVM modes on a pinned AArch64 guest and isolates ORC launcher path sensitivity.
- [ORC registered origin maintenance replay](RT-13/RT-13-MODE-ORC-REGISTERED-ORIGINS.md) checks two explicit registration lifecycles and changed debug origins at identical native callback instructions.
- [Cranelift native warm comparison](RT-13/RT-13-CRANELIFT-MATCHED-WARM-LOOP.md) compares Cranelift and the three LLVM modes through an exact shared driver.
- [Cranelift AArch64 guest comparison](RT-13/RT-13-CRANELIFT-AARCH64-PORTABILITY.md) executes the same guest driver and checks exact behavior and distinct preparation clocks for the alternative JIT.
- [separate GNU and Rust AArch64 replay](RT-13/RT-13-SEPARATE-AOT-AARCH64.md) checks the two remaining AOT alternatives on the same guest and verifies linked origins, detached debug binding and GNU path normalization.
- [Six-mode LLVM and alternative backend comparison](RT-13/RT-13-MODE-COMPARISON-COMPLETION.md) independently checks correctness, matched timing, portability and maintenance on the exact checked-add workload.
- [RT-13 LLVM correlated choice](RT-13/RT-13-LLVM-CORRELATED-FREEZE-2026-11-25.md) checks correlation and definedness under three LLVM optimization pipelines.
- [RT-13 WASI reactor output](RT-13/RT-13-WASI-REACTOR-WRITE-2026-11-25.md) compares direct and LLVM builds, lifecycle admission and observed write prefixes.
- [RT-13 LLVM bitcode toolchain](RT-13/RT-13-LLVM-BITCODE-TOOLCHAIN-2026-11-25.md) checks exact producer, consumer and native compatibility scopes.
- [RT-13 incremental Cranelift provider](RT-13/RT-13-CRANELIFT-INCREMENTAL-PROVIDER-2026-11-25.md) compares direct and indirect native calls through provider replacement and release.
- [RT-13 typed header imports](RT-13/RT-13-FFI-TYPED-HEADER-IMPORT-2026-11-25.md) checks C declarations, exact symbol providers and separate behavior contracts.
- [RT-13 foreign-thread callbacks](RT-13/RT-13-FFI-LOADED-CALLBACK-2026-11-25.md) checks reentry, join, cancellation and contained callback failures.
- [RT-13 hosted FFI closure recheck](RT-13/RT-13-FFI-HOSTED-CLOSURE-RECHECK.md) checks all 16 hosted tuples and adds explicit BSD and Android loader and SDK gaps.
- [RT-13 Windows COFF profiles](RT-13/RT-13-FFI-WINDOWS-COFF-PROFILES-2026-11-25.md) checks target-specific call lowering and import-library identity on two cross-builds.
- [RT-13 Mach-O profiles](RT-13/RT-13-FFI-MACHO-PROFILES-2026-11-25.md) checks exact platform, architecture and minimum OS claims in three cross-builds.
- [RT-13 Linux FFI triple replay](RT-13/RT-13-FFI-LINUX-TRIPLE-REPLAY-2026-11-25.md) checks the same provider and callback behavior on three CPU and runtime profiles.
- [RT-13 versioned public export](RT-13/RT-13-FFI-SIX-LANGUAGE-EXPORT-2026-11-25.md) checks six independent consumers and exact ABI and contract upgrade admission.
- [RT-13 conditional FFI receipts](RT-13/RT-13-FFI-CONDITIONAL-RECEIPTS-2026-11-25.md) binds conditional caller proofs to exact runtime and observation scope.
- [RT-13 freestanding archive FFI](RT-13/RT-13-FFI-FREESTANDING-ARCHIVE-2026-11-25.md) checks ARM and RISC-V guest observations, explicit support and Xtensa object interchange.
- [RT-13 Java cleanup occurrences](RT-13/RT-13-JAVA-CLEANUP-OCCURRENCES-2026-11-25.md) compares automatic suppression with separate typed failure occurrences.
- [RT-09 static link artifact identity](RT-09/RT-09-STATIC-LINK-ARTIFACT-IDENTITY-2026-11-25.md) compares archive order, selected native members and exact executable bytes.
- [RT-09 ordered runtime realization](RT-09/RT-09-RUNTIME-ORDERED-REALIZATION-2026-11-25.md) binds native runtime providers and independently audits ordered effects.
- [RT-09 checked Wasm division](RT-09/RT-09-WASM-CHECKED-DIVISION-2026-11-25.md) compares trap guards, host effect binding and scoped translation outcomes.
- [RT-09 incremental translation closure](RT-09/RT-09-INCREMENTAL-TRANSLATION-CLOSURE-2026-11-25.md) checks exact artifacts and partitioned validation in two separate native build roots.
- [RT-30 shared ownership runtime](RT-30/RT-30-SHARED-OWNERSHIP-RUNTIME-2026-11-25.md) checks mixed-language state transitions, selective relinking and boundary cost.
- [RT-30 bidirectional ownership lifecycle](RT-30/RT-30-OWNED-LIFECYCLE-ROUNDTRIP.md) checks exact published source, native cleanup and performance across C, LLMLang and Rust.
- [RT-30 directional replay](RT-30/RT-30-DIRECTIONAL-REPLAY-2026-11-25.md) independently checks four importers and 20 native translation routes.
- [RT-28 zlib release mirror](RT-28/RT-28-ZLIB-RELEASE-MIRROR-2026-11-25.md) compares real upstream source changes, exact execution and local rollback.
- [RT-09 translation outcome closure](RT-09/RT-09-TRANSLATION-OUTCOME-CLOSURE-2026-11-25.md) composes scoped region decisions and required target evidence.
- [RT-09 SSA parallel-copy lowering](RT-09/RT-09-SSA-PARALLEL-COPY-LOWERING-2026-11-25.md) checks scheduled sequential assignments against native LLVM phi traces.
See [shared executable research prototypes](../PROTOTYPES/README.md) for integrated experiments that are used across directions.

## Additional study reports

- [RT-09 Selective translation and validation invalidation](RT-09/RT-09-SELECTIVE-TRANSLATION-2026-11-25.md)
- [RT-13 Common checked scalar subset for backend experiments](RT-13/RT-13-COMMON-SCALAR-SUBSET-2026-11-25.md)
- [RT-13 — Native dispatch and ABI adaptation cost](RT-13/RT-13-DISPATCH-TIMING-2026-11-25.md)
- [Cross-ABI FFI packages and exact build-cache admission](RT-13/RT-13-FFI-CROSS-BUILD-CACHE-2026-11-25.md)
- [RT-13 Embedded CPython callback ownership and runtime lifecycle](RT-13/RT-13-FFI-EMBEDDED-CPYTHON-2026-11-25.md)
- [RT-13 FFI linking, loading and package signature boundaries](RT-13/RT-13-FFI-LINK-LOAD-AND-SIGNATURE-BOUNDARIES-2026-11-25.md)
- [RT-13 — Compare generated Go and Rust owned-result execution](RT-13/RT-13-GENERATED-GO-OWNED-OUTCOMES-2026-11-24.md)
- [RT-13 — Evaluate generated Python for the checked integer subset](RT-13/RT-13-GENERATED-PYTHON-INTEGER-LOWERING-2026-11-25.md)
- [RT-13 Inbounds pointer calculation and checked byte loads](RT-13/RT-13-LLVM-INBOUNDS-LOAD-2026-11-25.md)
- [RT-13 Native AOT build and runtime costs](RT-13/RT-13-NATIVE-AOT-BUILD-COST-2026-11-25.md)
- [RT-28 Local contribution replay, shadow and rollback](RT-28/RT-28-LOCAL-CONTRIBUTION-AND-CUTOVER-2026-11-25.md)
- [RT-30 Profile-bound translation of C-family plain char](RT-30/RT-30-PLAIN-CHAR-TRANSLATION-2026-11-25.md)
- [RT-30 — Direct graphs, normalized IR and source provenance](RT-30/RT-30-PROVENANCE-ROUTES-2026-11-25.md)
