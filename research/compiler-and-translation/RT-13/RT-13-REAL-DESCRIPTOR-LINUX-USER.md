# RT-13 real descriptor lifecycle on AArch64 and RV64GC Linux

**Study ID:** `RT13-REAL-DESCRIPTOR-LINUX-USER-01`

**Registry criterion:** [`backend-effect-portability/c2`](../../research-management/registry/stage-6.json)

**Status:** Completed for two new hosted Linux guest ABI replays. The broader target matrix remains open.

**Baseline:** `6855a0a2b6f65a743541d377dd8e5e19d8ca4232`

**Evidence type:** Executable and target matrix audit

**Decision status:** No change to accepted compiler, target, runtime or language policy.

## Problem and hypothesis

The [previous real descriptor study](RT-13-REAL-DESCRIPTOR-LIFECYCLE.md) checked writes, closes, post-operation descriptor liveness and actual resulting file bytes using native x86-64 Linux and a wasm32 WASI reactor. It left AArch64 Linux as the next executable profile. This follow-up asks whether the exact same C source, case inputs and independent Python oracle preserve the previous native raw observations on AArch64. It adds RV64GC as an adjacent lane because the same local cross toolchain, guest libc and emulator are available. An observed difference in result, error number, ordered effects, descriptor liveness or file bytes falsifies the corresponding agreement claim.

## Completion criteria

The [preregistered criteria](REAL-DESCRIPTOR-LINUX-USER-01/criteria.json) fix both guest profiles, optimization intents, repeat count and falsifiers.

| Criterion | Observation | Boundary |
| --- | --- | --- |
| C1 · Exact source and ABI | Both target machines, interpreters and resolved guest libc files matched their declared profile. Both compile the unchanged C source. | ELF inspection and actual loader trace, followed by execution. |
| C2 · Same independent oracle | All 28 observations per replay matched the independent Python oracle and the prior Linux raw records. | Seven cases in four target/optimization cells. |
| C3 · Skipped-close control | All four controls preserve success and file bytes while the selected descriptor remains live through the operation's return. | One deliberate omission per cell. |
| C4 · Independent guest tracing and repeat | The QEMU guest trace confirms the close/probe order independently of C instrumentation. Two scratch replays produce the same four ELF digests and observations. | One x86-64 host, exact tool release and prepared guest libraries. |
| C5 · Audit the target matrix | The audit checks all eleven archived profile identifiers and records one distinguishing remaining test per row. | Adjacent hosted evidence is identified explicitly. |

## Prior art and alternatives

The [cross-Linux FFI fixture](RT-13-FFI-LINUX-TRIPLE-REPLAY-2026-11-25.md) documents the Clang/LLD/glibc startup and QEMU Linux-user route for both foreign architectures. This replay uses that route for an operation with real file effects. The C source and its expected observations come from the newer descriptor study. Reusing the original source pins the workload to the prior native GCC build. The previous Wasm route remains separate evidence for the same contract. A freestanding raw-syscall fixture would exercise a different ABI boundary. A full-system guest or a physical board would additionally test the guest kernel implementation or hardware path.

## Formal model and assumptions

The operation accepts lengths 0–3 for a fixed payload `abc`. A permitted request attempts one write, then attempts one close regardless of the write result. A rejected length performs neither. The return code marks write and close failure separately. A post-operation `fcntl(F_GETFD)` probes the descriptor selected by the case. The independent Python oracle evaluates the seven frozen cases and compares operation status, write count, call order and error, descriptor liveness, and actual file bytes. The inherited oracle distinguishes a bad descriptor from success. The replay also requires exact equality with the raw x86-64 Linux records, including numeric EBADF 9, before making a cross-ABI agreement claim.

```mermaid
flowchart LR
  src["Same pinned C source and cases"] --> arm["Clang / LLD AArch64 ELF"]
  src --> rv["Clang / LLD RV64GC ELF"]
  arm --> aq["AArch64 QEMU Linux user"]
  rv --> rq["RISC-V QEMU Linux user"]
  aq --> fs["Guest libc calls translated to host Linux real files"]
  rq --> fs
  aq --> tr["Independent QEMU guest syscall trace"]
  rq --> tr
  fs --> raw["File bytes and application output"]
  raw --> check["Compare with prior raw Linux records and Python oracle"]
  tr --> cleanup["Compare write / close / probe order"]
```

QEMU executes the guest instructions and forwards guest syscalls to the x86-64 host kernel. Both lanes use real files. ELF inspection and loader tracing precede execution and do not substitute for it.

## Experiments and method

**Fixture:** [Previous native source](REAL-DESCRIPTOR-LIFECYCLE-01/native.c), [previous cases](REAL-DESCRIPTOR-LIFECYCLE-01/criteria.json), [previous oracle](REAL-DESCRIPTOR-LIFECYCLE-01/run.py), and [previous raw observations](REAL-DESCRIPTOR-LIFECYCLE-01/evidence.json). All four files are hash-checked before the runner imports or copies them.

