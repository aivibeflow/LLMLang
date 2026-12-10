# Bootstrap plan for C11 and direct LLVM IR

Build the LLMLang compiler through generated C11 on Linux x86-64 first. Then add a direct LLVM IR emitter over the same lowering boundary and run an independent self-build. The accepted Rust bootstrap remains the seed and comparison route. The plan distinguishes the minimal input language used to build the compiler from the full adopted language profile that the LLVM-built compiler must support. [ADR-016](draft/adr/016-compiler-bootstrap.md) · [v24 package-directory evidence](tools/bootstrap/v24-own-directory.md)

## Final state

The deliverables below are separate. Passing a bootstrap self-rebuild does not establish full-language support or server readiness.

| Deliverable | Final requirement |
| --- | --- |
| `llmlang-compiler` | Compiler implemented in LLMLang. It lowers through direct LLVM IR and emits a native binary for itself and for any valid LLMLang program in the full adopted release profile. The initial release target is Linux x86-64 System V; this is not a claim about every possible target or extension. |
| C11 translator and `bootstrap-c` | The translator is implemented in LLMLang. It translates its **own** package and the compiler package to C11. The complete generated C11 sources for both packages, with deterministic build inputs identified, are `bootstrap-c`. |
| Rust translator and `bootstrap-rust` | The translator is implemented in LLMLang. It translates its **own** package and the same compiler package to Rust. The complete generated Rust sources for both packages, with deterministic build inputs identified, are `bootstrap-rust`. This is a generated deliverable, distinct from the existing hand-written Rust Stage 0 seed. |
| `llmlang-server` | The full server implementation is written in LLMLang and built into the release server executable by `llmlang-compiler` through LLVM. It implements the adopted Toolchain and MCP contracts. A wrapper that launches or links the legacy Rust server does not satisfy this deliverable. |

Both translators must cover their own exact source closure and the compiler's exact source closure. They need not translate every feature that the LLVM compiler supports for user programs. This limits the bootstrappable input subset, not the language that the finished compiler must compile.

```mermaid
flowchart LR
    C["C11 translator in LLMLang"] --> BC["bootstrap-c: generated translator and compiler sources"]
    R["Rust translator in LLMLang"] --> BR["bootstrap-rust: generated translator and compiler sources"]
    P["Same compiler package in LLMLang"] --> BC
    P --> BR
    P --> L["Native llmlang-compiler via LLVM"]
    L --> S["Native llmlang-server from LLMLang"]
```

The two bootstrap artifacts carry the same compiler package through independent source languages. The release compiler drives the native server build. The initial seed is a means of getting these outputs and is not one of them.

## 1. Share lowering and host support

