# Positioned I/O across two independent descriptors

**Registry study** `backend-effect-portability` · criterion c2 · `RT13-POSITIONED-DESCRIPTOR-PORTABILITY-01`\
**Baseline** `4c68f734ce46ed8c4e7f8761e33cede5190d83d8`\
**Status** Supported for the selected exact hosted matrix, with c2 open\
**Updated** 2026-12-20

## Question and scope

Do two real descriptors opened independently on the same file retain their individual positions while one issues positional reads and writes? The [previous descriptor study](../RT-13-REAL-DESCRIPTOR-LIFECYCLE.md) compared a write, close, and post-close probe across libc and WASI. Its [Linux-user follow-up](../RT-13-REAL-DESCRIPTOR-LINUX-USER.md) added guest libc profiles. This experiment brings both live resources and a cursor effect into the same operation: access at an explicit byte offset, visibility of resulting file bytes, independent descriptor positions, and later sequential read and cleanup.

The [preregistered cases](protocol.json) start each run with the disposable file `abcdef`. The [same C core](case.c) opens A and B independently, seeks to byte positions 2 and 4, performs admitted positional read and write on A, and reads one ordinary next byte from each. This is followed by close in B/A order and two liveness probes. The operation accepts counts 0 through 3 and offsets 0 through 7. Rejected length or offset returns without any operation-level descriptor calls. The C core is compiled for native GCC x86-64, LLVM AArch64 and RV64GC Linux-user guests, and LLVM wasm32. Provider code adapts POSIX libc and the [actual WASI Preview 1 imports](wasi.c). The Node wrapper forwards those imports to its WASI implementation while observing their returned status.

## Observable outcomes

| Preregistered check | Result per full replay | Independent evidence |
| --- | --- | --- |
| Normal cursor, effects and bytes | 56 matching runs, seven cases on eight target/optimization cells. The admitted operations retain positions 2 and 4 before the final sequential reads. Short, EOF and zero-length results match the independent byte model. Closing B then A leaves both descriptor entries unavailable. | The [audit](audit.py) independently projects two cursor states and the file bytes from the frozen inputs. The [raw record](raw-observation.json) retains all numeric statuses, counts and packed bytes. |
| Naive positional implementation controls | 16 live controls. Replacing either positional read or write by seek plus its ordinary counterpart preserves success, the positional read bytes and the final file, while A moves to offset 5 and its next byte changes from `c` to `f`. B remains at offset 4 and reads `Y`. | Both mutations are executed in every cell and rejected by the full observation oracle. [Cursor chart generator](chart.py) |
| Rejection and provider binding | The negative inputs perform no operation-level descriptor calls. Read-only write is denied and both entries are cleaned up. Withholding the actual `fd_pread` import produces two invocation-independent `LinkError` results, leaves the file unchanged, and reaches no forwarded effect. | Both WASI intent paths inspect the expected import set and call the real runtime. In the Linux-user profiles 12 guest syscall logs confirm the event order for the ordinary case and the two naive substitutions. |

```mermaid
flowchart LR
    A["Open two independent descriptors to abcdef"] --> B["Seed A at 2 and B at 4"]
    B --> C["Read and write at explicit offset using A"]
    C --> D["Probe both cursors"]
    D --> E["Next sequential read through both descriptors"]
    E --> F["Close B then A and check liveness"]
    B --> X["Control substitutes seek plus ordinary I/O"]
    X --> D
```

The arrows depict the operation and the two substitution controls. On the middle-replacement input, positional read returns `de` and the file becomes `abcXYf`. Linux reports raw error 9 for the write attempt on A's read-only handle. WASI reports 76 because its opened handle lacks write permission. Their post-close errors are 9 and 8. The comparison translates these codes only in the observed roles to `write-denied` and `closed`. A contract exposing untranslated numeric errors would still distinguish the profiles. The [verdict](evidence.json) retains the raw differences as a concrete requirement for any future effect adapter.

## Artifact and execution boundaries

| Scope | Local execution path | Actual observation |
| --- | --- | --- |
| Linux x86-64 | GCC 14.2.0 ELF at O0 and O2 on the host | Native process, real POSIX descriptors and host file bytes |
| Linux AArch64 and RV64GC | Clang/LLD 19.1.7 ELF at O0 and O2 with QEMU Linux-user 10.0.13 | Guest instructions and libc ABI, actual interpreter resolution and guest syscall sequence against the existing host kernel |
| Wasm32 | Clang/LLD 19.1.7 modules at O0 and O2 with Node v24.22.3 WASI Preview 1 | Actual wasm execution, forwarded real filesystem imports, observed file bytes and missing-import instantiation refusal |

The [runner](check.py) records ELF and wasm identities, verifies the selected guest machine and exact prior interpreter/startup/libc files and independently checks the resolved guest libc. ELF header and wasm import inspection supply artifact premises for execution. The foreign Linux profiles use emulation without a physical AArch64 or RV64GC board. The Wasm result is scoped to this Node WASI host. The native x86-64 row is direct host execution. The equivalent source is the shared test core, with no inference of maintained LLMLang lowering or general cross-backend soundness.

## Reproduction and next scope

Use the pinned tool archive roots and [previous guest setup](../RT-13-REAL-DESCRIPTOR-LINUX-USER.md#reproduction-and-quality-gate-review) for the Linux lanes and the [existing hosted tools](../RT-13-REAL-DESCRIPTOR-LIFECYCLE.md#reproduction-and-quality-gate-review) for Node and the wasm linker. Both seeded runs independently rebuild and execute the eight cells against fresh files. No timings were sampled. The [chart script](chart.py) turns the audited raw cursor observations into a portable SVG without plotting dependencies.

```sh
study=research/compiler-and-translation/RT-13/POSITIONED-DESCRIPTOR-PORTABILITY-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --gcc "$GCC" --clang "$CLANG19" \
    --clang-libraries "$CLANG_LIBS" --linker "$LLD19" --wasm-ld "$WASM_LD" --node "$NODE" \
    --readelf "$READELF" --qemu-aarch64 "$QEMU_AARCH64" --qemu-riscv64 "$QEMU_RISCV64" \
    --sysroots "$SYSROOTS" > "/tmp/positioned-$seed.json" || exit 1
done
python3 -B "$study/audit.py" /tmp/positioned-37.json --compare /tmp/positioned-91.json
python3 -B "$study/chart.py" /tmp/positioned-37.json /tmp/positioned-cursors.svg
```

The nearest unresolved portability question is how a maintained effect boundary exposes the two different permission diagnostics while preserving this cursor and ownership history. Physical guest execution, concurrent shared positions, underlying alias lifetime and other capability or filesystem semantics remain separate; c2 remains open.

| Quality gate | Scoped review |
| --- | --- |
| Q1 · Traceability | Pass. Preregistered cases, original descriptor inputs, common source and exact build/run provenance are bound. |
| Q2 · Inspectable method | Pass. Independent cursor/file projection, actual WASI forwarding records, and guest syscall samples corroborate the effect observations. |
| Q3 · Claim classification | Pass. Runtime scope, finite oracle, artifact inspection and raw diagnostic disagreement have distinct boundaries. |
| Q4 · Falsifiers | Pass. Both actual mutations and provider-omission controls are refused in their measured profiles. |
| Q5 · Decision boundary | Pass. No compiler, target, or language decision is adopted. |