**Tool versions:** Debian Clang and LLD 19.1.7, GNU readelf 2.44, QEMU AArch64 and RISC-V Linux-user 10.0.13, guest glibc 2.41 sysroots, host Linux x86-64 6.18.64 and Python 3.12.14. AArch64 uses `aarch64-linux-gnu` with `-march=armv8-a` and interpreter `/lib/ld-linux-aarch64.so.1`. RV64 uses `riscv64-linux-gnu` with `-march=rv64gc -mabi=lp64d` and interpreter `/lib/ld-linux-riscv64-lp64d.so.1`. Both use O0 and O2.

**Expected output:** Zero exit with one [JSON receipt](REAL-DESCRIPTOR-LINUX-USER-01/evidence.json). The two isolated replays must have identical result ledgers, including binary SHA-256 identities and observed traces.

The [runner](REAL-DESCRIPTOR-LINUX-USER-01/run.py) hashes the guest startup objects, loader and libc. Clang's dependency list identifies the exact headers used in each cell. The executable must have only `libc.so.6` as a dynamic dependency. QEMU with the selected guest root and guest loading trace must resolve that dependency to the hashed guest file. The kernel and emulator do not act as a separate physical target. The guest CPU model uses QEMU's Linux-user default.

## Results and evidence classification

| Guest ABI | Optimization | Ordinary cases per replay | Additional syscall-traced launches per replay | ELF bytes |
| --- | --- | ---: | ---: | ---: |
| AArch64 GNU/Linux | O0 | 7 | 2 | 7,504 |
| AArch64 GNU/Linux | O2 | 7 | 2 | 7,128 |
| RV64GC GNU/Linux | O0 | 7 | 2 | 9,584 |
| RV64GC GNU/Linux | O2 | 7 | 2 | 8,592 |

Each complete replay contains 28 ordinary comparisons and eight additional traced launches. The additional launches recheck one successful case and one control per cell. The two independent scratch directories produce identical receipts. The binary sizes describe exact ELF artifacts and give no speed or general code-size inference.

### Negative results

The read-only case preserves input file bytes and still closes after the failed write. The absent descriptor reports both write and close failure. Invalid lengths preserve liveness and produce no write or close. These cases reproduce the original Linux observations at both optimization intents on both guest ABIs.

The successful trace observes `write → close → fcntl(F_GETFD)`, with a failed probe and EBADF 9. Skipping close preserves the successful return and the bytes `abc`. QEMU instead observes `write → fcntl(F_GETFD) → close`, with a successful probe before the harness finally closes the descriptor. The order distinguishes cleanup during the operation from cleanup after the operation.

## Target matrix audit and limitations

The [eleven-row audit](REAL-DESCRIPTOR-LINUX-USER-01/matrix-audit.json) is checked against the exact [archived profile list](TARGET-SUPPORT-MATRIX-01/matrix.json). The new evidence extends hosted Linux execution to AArch64 and RV64GC. It adds no execution evidence for the matrix's exact raw Linux, two-hart bare-metal atomic, object-only AArch64 atomic or Windows profiles. The original Wasm result uses WASI, which differs from the matrix's JavaScript-only import profile. The prior native Linux descriptor run covers the System V side of the hosted ABI entry, leaving the explicit Microsoft calling-convention witness for this operation open. The Cortex-M3 board requires a real board resource in place of a Linux file descriptor. Runtime-unresolved atomic rows require a selected, linked helper before execution can be evaluated.

The useful next comparison for the existing raw Linux rows is an x86-64/AArch64 freestanding fixture issuing the real raw syscall sequence against the same observable file contract. Broader evidence still needs the exact embedded and atomic feature profiles, a documented JavaScript-host resource lifetime, and a native Windows handle analogue. The current results do not establish physical AArch64 or RISC-V behavior, concurrency, kernel I/O guarantees, late failures on close of a live descriptor, or LLMLang-to-C lowering. The report does not claim complete tool dynamic library closure or make a timing comparison.

## Decision boundary and draft impact

This replay advances [PLAN §6.2](../../../PLAN.md#62-backend-selection-and-cross-backend-validation) and `backend-effect-portability/c2` with two additional executable hosted Linux ABIs and a concrete remaining test per historical profile. The written criterion remains partial across its wider matrix. No backend or runtime policy follows from this bounded agreement.

## Reproduction and quality-gate review

Pass the prepared tools and target roots to the runner without replacing the preceding study files. `SYSROOTS` must contain `aarch64-linux-gnu` and `riscv64-linux-gnu` subdirectories. `CLANG_LIBS` supplies the prepared Clang shared library. The runner executes two fresh builds with a 30-second timeout per subprocess.

```sh
fixture=research/compiler-and-translation/RT-13/REAL-DESCRIPTOR-LINUX-USER-01
python3 -B "$fixture/run.py" --clang "$CLANG19" --clang-libraries "$CLANG_LIBS" \
  --linker "$LLD19" --readelf /usr/bin/readelf --qemu-aarch64 "$QEMU_AARCH64" \
  --qemu-riscv64 "$QEMU_RISCV64" --sysroots "$SYSROOTS" > /tmp/rt13-linux-user.json
cmp "$fixture/evidence.json" /tmp/rt13-linux-user.json
```

Q1–Q5 were self-reviewed for traceability, executable method, claim scope, skipped-close controls and the decision boundary. QEMU tracing independently confirms the call order from application output. Separate researcher review remains pending.