The [accepted target-capability model](draft/adr/076-target-profile-capability-bitset.md#shared-crust-bootstrap-profile) names the composite `target_profile = bootstrap`: pin the exact `c-lang` and `rust-lang` members and pick an allowlist contained in their intersection. The profile only passes when both members pass for the same compiler input. Check the same compiler source closure on both routes and retain the independent Linux x86-64 ABI, host-linkage and conformance gates. The profile does not widen the bootstrap subset. Check the compiler package on both routes and each translator on the route that must reproduce it.

- Inventory the compiler package's reachable definitions and dependencies from authenticated typed SPG. Pin the smallest bootstrap language profile that covers that closure and its required host support. Apply this profile to Rust Stage 0 and the Rust and C11 self-build stages. Include the source of the LLVM emitter in the reachable closure wherever a bootstrap compiler builds it for the LLVM handoff. Express new compiler code using the pinned subset where possible. Extend the profile only for a demonstrated reachable requirement. Refuse unsupported constructs before emission with stable diagnostics tied to the source. In parallel, finish the previously accepted class, thread, libc and synchronous I/O acceptance gates in their own plans. [Classes](plan-classes.md) · [Threads](plan-threads.md) · [libc](plan-libc.md) · [Synchronous I/O](plan-stdlib-io.md)
- Introduce one LLMLang-controlled lowered representation for resolved call targets, types and layout, ordered effects, ownership and cleanup, arithmetic and failure paths. Preserve source locations for diagnostics. Check unsupported constructs before emission. Specify the initial Linux x86-64 System V ABI for data layout, calls and process entry, including byte-oriented arguments, streams and exit status. Keep that contract small enough for one set of fixtures. [Stage 6 context](research/compiler-and-translation/RT-13/TRANSLATION-AND-TARGET-BACKENDS.md)
- Move the fixed Rust launcher and runtime glue once. Put compiler decisions in LLMLang and give both emitters the same bounded host interface for operations such as byte storage, file and process I/O, allocation and hashing. Keep a versioned link allowlist naming each required host input and its exact role. Platform startup objects, libc, compiler-rt builtins, or OpenSSL can be admitted where explicitly needed and pinned. Check actual linker inputs and the resulting ELF so the audit covers static objects and archives as well as dynamic libraries. Rust Stage 0 is allowed. After initial seeding, each non-Rust chain must run without `rustc` and its stage ELFs must contain no Rust standard library or runtime, including statically linked code.

**Exit.** The complete compiler source closure fits the declared subset. Small fixtures pin the ABI and demonstrate defined overflow, evaluation order, ownership and cleanup, and refusal with source diagnostics. Host boundary and suite preparation can run in parallel with the closure inventory. The emitters share those results.

## 2. Close the C11 bootstrap first

Use the pinned Rust route once to build a compiler containing the LLMLang-authored C11 emitter. Have it emit both the complete C11 translator package and the compiler package as C11. Publish these generated sources together as `bootstrap-c`, link the applicable fresh sources with the pinned C toolchain and shared host inputs, then use the resulting C11-built tools to emit and build the same two packages again. Both measured C-built generations must compile their own inputs through the normal package command and link freshly emitted definitions. Emit checked arithmetic and explicit evaluation and cleanup order. Respect C11 bounds, alignment, aliasing and lifetime rules on every admitted path.

**Exit.** From a fresh checkout with the declared inputs prepared, run the complete chain offline. Record exact package, source, toolchain, executable, linker-input and output hashes, and check both generations against the shared bootstrap acceptance below. A receipt must tie each linked compiler module to its current emission. Prepared compiler bodies and carried projector modules invalidate the measured build. C11 acceptance requires reproducible emission of both packages and a self-build of the pinned bootstrap profile. Broader language implementation belongs to the LLVM release gate.

### Reproduce the Rust bootstrap artifact

Build the LLMLang-authored Rust translator and have it generate Rust for itself and for the identical compiler package used by the C11 route. Publish the generated Rust source sets together as `bootstrap-rust`, with the exact source-package and toolchain identities and build recipe. Build them with the pinned Rust toolchain from a clean checkout with declared inputs prepared, then use the rebuilt tools to reproduce both generated source sets and run the shared conformance cases. Rust is allowed in this route; the no-Rust requirement applies to the measured C11 and direct LLVM routes after seeding.

**Exit.** The regenerated Rust for both packages is reproducible and the rebuilt compiler passes the shared checks. The recorded input identities tie its compiler sources to the same package used for C11. A hand-written Rust translator, a checked-in copy of the seed, or output that omits its own translator source does not satisfy this goal. The C11 self-rebuild remains a prerequisite for direct LLVM implementation. Rust artifact verification is a separate release deliverable.

## 3. Close the direct LLVM IR bootstrap

Start direct LLVM implementation only after the actual C11 self-rebuild passes its exit gate and the previously accepted class, thread, libc and synchronous I/O acceptance gates have passed. Use the completed C11 chain to build the LLMLang-authored LLVM emitter once where practical. Lower the same shared representation directly to LLVM IR and use a pinned LLVM toolchain to build a compiler from its own emitted IR. Repeat emission and linking from the same package with that compiler. After seeding, use direct LLVM IR as the sole compiler output between generations. Reuse the shared host boundary, including pinned C ABI support and libc where declared, and the C11 route's fixtures. Emit overflow checks explicitly, and require source justification for poison-producing flags and pointer, aliasing or alignment promises. Clang's `-S -emit-llvm` output for generated C11 is an optional behavior oracle. [LLVM preservation research](research/compiler-and-translation/RT-13/RESEARCH-SCENARIO-96-LLVM-UB-POISON-AND-SEMANTIC-PRESERVATION.md)

**Self-rebuild gate.** Apply the same clean rebuild and provenance checks to both LLVM-built generations. Compare LLVM output within its own chain and observable behavior with C11 on the shared bootstrap cases. LLVM feature implementation code can be written in the bootstrap subset while compiling a broader language for users.

**Full-language release gate.** The resulting LLVM-built compiler must compile itself and any valid program within the full adopted language profile to native binaries for Linux x86-64 through direct LLVM IR. Exercise that profile through the built compiler's normal package entry point. Map positive and negative release tests to the adopted features, including their required interactions, and verify emitted code and diagnostics. A partial profile can pass the self-rebuild gate. Full-language release requires separate passing evidence on the exact compiler executable. Wider ABI and host support require separate evidence.

## 4. Build and accept the native LLMLang server

Implement `llmlang-server` in LLMLang and compile its complete reachable implementation with the released LLVM compiler from §3. Bind host I/O, native dependencies and verification engines through the declared interfaces and exact target configuration. The existing server may serve as a behavior reference during migration; it must not be required to run the new server or supply its Toolchain implementation.

**Exit.** From a clean checkout, build the server package with the exact accepted compiler and start the resulting executable through its normal entry point. Run the existing server acceptance cases for package authoring and persistence, workspace/Change Set behavior, validation and verification, package build/import/export, and supported Toolchain/MCP interactions against that executable. Check compatible outcomes and error behavior, not just protocol reachability. Pin the server source, compiler, declared providers and linked artifact in the acceptance receipt. Passing compiler self-rebuild is not a substitute for these server checks. [Architecture RFC](draft/RFC.md) · [Existing server test surface](draft/build/server/README.md)

## Shared bootstrap acceptance

- Use one executable identity for own-package compilation and the shared suite per generation and optimization level. Exercise O0 and O3. Reuse the 41 Hello World, Echo and Calculator process contracts and 24 malformed-directory refusals. Keep runtime status, stdout and stderr separate from compiler refusals, which must leave no partial translation. Include the bound-entry omission control. [Baseline cases and controls](tools/bootstrap/v24-own-directory.md#recorded-replay-result)
- Compare complete deterministic emitted C11, generated Rust, or LLVM IR within its own route across generations and fresh invocations under the same options. Specify any permitted normalization up front, such as excluding temporary paths from diagnostics or provenance. Compare the raw emitted source or IR linked by the toolchain, without normalizing semantic content. Record ELF hashes separately from emission parity.
- During implementation run focused lowering, ABI and refusal tests for the changed slice. Run the full clean closure and shared suite at each backend's exit gate and when its declared profile, runtime or toolchain changes. Reuse the same input and receipt format so intermediate changes need no repeated freezing or separate full-corpus run. For the LLVM full-language release gate, reuse matching bootstrap results from the same compiler and options. Run additional release tests for adopted features and interactions outside that coverage.
