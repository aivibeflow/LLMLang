# Bootstrap plan for C11 and direct LLVM IR

Build `llmlang-compiler-bootstrap` through generated C11 on Linux x86-64 first. Then use that compiler to build `llmlang-compiler-full` through direct LLVM IR and prove the full compiler's independent self-rebuild. The accepted Rust bootstrap remains the initial seed and comparison route. The source subset used to write the bootstrap tools is distinct from the input language the bootstrap compiler must handle and from the full compiler's release profile. [ADR-016](draft/adr/016-compiler-bootstrap.md) · [v24 package-directory evidence](tools/bootstrap/v24-own-directory.md)

## Final state

The deliverables below are separate. Passing a bootstrap self-rebuild does not establish full-language support or server readiness.

| Deliverable | Final requirement |
| --- | --- |
| `llmlang-compiler-bootstrap` | Compiler implemented in LLMLang using only `target_profile = bootstrap`. It must emit direct LLVM IR and link the native `llmlang-compiler-full` from its complete, resolved source closure. It runs on one thread with synchronous I/O and a simple ownership-based memory model. It may omit optional optimization, caching, incremental-build services or language features not required by that closure. |
| `llmlang-compiler-full` | Production compiler implemented in LLMLang. Its own code may use any features in the adopted release profile, not just the bootstrap subset. It compiles itself and any valid program within that full profile to native binaries through LLVM on the initial Linux x86-64 System V target. It is the tool optimized for production workloads. |
| C11 translator and `bootstrap-c` | The translator is implemented in LLMLang. It translates its own package and the `llmlang-compiler-bootstrap` package to C11. The complete generated C11 sources for both packages, with a build recipe, are `bootstrap-c`. |
| Rust translator and `bootstrap-rust` | The translator is implemented in LLMLang. It translates its own package and the same `llmlang-compiler-bootstrap` package to Rust. The complete generated Rust sources for both packages, with a build recipe, are `bootstrap-rust`. The generated artifact is distinct from the original hand-written Rust Stage 0 seed. |
| `llmlang-server` | Full server implementation written in LLMLang and built by `llmlang-compiler-full`. It implements the adopted Toolchain and MCP contracts; a wrapper launching or linking the legacy Rust server does not satisfy this deliverable. |

Both translators are general tools for the subset admitted by `target_profile = bootstrap`. They must translate any well-formed package in that subset, including themselves and the bootstrap compiler. They must not gate on a package name, package version, content hash, known implementation or pre-enumerated list of bodies. They are not required to translate the full compiler's source if it uses features outside that subset. Neither the full compiler nor the full server source is restricted to that subset.

```mermaid
flowchart LR
    C["C11 translator in LLMLang"] --> BC["bootstrap-c"]
    R["Rust translator in LLMLang"] --> BR["bootstrap-rust"]
    BS["Bootstrap compiler source under the bootstrap profile"] --> BC
    BS --> BR
    BC --> B["llmlang-compiler-bootstrap"]
    BR --> B
    F["Full compiler source under the full release profile"] --> N["llmlang-compiler-full"]
    B -->|"builds the first LLVM-native generation"| N
    N -->|"rebuilds its own source"| N
    N --> S["Native llmlang-server"]
```

The C11 and Rust artifacts produce the bootstrap compiler, not a second implementation of the full compiler. The bootstrap compiler builds the first native full compiler; the full compiler then builds itself and the server.

## 1. Share lowering and host support

