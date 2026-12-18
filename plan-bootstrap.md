# Bootstrap plan for C11 and direct LLVM IR

**Solver bootstrap extension:** [ADR-083](draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) targets LLMLang-authored solver and checker, independently justified from a pinned seed/root. [SMT-38–40](plan-smt.md) require exact compiled artifact correspondence and scoped migration; this strategic goal does not block or relax the existing compiler and server bootstrap gates. External solvers remain eligible.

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

## Current starting point

| What exists on `main` | What it establishes | What it does not establish |
| --- | --- | --- |
| The Rust seed and bounded v24 package-directory rebuild; see [own-directory route](tools/bootstrap/v24-own-directory.md) and [cold gate integration #1013](https://github.com/aivibeflow/LLMLang/pull/1013). | A working Rust reference path, package admission, emitted module linkage, and positive and negative comparators for the covered package. The archived replay is diagnostic; use a live cold build to prove a new closure. | The generated `bootstrap-rust` deliverable, reproducibility of the Rust translator itself, or support for the complete bootstrap subset. |
| Source-derived C11 slices and a [prepared SPG-to-C11 command](tools/bootstrap/v24_export_to_c11.py); see [full span lowering #1062](https://github.com/aivibeflow/LLMLang/pull/1062) and [validator lowering #1064](https://github.com/aivibeflow/LLMLang/pull/1064). | C11 generated from actual LLMLang bodies for bounded inputs, checked against Rust at O0/O3. The last validator slice derives the loop entry, guards and eight opcode arms from source. | A general package-directory C11 compiler or C11 self-rebuild. The remaining arms starting at `b'r'`, state updates and index advance in that slice still used prepared lowering. |
| The existing [server implementation and MCP tests](draft/build/server/README.md). | A behavior reference and runnable acceptance cases for the current supported surface. | A production server implemented in LLMLang or a server emitted by the full compiler. |

No phase below is marked complete by a fixture. The roadmap applies to current source containers; archived selectors, versions, hashes and prepared projections are evidence, not required inputs to the implementation.

```mermaid
flowchart TD
    S0["0: Inventory real sources and keep the Rust baseline green"]
    S1["1: Complete source-derived lowering and C11 package emission"]
    S2["2: Generate both bootstrap artifacts and prove self-rebuild"]
    G["Required class, thread, libc and sync I/O closure gates"]
    S3["3: Grow the LLVM handoff until bootstrap builds full"]
    S4["4: Full self-rebuild, release coverage and performance"]
    S5["5: Native LLMLang server migration and acceptance"]
    S0 --> S1 --> S2 --> S3 --> S4 --> S5
    G --> S3
```

The C11 self-rebuild is the blocking bootstrap milestone for LLVM. Rust artifact verification can progress alongside it after the common input path exists; it remains a separate final deliverable. Server slices can be exercised earlier, but server acceptance requires the released full compiler.

## 0. Establish the source and feature inventory

1. Re-run the existing Rust reference cases on the current checkout. Record behaviors and linker provenance for the run, without prescribing package/tool versions or hashes in this plan. Keep an existing reproducible Rust seed available during development.
2. Enumerate the bootstrap compiler and both translator packages from the authentic typed SPG and the ordinary resolved package graph. Include exact selected call targets, package-private definitions, startup, initializers, cleanup, foreign imports and every reachable implementation used in code generation. Check which source bodies are already lowered and mark prepared tables, fixtures and carried objects separately.
3. Accept `lang.type.i64` and `lang.type.u64` as the required optional minimum for both source routes. Add a feature only for a demonstrated reachable requirement, after both source emitters preserve its semantics. Maintain a separate feature inventory for the full compiler's source closure; it may exceed the bootstrap subset.

**Exit:** A dynamically generated list identifies what needs lowering, why each optional flag is needed, and which remaining dependencies are provided by the target. No list is selected by implementation ID or package name. Bootstrap source approval uses the [common profile](draft/adr/076-target-profile-capability-bitset.md#shared-crust-bootstrap-profile), not a frozen package list.

<a id="1-share-lowering-and-host-support"></a>

## 1. Replace prepared fragments with general source lowering

### Resolve generic builtin applications in the typed SPG

**Planned prerequisite for comparing the C11 and Rust routes.** The current
[builtin profile](draft/adr/045-generic-builtin-interfaces.md) delegates
some concrete types and borrow checks to Rust. Move the following work
into the LLMLang frontend. Preserve the explicit type arguments required
by [user generics](draft/adr/046-generic-user-functions.md).

- [ ] Inventory the registered generic operations reachable from the bootstrap
  closure. Specify each receiver convention, ordered type parameters,
  concrete operand and result constraints, ownership, effects and failures.
  Reject an unsupported, ambiguous or incomplete application before emission.
- [ ] Resolve a builtin call once in the typed SPG using its registered
  rules and the edition's permitted operands. Bind its call site, exact
  provider and required contract, ordered concrete type identities, result,
  moves and borrows, relevant effects and target facts to verification and
  lowering. Include consumed inputs in evidence and specialization keys.
  Preserve historical package encodings. Decide any new persistent encoding
  before writing it.
- [ ] Have both emitters consume the same checked application. Compare values,
  error outcomes, evaluation order and resource lifetime. Record differences
  in target ABI separately. A backend must not choose a different overload
  or make an inadmissible borrow legal.
- [ ] Exercise the same generic provider at two legal element types, plus a
  moved receiver, an overlapping mutable borrow and a wrong result use.
  Require the same frontend diagnostics on both routes. Change only a
  type argument and show that stale specialization evidence cannot pass.
  Include cold and cached runs. Use an admitted integer or Boolean pair for
  bootstrap and test floating variants separately when supported.

**Exit.** A normal package produces a reproducible typed call record for
each reachable application before code generation. Both routes consume
those records, pass the positive cases and reject each negative case in
the frontend. Record outstanding builtins and unsupported target features
instead of narrowing the corpus silently.

### General lowering tasks

1. Start with the existing C11 validator milestone: lower the remaining opcode arms, state updates and index advance from the typed source. Keep byte-span diagnostics, guard/failure ordering and reference-case behavior. Change a body in a way that changes behavior and require the emitted C11 to change. Reject unsupported source before writing a partial translation.
2. Replace any remaining prepared entry, span or verifier inputs with the same source-driven lowering. Factor one boundary for typed calls, integer checks, ownership, layout, cleanup and observable order. Existing tools for prepared graphs remain comparison fixtures, not a second production input path.
3. Connect the normal package-directory entry to that pipeline. Resolve all reachable definitions, lower them and emit linkable C11 with the required startup and host adapters. Exercise a second valid package or implementation variant without changing the translator; malformed inputs must fail through the same entry point.
4. Keep the bootstrap tools single-threaded, with synchronous I/O and owned buffers/arenas with scoped borrows. Reuse an explicit host interface for file I/O, allocation and process operations. Verify failing I/O and allocation, bounded memory assumptions and cleanup across successive compilations. Do not introduce worker pools, async I/O or shared mutable memory into the bootstrap implementation.

**Exit:** On an ordinary package input, emit C11 from each reachable definition under the bootstrap profile, link fresh output, and pass differential cases against Rust at O0/O3. An unsupported reachable definition yields a source diagnostic and no partial result. This proves general source emission for the implemented slice, not yet self-hosting.

<a id="2-close-the-c11-bootstrap-first"></a>

## 2. Produce and reproduce both bootstrap artifacts

1. Use the existing Rust seed to build the LLMLang C11 translator. From the ordinary source inputs, generate C11 for **itself and** `llmlang-compiler-bootstrap`. This is `bootstrap-c`.
2. Build the generated C11 in a clean, offline environment once declared dependencies are available. Use the rebuilt tools to emit and link both packages again. Check each generation's actual link inputs: no carried compiler body, projector or Rust runtime may stand in for freshly emitted implementation. Existing receipts and examples can provide comparators, not measured inputs.
3. In parallel where practical, bring up the LLMLang-authored Rust translator on the same typed boundary. Generate Rust for **itself and** the same supplied bootstrap compiler package. This is `bootstrap-rust`, not the original hand-written seed. Build it with a compatible Rust toolchain, regenerate both source sets and verify both source parity and behavior. Rust is permitted in this route.
4. Compare the C11 and Rust artifacts against the shared suite, not against each other's text. Keep the C11 no-Rust link check separate. When either route can only translate a known package revision or fails on an otherwise valid second package, return to general lowering rather than approving the artifact.

**Exit (C11):** Both generated source sets reproduce through the C11-built tools; isolated links prove a bootstrap compiler rebuilt without `rustc` or Rust library/runtime after the seed. **Exit (Rust):** Both generated Rust source sets reproduce through the rebuilt tools and pass the same semantic checks. The C11 exit gates phase 3; both exits are required for the final state.

<a id="3-close-the-direct-llvm-ir-bootstrap"></a>
<a id="3-build-the-full-compiler-via-llvm"></a>

## 3. Grow the bootstrap-to-full LLVM handoff

1. After the C11 exit and the [class](plan-classes.md), [thread](plan-threads.md), [libc](plan-libc.md) and [synchronous I/O](plan-stdlib-io.md) acceptance gates, use the C11-built bootstrap executable as the producer of the first native full compiler. Keep the shared typed lowering boundary; add direct LLVM IR output instead of routing this stage through C or Rust.
2. Start with a small LLMLang package through the normal build entry, validate the emitted IR and link and run a native executable. Check integer/error semantics, layout and host calls with both positive and negative cases. Then add lowering in dependency order for the actual full compiler's unresolved closure: representations and calls, ownership/lifecycle and contracts, then advanced effects or concurrency wherever the closure requires them.
3. Extend the *input language understood by the bootstrap compiler* without introducing unsupported constructs into its own implementation. It stays serial and uses synchronous I/O, but may emit concurrent code for the full compiler. When a full source change introduces a requirement, add a focused lowering test before making it a handoff requirement. Keep both paths free of carried implementations.
4. Compile the complete `llmlang-compiler-full` package and its resolved dependencies from source, then link a freshly built executable. Check exact ABI and host providers, ownership and cleanup, checked overflow, observable effects and failure paths. Reject unsupported constructs with source diagnostics rather than masking them with LLVM assumptions. [LLVM preservation research](research/compiler-and-translation/RT-13/RESEARCH-SCENARIO-96-LLVM-UB-POISON-AND-SEMANTIC-PRESERVATION.md)

**Exit:** The bootstrap executable builds the complete native full compiler from supplied source in a clean environment. A test observes behavior from at least one feature used by the full compiler but not required by the bootstrap compiler's *own* source or runtime. No cached/prebuilt full-compiler modules stand in for emitted definitions.

## 4. Close the full compiler's release gates

1. Use the first `llmlang-compiler-full` to compile its own entire package again through direct LLVM IR. Link the fresh output, run the shared suite on both generations, and compare emitted IR and observations within equivalent build settings. From the first LLVM-native generation onward, this path requires neither Rust nor emitted C.
2. Close full-release coverage separately: map each adopted Linux x86-64 System V feature and required feature interaction to positive programs, negative cases where applicable and the evidence expected for the resulting binary. Run the normal package entry point for the release executable. A passing self-rebuild only covers features used by the compiler's own package.
3. Optimize after semantic agreement. Establish a serial baseline; measure parallel package compilation and other optimizations on representative workloads. If parallel mode ships, it must preserve the observable results, failure behavior and required deterministic output. The bootstrap producer remains single-threaded.

**Exit:** Two native full generations pass the self-rebuild gate, and the released executable passes the full feature matrix. Report measured performance and any unadmitted target or runtime behavior separately.

<a id="4-build-and-accept-the-native-llmlang-server"></a>

## 5. Migrate and accept the native LLMLang server

1. Build a minimal LLMLang server package with the full compiler. Wire its normal entry point and MCP transport to the typed Toolchain operations. Use the existing server as a behavioral reference; do not make it an implementation or launch dependency.
2. Move complete vertical workflows in order: package import and read-only inspection; workspace/Change Set authoring and persistence; validation, proof and failure reporting; then package build, import/export and supported MCP interactions. For each slice run the matching acceptance cases against the newly emitted executable, including refusal and recovery paths. Select external tools and native providers through the declared interfaces.
3. Build the full server source closure with the released compiler from a clean checkout and run all adopted server acceptance cases. Inspect linkage and process dependencies to rule out the legacy Rust server. Treat compatibility and failure behavior as release checks, not just protocol reachability. [Architecture RFC](draft/RFC.md) · [Existing server test surface](draft/build/server/README.md)

**Exit:** The freshly built LLMLang server satisfies the supported Toolchain/MCP contract without the old Rust server. Bootstrap and compiler release checks remain independently required.

## Shared acceptance checks

- Use the normal package build path and the same executable for the tested operation and suite per generation/optimization level. Exercise O0 and O3. Reuse the applicable 41 Hello World, Echo and Calculator process cases, 24 malformed-directory refusals and the bound-entry omission control. Distinguish runtime status and output from compiler rejection, which must leave no partial translation. [Baseline cases and controls](tools/bootstrap/v24-own-directory.md#recorded-replay-result)
- Check `I64/U64` through both source routes: signed bounds, unsigned values above the signed limit, narrowing, division failures and checked overflow. Do not emit C undefined behavior or depend on a Rust build mode for LLMLang semantics.
- Test two compatible implementations or package versions and an independently authored in-profile package. Changing a valid body changes emission and behavior as appropriate; adding an unsupported feature rejects even a familiar package. Record fresh-output link provenance and observed results, without mandating stored versions or hashes.
- Compare complete deterministic output within the same route when regenerating C11, Rust or LLVM IR. Compare observable behavior across different routes. Require a live clean self-rebuild for a closure claim; replay and fixtures cannot substitute for it.
