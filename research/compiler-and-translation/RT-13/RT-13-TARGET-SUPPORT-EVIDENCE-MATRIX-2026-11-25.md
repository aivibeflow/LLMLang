# RT-13 — Backend target support evidence matrix

The matrix records the architecture and CPU features, OS boundary, ABI, object format, linker, sysroot or libraries, runtime, toolchain and tested operation for each candidate target profile. The branch baseline is `2ca86bf005c6f49ecd49213dfdc4690e642d05a9`. [Machine-readable target matrix](TARGET-SUPPORT-MATRIX-01/matrix.json) · [LLVM backend issue](https://github.com/aivibeflow/LLMLang/issues/330)

| Profile family | Artifact and environment | Scope of checked evidence |
|---|---|---|
| x86-64 Linux raw | Freestanding ELF64, LLD 23.1.1, native Linux | Raw read, write and exit behavior |
| AArch64 Linux raw | Freestanding ELF64, LLD 23.1.1, QEMU Linux user mode | AArch64 syscall entry and byte traces |
| Cortex-M3 Thumb | Freestanding ELF32, LLD 19.1.7, QEMU board model | Startup copying, clearing and retained RAM |
| Wasm32 JavaScript host | LLVM/Wasm LLD 19.1.7 or direct WABT, two Node versions | Checked scalar input and host import effects |
| RV64 with A, with or without Zabha | Freestanding ELF64, LLD 19.1.7, QEMU machine with two harts | Byte and word RMW and a scoped fence fixture |
| RV64 without A, Zaamo and Zalrsc | Freestanding object, no resolved runtime helper closure | Four required atomic helper symbols |
| AArch64 with or without LSE | LLVM 19.1.7 ELF object inspection | Selected exclusive or LSE instruction forms |
| Hosted x86-64 call-convention comparison | Linux ELF64 with System V and explicit Microsoft x64 function conventions | One aggregate return and a pointer bridge |
| Native x86-64 Windows | PE/COFF, Windows SDK and native execution unverified | Coverage remains unknown |

The machine-readable matrix has 11 profiles. The auditor checks the exact hashes of five underlying receipts and reconciles each family with its runtime or object observations. Nine controls test requested evidence scope. Emulated AArch64 does not establish physical execution. An inspected LSE object has no native runtime evidence in this matrix. An unresolved atomic link has no linked execution evidence. The matching Linux calling convention witness leaves Windows system linkage and execution unverified. A broader operation on a tested native profile also remains unverified. [Matrix audit receipt](TARGET-SUPPORT-MATRIX-01/evidence.json)

The matrix covers currently recorded fixtures and selection constraints. A target-wide conformance or supported-product claim requires broader operations, exact toolchain and ABI profiles, runtime availability, and a reviewed acceptance inventory. This work completes a checked candidate matrix and leaves production target selection open. [LLVM backend architecture](LLVM-BACKEND-ARCHITECTURE.md)

## Reproduction

Use CPython 3.12.14. The audit checks existing receipts without rebuilding their artifacts. The linked source studies carry their tool versions and replay commands. Hash seeds 1 and 2 produced identical audit receipts.

```bash
fixture=research/compiler-and-translation/RT-13/TARGET-SUPPORT-MATRIX-01
LC_ALL=C PYTHONHASHSEED=1 python3 -B "$fixture/run.py" > /tmp/llmlang-rt13-target-matrix.json
cmp "$fixture/evidence.json" /tmp/llmlang-rt13-target-matrix.json
```

## Stock alias and ordered-effect portability slice

**Study** `backend-effect-portability/c2` · **Experiment**
`ORDINARY-ALIAS-EFFECT-PORTABILITY-01` · **Disposition** Partial

**Baseline** [Draft #1098](https://github.com/aivibeflow/LLMLang/pull/1098) at
`6de89b69ef3b4bad73126441299ebdd29230b9ef`, tree
`bcddc6e12e1235897281ba2e5616632945fc8128`, Stage 6 registry blob
`a78babf7482f4a1083e348ab3d7101b1b4e4605a`.

The exact [registry criterion](../../research-management/registry/stage-6.json)
asks to “Run the same extended effect and resource cases on two
backends across the target matrix. Compare trace and rejection outcomes,
distinguish artifact inspection from execution and prioritize unresolved
disagreements.” This slice supplies a common, ordinary published source
for two target artifacts on one maintained backend. The Linux x86-64
artifact runs through a separate consumer. The macOS arm64 artifact has
cross-emission and compile-refusal evidence.

### Prior receipts and profile qualification

The registered reports cover several distinct subjects. The
[common-subset receipts](RT-13-COMMON-SUBSET-BACKEND-RECEIPTS-2026-11-25.md)
cover archived generated integer backends.
[Ordered rollback](RT-13-ORDERED-ROLLBACK-CROSS-BACKEND-2026-11-25.md)
covers a hosted resource fixture.
[Descriptor effects](RT-13-REAL-DESCRIPTOR-LIFECYCLE.md),
[Linux guest](RT-13-REAL-DESCRIPTOR-LINUX-USER.md),
[raw syscall](RT-13-REAL-DESCRIPTOR-RAW-LINUX.md) and
[JS-hosted Wasm](RT-13-JS-HOST-DESCRIPTOR.md) check foreign environments.
The shared-slot series checks [native and Wasm workers](RT-13-SHARED-SLOT-ATOMIC.md),
[AArch64](RT-13-AARCH64-SHARED-SLOT.md) and
[RV64GC](RT-13-RV64GC-SHARED-SLOT.md). The other registered reports cover
[hosted cleanup](RT-13-HOSTED-CANCEL-CLEANUP-PORTABILITY.md),
[floating-point environment](RT-13-FENV-SCOPE-PORTABILITY.md),
[positioned I/O](POSITIONED-DESCRIPTOR-PORTABILITY-01/REPORT.md),
[pipe EOF](PIPE-EOF-PORTABILITY-01/REPORT.md), and
[inherited descriptor aliases](INHERITED-DESCRIPTOR-ALIAS-01/REPORT.md).
These remain exact scoped observations on their own source and target
profiles. The common-integer and target-matrix archive audits at the
top of this report reproduced byte for byte on CPython 3.12.14 before
the new experiment. The [protocol](ORDINARY-ALIAS-EFFECT-PORTABILITY-01/protocol.json)
pins all 15 registry report objects and the two replayed archive receipts.

At this baseline the stock `build_package` selector accepts
`linux-x86_64` and `macos-aarch64`. Both route through the maintained
Rust lowering and rustc. The two optimizer settings are modes of that
backend. A neutral Rust library qualification emitted an ELF64 x86-64
member and a Mach-O arm64 member with rustc 1.85.1 and both installed
Rust standard-library targets. The host is Linux x86-64 and did not
have the macOS SDK or a compatible native host. The qualification
establishes compiler target availability, and the actual fixture tests
which stock package operations succeed. [Stock selector](../../../draft/src/server/lib.rs) · [Stock compiler invocation](../../../draft/src/server/native.rs) · [Supported usage](../../../draft/build/server/README.md#apple-silicon-file-and-stream-io)

The [protocol, bodies and exact input roster](ORDINARY-ALIAS-EFFECT-PORTABILITY-01/protocol.json)
were published at `ae64da508962c312bbfca7ed8c9967da76fbebd8`. The runner
and independent checker were published at
`8f3d6c0657e5855ba98bbe3f40ef2d5943250fd5`. Two initial authoring attempts
stopped before building or collecting trace outcomes. The first required
identical body bytes and the second exposed the stock constructor
rewrite. The final protocol at
`54264d170be7841d90f8c61a78501a1c4c9cdb0c` was read back on the isolated
remote branch before running both full seeds. The checks allow the
stock lexical printing and exact constructor substitution to the bound
`Record_<implementation>` row. The supplied inputs, controls, and
cohort stayed fixed. After collection, the runner gained a replay-only
exception for this appended report and the auditor gained stricter diagnostic
and same-source/environment comparisons. The fixtures and protocol did not change.

### Exact workload and outcomes

One fresh ordinary published snapshot uses a `Frame` with a mutable I64
cell and three ordered I64 log slots. The [two stored source bodies](ORDINARY-ALIAS-EFFECT-PORTABILITY-01/bodies.json)
write the cell either directly or through a short exclusive reference.
For every start and replacement in `0..2`, the mode leaves, replaces,
or replaces and restores the cell. The Rust consumer creates a new
record for each case and prints all three log slots, the final cell,
and the return value. It calls the exact returned Rust library
exports and does not implement the update. The independent Python audit
computes each expected vector from the input alone.

```mermaid
flowchart LR
    A["Exact published direct and borrowed-field bodies"] --> B["Stock build_package"]
    B --> C["Linux ELF rlib"]
    B --> D["macOS Mach-O rlib"]
    B --> E["Unsupported target selector"]
    C --> F["Link and execute independent Rust consumer"]
    D --> G["Inspect relocatable archive member"]
    H["Independent input-to-trace oracle"] --> F
    I["Shared write and overlapping loans"] --> B
```

| Planned profile | Positive outcome, O0 and O3 | Invalid inputs |
| --- | --- | --- |
| Linux x86-64 | ELF64 members, linked consumers and **108 complete native observations per seed**. Each optimization has 27 exact inputs per source variant. | Shared write refuses with rustc `E0594`. Live overlapping exclusive loans refuse with `E0499`, at both settings. |
| macOS arm64 | Two stock cross-emitted Rust library archives per seed. Each contains an arm64 Mach-O member. There are no target execution observations. | Both source mutations refuse during cross-compilation on Linux with the same corresponding diagnostics at O0 and O3. |
| Linux AArch64, Linux RV64, WASI, Windows x86-64 | All eight positive build requests, one per target and optimization, return `UnsupportedProfile` at the stock selector. | The 16 associated invalid rows retain the status that the positive selector controls cover their lane. No additional diagnostic observations are attributed to them. |

This accounts for **36 rows per seed**. Each of the two native rows has
54 observations. Each of the two macOS rows has an object receipt only.
The 16 build refusals consist of eight borrow diagnostics and eight
target refusals. The other 16 matrix rows are the explicitly recorded
selector-covered invalid cases. In both seeds, ordinary publication
accepted the manifests for the positive and the two negative source
subjects with `NO_OBLIGATIONS`. This is a plain-contract fixture. The
negative judgments are compiler-stage refusals, and no invalid source
executes. Imported snapshots and successful native builds are labelled
`unchecked`.

The complete ordered trace agrees for all successful Linux calls. For
each optimizer, swapping the middle and last events changes 12 of 54
vectors while preserving their final cell and scalar result. For
example, a restore after replacing 0 with 2 records `[0,2,0]`. A
result-only observer cannot distinguish `[0,0,2]`. The separate auditor
rejects a missing row, duplicate coordinate and this same-result trace
mutation. It also independently checks compiler diagnostic classes and
the recorded machine header for each emitted member.
[Raw seed 37](ORDINARY-ALIAS-EFFECT-PORTABILITY-01/raw-37.json) ·
[Raw seed 91](ORDINARY-ALIAS-EFFECT-PORTABILITY-01/raw-91.json) ·
[Independent summary](ORDINARY-ALIAS-EFFECT-PORTABILITY-01/evidence.json)

Both seeds preserve the exact published source, implementation and
snapshot identities, complete Linux traces, linked consumer identities,
and negative diagnostic text after scratch path substitution. Their
four library archive digests differ. macOS O0 also differs by 16 bytes
in archive and object size. These are retained as actual artifact
differences. The audit checks the machine type and exact observations
without requiring equality of separately generated archive bytes. The
causes of those byte differences were not established.

### Residual matrix

| Outstanding scope | Smallest useful control |
| --- | --- |
| Darwin arm64 native behavior | On a maintained Apple Silicon host with the declared Rust and SDK tools, execute the same stored-source snapshot with the same consumer and all 54 coordinates per optimizer. Compare the ordered fields and compile refusals separately from the Linux result. |
| A second maintained lowering | Establish a supported production route that consumes the same package or provides independently checked source correspondence. Replay both negative inputs before running the exact positive cohort. The existing C/LLVM/Wasm studies and stage-0 output cannot serve as that route for this selected package. |
| Other architectures, browser lanes and embedded profiles | Keep the eight observed selector refusals and the legacy per-profile evidence. For each newly supported selector, confirm its object/link/runtime prerequisites before assigning an execution row. Browser and embedded lanes have no current stock runtime observation here. |
| Resource, concurrency and general alias effects | This fixture owns one local scalar frame and admits no external provider. Repeat the same-subject comparison with one real retained resource and an independently observed cleanup outcome when there are two applicable native routes. Neither these traces nor the historical resource fixtures establish that composition. |

The descriptor, syscall, atomic, cancellation and floating-point studies
remain separate evidence. This does not establish a second maintained
backend, macOS native execution, a stock C11/LLVM self-hosted path or a
platform-wide guarantee. The registry criterion remains open.

### Reproduce

Use Linux x86-64 with CPython 3.12.14, Git 2.56.1, GNU ar, the repository's
local Toolchain setup and rustc 1.85.1 with x86-64 Linux and arm64 Darwin
Rust standard libraries. The exact stock server build used `cargo build
--locked --offline --manifest-path draft/build/server/Cargo.toml --bin
llmlang-server`. Use a stock server built from the pinned source tree and
Cargo inputs, available as `$LLMLANG_SERVER`, and the exact selected
compiler as `$RUSTC_1851`. The two original receipts record distinct
artifact identities, the server identity and both target core libraries.

```bash
set -euo pipefail
study=research/compiler-and-translation/RT-13/ORDINARY-ALIAS-EFFECT-PORTABILITY-01
out=$(mktemp -d)
for seed in 37 91; do
  TMPDIR="$out" LC_ALL=C PYTHONHASHSEED=$seed timeout 300s python3 -B "$study/run.py" \
    --server "$LLMLANG_SERVER" --rustc "$RUSTC_1851" > "$out/seed-$seed.json"
done
python3 -B "$study/audit.py" "$out/seed-37.json" "$out/seed-91.json" | cmp "$study/evidence.json" -
python3 -B "$study/audit.py" "$study/raw-37.json" "$study/raw-91.json" | cmp "$study/evidence.json" -
```

The replay requires only the pinned ordinary source, runner dependencies,
local tools and published study inputs. The checker uses a separate
formula and coordinate roster without importing the native runner.
This is independent validation of the observed rows. A stock compiler
or semantic-refinement proof and independent human review remain
outside this artifact.