The [accepted target-capability model](draft/adr/076-target-profile-capability-bitset.md#shared-crust-bootstrap-profile) defines `target_profile = bootstrap` as the intersection gate for `c-lang` and `rust-lang`. Apply it to the bootstrap compiler and both translator source packages, including their reachable dependencies. Check the same supplied bootstrap compiler source through both routes, with independent ABI, host-linkage and conformance checks. The plan prescribes no package or toolchain versions and does not require saving hashes of sources or artifacts. Use compatible tools and providers for the declared platform. Separately, derive the actual language requirements of the full compiler's source closure under the full profile; do not constrain it to the bootstrap subset.

**Required bootstrap features.** Both the `c-lang` and `rust-lang` profiles must provide `lang.type.i64` and `lang.type.u64`. Include both names in the bootstrap allowlist; additional names still require demonstrated use and admission on both routes. The C11 route uses `int64_t`/`uint64_t` on the initial Linux x86-64 target or an exact equivalent if another admitted target needs one; the Rust route uses `i64`/`u64`. Neither route may substitute the target-dependent width of C `long` or Rust `isize`/`usize` for fixed-width semantics.

**Bootstrap execution baseline.** The bootstrap compiler and both source translators run one compilation at a time on a single application thread. Their implementations require no worker pool, task scheduler, coroutines, shared-mutable memory or atomic synchronization. Use synchronous file and host I/O through the declared provider interfaces; no asynchronous provider is required. This is a requirement on these LLMLang tools, not on the implementation internals of an independently invoked external tool or operating system.

Use explicitly owned buffers and scoped borrows with deterministic lifetime boundaries. A compilation-owned arena or explicit allocate/release operations are acceptable; a heapless build is not required. Report allocation failure instead of continuing with invalid storage. Do not require a collector, shared reference counting or cross-thread reclamation. These constraints apply to running the bootstrap tools, not to the LLVM IR or native program they emit.


- Inventory the bootstrap compiler and translators from authenticated typed SPG, including reachable dependencies, generated effects and host support. Use the smallest common source subset that covers those tools. A change to the full compiler must remain buildable by the bootstrap compiler. If it introduces a newly required language construct, teach the bootstrap compiler to compile that construct while keeping the bootstrap compiler's **own implementation** within the subset. Do not silently hide that feature behind prebuilt full-compiler modules. In parallel, finish the accepted class, thread, libc and synchronous I/O acceptance gates in their respective plans. [Classes](plan-classes.md) · [Threads](plan-threads.md) · [libc](plan-libc.md) · [Synchronous I/O](plan-stdlib-io.md)
- Introduce one LLMLang-controlled lowered representation for resolved call targets, types and layout, ordered effects, ownership and cleanup, arithmetic and failure paths. Preserve source locations for diagnostics. Check unsupported constructs before emission. Specify the initial Linux x86-64 System V ABI for data layout, calls and process entry, including byte-oriented arguments, streams and exit status. Keep that contract small enough for one set of fixtures. [Stage 6 context](research/compiler-and-translation/RT-13/TRANSLATION-AND-TARGET-BACKENDS.md)
- Move the fixed Rust launcher and runtime glue once. Put compiler decisions in LLMLang and give both emitters the same bounded host interface for operations such as byte storage, file and process I/O, allocation and hashing. Declare the permitted classes of host link inputs and their roles, without prescribing artifact versions or hashes. Platform startup objects, libc, compiler-rt builtins, or OpenSSL can be admitted where explicitly needed and compatible with the host interface. Check actual linker inputs and the resulting ELF so the audit covers static objects and archives as well as dynamic libraries. Rust Stage 0 is allowed. After initial seeding, each non-Rust chain must run without `rustc` and its stage ELFs must contain no Rust standard library or runtime, including statically linked code.

**Exit.** The bootstrap compiler and both translator source closures fit the declared subset. Small fixtures check the ABI and demonstrate defined overflow, evaluation order, ownership and cleanup, and refusal with source diagnostics. Host boundary and suite preparation can run in parallel with the closure inventory. The emitters share those results.

## 2. Close the C11 bootstrap first

Use the Rust seed once to build a compiler containing the LLMLang-authored C11 emitter. Have it emit both the complete C11 translator package and the bootstrap compiler package as C11. Publish these generated sources together as `bootstrap-c`, link the applicable fresh sources with a compatible C11 toolchain and the declared host inputs, then use the resulting C11-built tools to emit and build the same two packages again. Both measured C-built generations must compile their own inputs through the normal package command and link freshly emitted definitions. Emit checked arithmetic and explicit evaluation and cleanup order. Respect C11 bounds, alignment, aliasing and lifetime rules on every admitted path.

**Exit.** From a fresh checkout with the declared inputs prepared, run the complete chain offline. Check both generations against the shared bootstrap acceptance below. Use isolated build directories and inspect the link inputs to confirm that each linked compiler module comes from that run's fresh emission. Prepared compiler bodies and carried projector modules invalidate the measured build. C11 acceptance requires reproducible emission of both packages and a self-build under the bootstrap profile. Broader language implementation belongs to the LLVM release gate.

### Reproduce the Rust bootstrap artifact

Build the LLMLang-authored Rust translator and have it generate Rust for itself and for the identical bootstrap compiler package used by the C11 route. Publish the generated Rust source sets together as `bootstrap-rust`, with a build recipe for a compatible Rust toolchain. Build them with a compatible Rust toolchain from a clean checkout with declared inputs prepared, then use the rebuilt tools to reproduce both generated source sets and run the shared conformance cases. Rust is allowed in this route; the no-Rust requirement applies to the measured C11 and direct LLVM routes after seeding.

**Exit.** The regenerated Rust for both packages is reproducible and the rebuilt bootstrap compiler passes the shared checks. Both routes use the same supplied compiler source within the comparison. A hand-written Rust translator, a checked-in copy of the seed, or output that omits its own translator source does not satisfy this goal. The C11 self-rebuild remains a prerequisite for direct LLVM implementation. Rust artifact verification is a separate release deliverable.

<a id="3-close-the-direct-llvm-ir-bootstrap"></a>

## 3. Build the full compiler via LLVM

Start the direct LLVM handoff after the C11 bootstrap self-rebuild and the class, thread, libc and synchronous I/O gates pass. Use the C11-built `llmlang-compiler-bootstrap` to compile the entire `llmlang-compiler-full` source closure through direct LLVM IR and link a fresh native executable. Check complete coverage of the language semantics actually required by that closure, including effects, layouts, foreign boundaries, startup and cleanup. The bootstrap compiler compiles serially with synchronous I/O, but it must still generate correct code for the language features used in the full compiler, including concurrency if the full compiler uses it. Its operating features are not the same thing as its input-language coverage.

**Handoff gate.** In a clean build with no prebuilt full compiler objects, compile and link the full compiler with the bootstrap executable. Run conformance checks for every feature used by the full compiler's source closure. Detect any missing lowering with a source diagnostic. Emit overflow checks explicitly, and require source justification for poison-producing flags, pointer, aliasing and alignment promises. [LLVM preservation research](research/compiler-and-translation/RT-13/RESEARCH-SCENARIO-96-LLVM-UB-POISON-AND-SEMANTIC-PRESERVATION.md)

**Full self-rebuild gate.** Use the new `llmlang-compiler-full` to rebuild itself from the same supplied source, through direct LLVM IR, and link only the freshly emitted definitions. Run the shared suite on both full generations and verify observable equivalence; check deterministic IR within each comparable route and configuration. Rust stays out of the measured non-Rust chain after seeding.

**Full-language release gate.** The resulting `llmlang-compiler-full` must compile any valid program within the full adopted release profile to a native binary on Linux x86-64 and pass the associated positive, negative and interaction tests. Benchmark the production implementation on representative builds before claiming a performance advantage. Parallel compilation and optimization are opportunities for the full compiler, not mandatory services of the bootstrap compiler or substitutes for semantic coverage. Retain the single-compilation and parallel-compilation conformance comparison where both modes are offered. Wider ABI and host support require separate evidence.

## 4. Build and accept the native LLMLang server

Implement `llmlang-server` in LLMLang and compile its complete reachable implementation with the released `llmlang-compiler-full` from §3. Bind host I/O, native dependencies and verification engines through the declared interfaces and exact target configuration. The existing server may serve as a behavior reference during migration; it must not be required to run the new server or supply its Toolchain implementation.

**Exit.** From a clean checkout, build the server package with the accepted `llmlang-compiler-full` and start the resulting executable through its normal entry point. Run the existing server acceptance cases for package authoring and persistence, workspace/Change Set behavior, validation and verification, package build/import/export, and supported Toolchain/MCP interactions against that executable. Check compatible outcomes and error behavior, not just protocol reachability. Use the server source and declared providers from the clean build; test the executable produced by that build rather than a prebuilt server. Passing compiler self-rebuild is not a substitute for these server checks. [Architecture RFC](draft/RFC.md) · [Existing server test surface](draft/build/server/README.md)

## Shared bootstrap acceptance

- Build and run the bootstrap tools without a worker runtime or an asynchronous I/O provider. Exercise two successive compilations, failing I/O and allocation failure. Check that temporary storage is released at its declared lifetime boundary and that the serial tool can still emit a full compiler whose own implementation uses admitted concurrency.
- Distinguish translator self-reproduction, bootstrap compiler self-rebuild, the bootstrap-to-full handoff, the full compiler's self-rebuild and release gate, and the server's acceptance. A clean run must demonstrate each required link separately; no prebuilt implementation may stand in for the next stage.
- Exercise `I64`/`U64` on both emitted routes, including signed bounds and unsigned values above `I64::MAX`. Check the LLMLang outcomes for boundary arithmetic, narrowing conversions, division errors and signed overflow, including the minimum signed value divided by `-1` where applicable. Emit guards or helpers as needed; checked signed overflow must not become undefined behavior in C or depend on the Rust optimization mode. Verify the legal and rejected cases before admitting either profile.
- Exercise each translator against different well-formed package versions and an independently authored in-profile package or compiler variant with different implementation identities. Require semantic changes to be reflected in the emitted source and observable result. Then introduce one out-of-profile feature into a known package and require refusal with a source diagnostic. Renaming or republishing an otherwise valid package must not require translator changes.
- Use one executable identity for own-package compilation and the shared suite per generation and optimization level. Exercise O0 and O3. Reuse the 41 Hello World, Echo and Calculator process contracts and 24 malformed-directory refusals. Keep runtime status, stdout and stderr separate from compiler refusals, which must leave no partial translation. Include the bound-entry omission control. [Baseline cases and controls](tools/bootstrap/v24-own-directory.md#recorded-replay-result)
- Compare complete deterministic emitted C11, generated Rust, or LLVM IR within its own route across generations and fresh invocations under the same options. Specify any permitted normalization up front, such as excluding temporary paths from diagnostics or provenance. Compare the raw emitted source or IR linked by the toolchain, without normalizing semantic content. Check that the linked ELF uses the freshly emitted sources or objects; source-emission parity is a separate check.
- During implementation run focused lowering, ABI and refusal tests for the changed slice. Run the full clean closure and shared suite at each backend's exit gate and when its declared profile, runtime or toolchain changes. Reuse the same input and receipt format so intermediate changes do not require a separate full-corpus run. For the LLVM full-language release gate, reuse matching bootstrap results from the same compiler and options. Run additional release tests for adopted features and interactions outside that coverage.
