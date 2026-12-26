# Bootstrap plan for C11 and direct LLVM IR

**Solver bootstrap extension:** [ADR-083](draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) targets LLMLang-authored solver and checker, independently justified from a pinned seed/root. [SMT-38–40](plan-smt.md) require exact compiled artifact correspondence and scoped migration; this strategic goal does not block or relax the existing compiler and server bootstrap gates. External solvers remain eligible.

Build `llmlang-compiler-bootstrap` through generated C11 on Linux x86-64 first. Then use that compiler to build `llmlang-compiler-full` through direct LLVM IR and prove the full compiler's independent self-rebuild. The accepted Rust bootstrap remains the initial seed and comparison route. The source subset used to write the bootstrap tools is distinct from the input language the bootstrap compiler must handle and from the full compiler's release profile. [ADR-016](draft/adr/016-compiler-bootstrap.md) · [v24 package-directory evidence](tools/bootstrap/v24-own-directory.md)

Direct LLVM IR is mandatory for the first native full compiler and its
self-rebuild in this plan. [LL-020](PLAN.md#ll-020--define-llvm-backend-role-and-semantic-boundary)
governs the production backend configuration. Keep the lowering boundary
replaceable and evaluate that configuration before release. The first
LLVM executable can be built while the production decision is open.

## Final state

The deliverables below are separate. Passing a bootstrap self-rebuild does not establish full-language support or server readiness.

| Deliverable | Final requirement |
| --- | --- |
| `llmlang-compiler-bootstrap` | Compiler implemented in LLMLang using only `target_profile = bootstrap`. It must emit direct LLVM IR and link the native `llmlang-compiler-full` from its complete, resolved source closure. It runs on one thread with synchronous I/O and a simple ownership-based memory model. It may omit optional optimization, caching, incremental-build services or language features not required by that closure. |
| `llmlang-compiler-full` | Compiler implemented in LLMLang. Its own code may use any feature in the adopted release profile. It first rebuilds itself via direct LLVM IR on Linux x86-64 System V. The released configuration must compile itself and every valid program in the full profile on that target, with evidence for each supported mode. |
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
    B0["B0 · Current sources and Rust baseline"] --> B1["B1 · Shared typed lowering"]
    B1 --> B2C["B2C · C11 self-rebuild"]
    B1 --> B2R["B2R · Rust self-rebuild"]
    B2C --> B3a["B3a · First LLVM executable"]
    B3a --> B3b["B3b · Build full from source"]
    G["Checks required by the full compiler sources"] --> B3b
    B3b --> B4a["B4a · Native self-rebuild"]
    B4a --> B4b["B4b · Full profile release"]
    B2R --> B4b
    D["LL-020 · Production decision"] --> B4b
    B4b --> B5["B5 · Native server acceptance"]
```

Arrows show required results. The C11 self-rebuild opens the LLVM work.
The Rust self-rebuild can proceed independently after B1. Both routes
must pass before release. Server development can begin earlier than B5.

## 0. Establish the source and feature inventory

1. Re-run the applicable Rust reference cases against the current
   [compiler package](draft/packages/bootstrap_rust_compiller/README.md#rebuild-evidence)
   through the normal build path. Record the actual snapshot, Linux entry,
   selected fields and definitions, lowering, linked inputs and observed
   behavior. Keep the reproducible Rust seed available. Treat historical
   `bootstrap_scalar` results as scoped evidence. Require historical
   builds only for applicable [release cases](draft/adr/079-release-only-package-migration.md).
   A current self-rebuild claim requires fresh evidence for the current
   package, even when the archived v24 cold build passed.
2. Enumerate the bootstrap compiler and both translator packages from the authentic typed SPG and the ordinary resolved package graph. Include exact selected call targets, package-private definitions, startup, initializers, cleanup, foreign imports and every reachable implementation used in code generation. Check which source bodies are already lowered and mark prepared tables, fixtures and carried objects separately.
3. Accept `lang.type.i64` and `lang.type.u64` as the required optional minimum for both source routes. Add a feature only for a demonstrated reachable requirement, after both source emitters preserve its semantics. Maintain a separate feature inventory for the full compiler's source closure; it may exceed the bootstrap subset.

**B0 exit.** Record the live baseline and a generated inventory of the
remaining lowering work, optional features and target dependencies.
Keep missing source packages and unsupported paths visible. A name or
implementation ID cannot select the inventory. Apply the
[common profile](draft/adr/076-target-profile-capability-bitset.md#shared-crust-bootstrap-profile)
when assessing bootstrap sources.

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
  Preserve archived bytes. Decide any new persistent encoding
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

**B1 exit after B0.** On an ordinary package input, emit C11 from each reachable definition under the bootstrap profile, link fresh output, and pass differential cases against Rust at O0/O3. An unsupported reachable definition yields a source diagnostic and no partial result. This establishes source emission for the implemented slice. Self-rebuild has its own tests in phase 2.

<a id="2-close-the-c11-bootstrap-first"></a>

## 2. Produce and reproduce both bootstrap artifacts

### B2C. C11 self-rebuild after B1

Use the Rust seed to build the LLMLang-authored C11 translator. Generate
C11 for that translator and `llmlang-compiler-bootstrap` from their normal
package inputs. Package both source sets and the build recipe as
`bootstrap-c`. With declared dependencies available, build offline in a
clean environment. Use the rebuilt translator to emit both packages
again, then link and exercise the fresh outputs.

**Exit.** Both C11 source sets reproduce byte for byte under fixed inputs.
Inspect each link to exclude carried compiler bodies, projectors,
`rustc` and Rust library/runtime dependencies after the seed. Pass the
shared cases with the rebuilt tools. This exit permits B3a.

### B2R. Rust self-rebuild after B1

Use the same typed boundary to generate Rust for the LLMLang-authored
Rust translator and the same supplied bootstrap compiler package.
Package the sources and recipe as `bootstrap-rust`. Use the pinned Rust
toolchain to build offline, regenerate both source sets and link the
fresh outputs. Retain the [Stage 0 and same-revision comparisons](draft/adr/016-compiler-bootstrap.md#implementation-validation).

**Exit.** Both Rust source sets reproduce byte for byte under fixed inputs
and the rebuilt tools pass the same semantic checks. The hand-written
seed alone cannot satisfy B2R.

For each route, require a second independently authored, valid package
and a negative case outside the admitted subset. At B4b compare observed
behavior on the same input revision across both routes. Record both
member results, their separate execution ABI and host dependencies and the
exact common inputs required by [ADR-076](draft/adr/076-target-profile-capability-bitset.md#shared-crust-bootstrap-profile).
Neither individual exit grants composite admission.

<a id="3-close-the-direct-llvm-ir-bootstrap"></a>
<a id="3-build-the-full-compiler-via-llvm"></a>

## 3. Grow the bootstrap-to-full LLVM handoff

### B3a. First LLVM executable after B2C

Start with a small LLMLang package through the normal build entry.
Use the C11-built bootstrap executable to emit direct LLVM IR from the
shared typed representation. Validate the IR, link it and run the binary.
Check the package's integer and error semantics, layout and host calls.
Exercise checked overflow at O0 and O3, including a control where the
LLVM verifier accepts IR that loses the error outcome. The comparison
with LLMLang behavior must detect that mismatch.
[Integer preservation experiment](research/compiler-and-translation/RT-13/RESEARCH-SCENARIO-96A-LLVM-INTEGER-PRESERVATION.md)

**Exit.** The executable matches the expected observations and malformed
or unsupported source fails before partial output. This gate covers
only the sample's actual dependencies. It can pass before the complete
full compiler source is available.

### B3b. Build the full compiler from source after B3a

Resolve the complete `llmlang-compiler-full` source closure. Include
startup, callbacks, generated helpers, cleanup and native providers.
For each reachable requirement record the source path, applicable task
and test result on this backend. Follow the task's own prerequisites.
Recompute this list after a source, binding, target or provider change.
Apply the following checks when their subject is present.

| Requirement in the resolved program | Checks owned by the related plan |
| --- | --- |
| Record declarations, construction, operations and state contracts | [Classes](plan-classes.md) C01–C03 for records, C04 for calls, C05–C06 for invariants and composition, C07 for managed publication, C08 for parent subobjects |
| Ownership, atomics, native threads or suspension | [Threads](plan-threads.md) T01–T03 for applicable frontend and ownership checks, T04–T05 for atomics, T06 for native threads and TLS, T07 for suspension and foreign boundaries, T07b for scheduling effects including implicit cleanup |
| Tasks, scheduling or migration | T08–T10 for scheduler, stackless execution and cancellation, T11 for task-local state, T12 for pinned fibers, T13 for worker pools and movable stackless tasks, T14 for movable stackful fibers. Apply T16 only to an opted-in heavy scheduling profile. |
| C layout, linkage, synchronous libc or POSIX threads | [libc](plan-libc.md) §§1–2 for ABI and linkage, §3 for the TLS and I/O slice, §4 and T06-ABI for POSIX thread adapters |
| Coroutine calls through libc | libc §5 for single-thread execution, §6 and T11-ABI for shared `errno`, §7 for migration |
| Synchronous file operations | [Synchronous I/O](plan-stdlib-io.md) IO01–IO05 for the selected operations, IO06 for public parity, IO07 for direct provider cleanup, IO08 for borrowed files and IO09 for coroutine cleanup where applicable |

Extend the input language the bootstrap compiler understands while
keeping its own implementation serial with synchronous I/O. It can emit
concurrent code if the full compiler needs it. Add a focused lowering
test for each new requirement. Exercise exact ABI and provider selection,
ownership and cleanup, observable effects, checked overflow and failures.
Reject unsupported constructs with source diagnostics.
[LLVM preservation research](research/compiler-and-translation/RT-13/RESEARCH-SCENARIO-96-LLVM-UB-POISON-AND-SEMANTIC-PRESERVATION.md)

**Exit.** In a clean environment the C11-built bootstrap executable
emits the complete full compiler through direct LLVM IR and links a
fresh binary. Exclude cached or prebuilt full-compiler modules. Observe
at least one feature used by the full compiler beyond the bootstrap
producer's own source or runtime needs. An unchecked reachable dependency
blocks this exit. Unrelated runtime milestones can proceed separately.

## 4. Close the full compiler's release gates

### B4a. Native self-rebuild after B3b

Use the first native `llmlang-compiler-full` to compile its entire
package again through direct LLVM IR. Link the fresh output. Have
both native generations compile the same sources under identical
settings. From the first native generation onward the rebuild must
run without Rust or emitted C.

**Exit.** Both generations pass the shared suite and produce identical
deterministic IR and matching observations. Keep the actual link inputs
and executable identities for each generation.

### B4b. Production release after B4a, B2R and LL-020

1. Complete both source-route checks on the same bootstrap inputs.
   Record the composite result and retain B4a's LLVM results separately.
2. Resolve [LL-020](PLAN.md#ll-020--define-llvm-backend-role-and-semantic-boundary)
   using a target matrix, controlled comparisons on the same workloads,
   semantic preservation checks and maintenance costs. Record the chosen
   configuration, modes and exclusions. If a shipping path differs from
   the one measured in B4a, repeat the applicable rebuild and conformance
   checks on the shipping path. [Backend comparison protocol](research/compiler-and-translation/RT-13/LLVM-BACKEND-ARCHITECTURE.md#92-comparative-benchmark-protocol)
3. Use the normal package entry point to test every adopted Linux
   x86-64 System V feature and required interaction, including those
   absent from the compiler source. Map each to positive programs,
   applicable negative cases and evidence for the resulting binary.
   Include C11 from the classes plan for the complete synchronous class
   profile and T15 from the threads plan for the full concurrency profile
   when those profiles are claimed. Check each advertised I/O and libc
   capability against its own acceptance cases.
4. Optimize after semantic agreement. Establish a serial baseline and
   measure optimizations on representative workloads. If parallel builds
   ship, compare results, failure behavior and deterministic output
   against that baseline. Keep the bootstrap producer single-threaded.

**Exit.** The released compiler passes the complete adopted matrix in
the selected configuration. Report performance, assumptions and excluded
target or runtime behavior. A missing required case leaves release open.

<a id="4-build-and-accept-the-native-llmlang-server"></a>

## 5. Migrate and accept the native LLMLang server

**B5 requires B4b for acceptance.** Use the server's own resolved
source and runtime requirements to select the applicable checks from
phase 3. Exercise early workflows on candidate builds, then rerun the
complete suite on the released compiler's output.

1. Build a minimal LLMLang server package with the full compiler. Wire its normal entry point and MCP transport to the typed Toolchain operations. Use the existing server as a behavioral reference; do not make it an implementation or launch dependency.
2. Move complete vertical workflows in order: package import and read-only inspection; workspace/Change Set authoring and persistence; validation, proof and failure reporting; then package build, import/export and supported MCP interactions. For each slice run the matching acceptance cases against the newly emitted executable, including refusal and recovery paths. Select external tools and native providers through the declared interfaces.
3. Build the full server source closure with the released compiler from a clean checkout and run all adopted server acceptance cases. Inspect linkage and process dependencies to rule out the legacy Rust server. Treat compatibility and failure behavior as release checks, not just protocol reachability. [Architecture RFC](draft/RFC.md) · [Existing server test surface](draft/build/server/README.md)

**Exit.** The freshly built LLMLang server satisfies the supported
Toolchain/MCP contract without the old Rust server. Include the
dependency replacement and replay checks below for the adopted profiles.

## Shared acceptance checks

- Use the normal package build path and the same executable for the tested operation and suite per generation/optimization level. Exercise O0 and O3. Reuse the applicable 41 Hello World, Echo and Calculator process cases, 24 malformed-directory refusals and the bound-entry omission control. Distinguish runtime status and output from compiler rejection, which must leave no partial translation. [Baseline cases and controls](tools/bootstrap/v24-own-directory.md#recorded-replay-result)
- Check `I64/U64` through both source routes: signed bounds, unsigned values above the signed limit, narrowing, division failures and checked overflow. Do not emit C undefined behavior or depend on a Rust build mode for LLMLang semantics.
- Test two compatible implementations or package versions and an independently authored in-profile package. Changing a valid body changes emission and behavior as appropriate. Adding an unsupported feature rejects even a familiar package. Record the actual versions, snapshot IDs, toolchain, link inputs and observations for each run. Keep package identities out of the translator's eligibility rules.
- Compare complete deterministic output within the same route when regenerating C11, Rust or LLVM IR. Compare observable behavior across different routes. Require a live clean self-rebuild for a closure claim; replay and fixtures cannot substitute for it.

### Dependency replacement and replay

Use current fixtures or a supported release for the replay checks below.
Use the reader and build path for the selected profile. Exercise mutation and stale-commit handling through the server.
Under [ADR-061](draft/adr/061-exact-package-dependency-versions.md),
run alternative graphs in fresh instances or explicitly replace the
active state. A server resolves one current snapshot per package name
across clients and targets. Reject conflicting pins in a dependency
diamond in either traversal order and report both paths.

For the [unified imports](draft/adr/073-unified-imports-and-foreign-calling-conventions.md)
and [content-addressed version](draft/adr/075-content-addressed-binding-versions.md)
profile, include this regression when the reader adopts that profile.

1. Verify and build A importing B at version V. Record the full resolution,
   including B's snapshot and its import of C at X. Prepare a workspace
   commit against those inputs.
2. Stage a compatible replacement in which B imports C at Y. Require a
   new B snapshot with the same V. Verify affected callers and targets
   before atomic activation. Reject an incompatible or stale replacement
   without changing the active graph.
3. After successful activation, reject the outstanding commit based on
   the previous B snapshot. Reverify A and rebuild with fresh and warm
   caches. Both runs must identify the new graph, with evidence reused
   only when its premises still hold.
4. Restore the original exact inputs on a fresh instance. Reproduce the
   original selection and output. Remove a required input and require
   explicit failure without substitution from history.

## Task register

| ID | Status | Depends on | ADRs | Edition / profile | Acceptance | Negative control | Evidence | Remaining |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| B0 | partial | - | 016, 076, 079 | bootstrap | Inventory live sources and Rust baseline | Reject archived evidence for current inputs | Archived v24 cold rebuild #1013 | Trace current package and translators |
| B1 | partial | B0 | 039, 045, 046, 076 | bootstrap | Match C11 and Rust at O0/O3 | Reject stale generic specialization | C11 slices #1062 and #1064 | Complete typed lowering for ordinary packages |
| B2C | planned | B1 | 016, 076 | c-lang | Reproduce both C11 source sets offline | Reject Rust dependencies after seeding | - | Rebuild translator and compiler from C11 |
| B2R | planned | B1 | 016, 076 | rust-lang | Reproduce both Rust source sets offline | Reject seed-only rebuild claims | - | Compare fresh generations and behavior |
| B3a | planned | B2C | 039, 076 | Linux x86-64 System V | Run first LLVM executable at O0/O3 | Detect lost checked overflow | - | Emit and link a sample package |
| B3b | planned | B3a | 016, 039, 076 | Linux x86-64 System V | Build full compiler from complete sources | Reject prebuilt compiler modules | - | Verify reachable dependencies through LLVM |
| B4a | planned | B3b | 016, 039 | Linux x86-64 System V | Match both generations' IR and behavior | Reject Rust or generated C dependencies | - | Rebuild full compiler through LLVM |
| B4b | planned | B4a, B2R, LL-020 | 016, 039, 076 | full release | Pass composite and release matrices | Reject missing required feature cases | - | Validate all shipping modes |
| B5 | planned | B4b | 015, 031, 061, 073, 075 | native server | Pass Toolchain and MCP workflows | Reject stale commits at unchanged VersionHash | - | Build independently and test replay |
