# RT-13 real descriptor lifecycle across native Linux and WASI

**Study ID:** `RT13-REAL-DESCRIPTOR-LIFECYCLE-01`

**Registry criterion:** [`backend-effect-portability/c2`](../../research-management/registry/stage-6.json)

**Status:** Completed for the real file cohort on two executable backend profiles. The broader target matrix remains open.

**Baseline:** `e21fd5b8690515908a767a659b11231f942bf879`

**Evidence type:** Executable

**Decision status:** No change to accepted semantics, target policy or production compiler.

## Problem and hypotheses

The [ordered rollback fixture](RT-13-ORDERED-ROLLBACK-CROSS-BACKEND-2026-11-25.md) exercises eight hosted configurations with an input-modeled resource. It can distinguish omitted release and rollback effects, while external provider failures and target-specific resource behavior require separate execution evidence. This study asks whether real Linux and WASI descriptor providers support the same scoped write and cleanup observations. The hypothesis is that both backend lanes agree after translating their ABI-specific bad-descriptor status, with matching file bytes and descriptor liveness. A correct result and file with a missing close must still fail the full trace check.

## Completion criteria

The [preregistered criteria](REAL-DESCRIPTOR-LIFECYCLE-01/criteria.json) fix the target lanes, optimization intents, cases and falsifiers.

| Criterion | Observed result | Scope |
| --- | --- | --- |
| C1 · Execute on both target providers | Four real artifacts, with seven cases per artifact. Native calls glibc for Linux descriptors and Wasm calls Node's WASI Preview 1 implementation over real files. | Exact GCC and LLVM artifacts, one kernel, one Node/WASI runtime. |
| C2 · Check complete effects and rejections | All 28 outcomes match the independent oracle for call order, status, count, file bytes and descriptor liveness. | Seven inputs and one selected descriptor per process. |
| C3 · Reject deliberate omissions | Four skipped-close controls preserve status and output bytes but leave the descriptor live. Two missing-import controls refuse instantiation before effects. | Two omission mechanisms and one observation oracle. |

## Prior art and alternatives

The earlier [WASI reactor study](RT-13-WASI-REACTOR-WRITE-2026-11-25.md) checks ordered I/O vectors, short progress, missing imports and initialization in direct and LLVM Wasm lanes. The [target support evidence matrix](RT-13-TARGET-SUPPORT-EVIDENCE-MATRIX-2026-11-25.md) also records raw syscall, embedded, atomic and hosted ABI families. The new experiment adds one actual resource lifecycle spanning native libc and WASI. It starts from the same explicit contract implemented independently in C and LLVM IR. A single language frontend emitting both targets would reduce manual correspondence work but would exercise a different compiler boundary. The two executables verify bounded observational agreement between candidate backend profiles. LLMLang source lowering is outside this experiment.

## Formal model and assumptions

The operation borrows a descriptor for argument validation. Lengths outside 0–3 return status 4 and transfer no cleanup responsibility. An admitted call attempts one write from the fixed prefix of ASCII `abc`, including a zero-length write. It then attempts close even if write failed. Bit 0 marks a write error or incomplete transfer. Bit 1 marks a close error. The oracle probes liveness after the operation, with Linux `fcntl(F_GETFD)` and WASI `fd_fdstat_get`. The probe runs outside the operation and records whether the selected entry remains available. An absent descriptor has no ownership to release. The host cleans up any remaining descriptor separately after recording the case.

File observations are taken independently by the Python harness. It seeds an empty writable file or a read-only opening of a file with bytes `sealed`, then reads the bytes after the child exits. The observable lifecycle is the selected Linux or WASI descriptor table entry. Closure of a WASI descriptor entry does not establish that every underlying host alias was also closed.

```mermaid
flowchart LR
  cases["Same frozen descriptor inputs"] --> native["GCC x86-64 ELF via libc"]
  cases --> wasm["LLVM wasm32 module via Node WASI"]
  native --> linux["Linux write and close"]
  wasm --> forwarded["Logged WASI imports forwarded to Node"]
  forwarded --> host["Real host file"]
  linux --> host
  native --> post1["Native descriptor liveness probe"]
  wasm --> post2["WASI descriptor liveness probe"]
  host --> observed["Compare trace, result and file bytes"]
  post1 --> observed
  post2 --> observed
  cases --> model["Independent Python rules"]
  model --> observed
```

Both paths use actual host file effects. The oracle independently compares return status, bytes and descriptor visibility. Node forwards each imported call to its actual WASI implementation while recording the arguments' observable outcome.

## Experiments and method

**Fixture:** [C source](REAL-DESCRIPTOR-LIFECYCLE-01/native.c), [LLVM IR](REAL-DESCRIPTOR-LIFECYCLE-01/wasm.ll), [WASI host](REAL-DESCRIPTOR-LIFECYCLE-01/wasi.mjs), and [runner](REAL-DESCRIPTOR-LIFECYCLE-01/run.py). Exact source, tool and artifact digests are in the [raw ledger](REAL-DESCRIPTOR-LIFECYCLE-01/evidence.json).

**Tool versions:** GCC 14.2.0, Debian LLVM and LLD 19.1.7, Node v24.22.3, Python 3.12.14, glibc 2.41 and Linux x86-64 kernel 6.18.64.

**Expected output:** Zero exit and a JSON ledger of 28 passing comparisons, four observable skipped-close controls, and two missing-import refusals. Any unknown error is distinct from the scoped expected outcomes.

Native GCC compiles the C17 source at O0 or O2 and produces Linux x86-64 ELF. LLVM verifies and optimizes the IR with `opt -passes=verify,default<O0>,verify` or the corresponding O2 pipeline. LLVM `llc` at matching level emits a wasm32 object, and LLD links a reactor module with exports for initialization, the operation and its liveness probe. The optimization pairing identifies target-local compiler intents. No runtime or compiler performance comparison is claimed.

The runner separates artifact checks from execution. It checks ELF class, endianness and x86-64 machine identifier, or the Wasm header, then executes each case. The Node harness checks the module's three imports and the exact import namespace before instantiation. Linux returns numeric EBADF 9. WASI returns numeric EBADF 8. The independent comparison maps only these errors and success to shared event vocabulary and retains the original codes. There is no simulated write or close provider.

## Results and evidence classification

Each case runs four times, once for each backend and optimization pair. The table shows the common normalized observation. An invalid length produces only the post-operation probe. It performs no write or close.

| Input | Write | Close | Probe | Status | File after operation |
| --- | --- | --- | --- | ---: | --- |
| Writable, request 3 | 3 bytes | OK | Closed | 0 | `abc` |
| Writable, request 1 | 1 byte | OK | Closed | 0 | `a` |
| Writable, request 0 | 0 bytes | OK | Closed | 0 | Empty |
| Read-only, request 3 | Bad descriptor | OK | Closed | 1 | `sealed` |
| Absent, request 3 | Bad descriptor | Bad descriptor | Absent | 3 | Empty |
| Writable, request 4 | No call | No call | Live | 4 | Empty |
| Read-only, request −1 | No call | No call | Live | 4 | `sealed` |

Native executables were 16,488 bytes at both optimization levels. Wasm modules were 693 bytes at O0 and 568 bytes at O2. These are artifact observations. Native executables and Wasm reactors rely on different runtimes and the sizes describe different deployment boundaries. Two serial replays with separate temporary build and file paths reproduced the full ledger byte-for-byte. The categorical table preserves the paired cases and exact outcomes more directly than a chart.

### Negative results

The skipped-close toggle leaves the actual descriptor table entry live after a successful three-byte write. Every skipped-close run preserves result 0 and file bytes `abc`. A checker that observes only those values would miss the resource leak within the operation. Partial and failed operations leave their consequences explicit. In particular, the read-only write still reaches real close before the probe, and the absent descriptor produces both error bits. Removing the Wasm close import from the host configuration causes `WebAssembly.LinkError` at both levels. No descriptor call occurs and the file stays empty.

## Limitations and remaining reproduction

The fixture covers regular files and the close of one selected descriptor. It exercises close failure for a missing descriptor. A late I/O failure reported while closing a live resource, true short progress, concurrent descriptor reuse, provider interruption, rollback restoration of partially written content, and other resource types are unmeasured. It compares Linux x86-64 and wasm32-WASI on one physical host, with no bare-metal, AArch64, RISC-V, Windows, alternate WASI runtime, or browser execution. It establishes neither compiler soundness nor source-to-backend equivalence for arbitrary LLMLang.

The next reproducible step for the wider matrix is to replay these seven cases in real AArch64 Linux, using the same native C fixture and independent oracle with separately pinned cross toolchain and execution environment. An emulated AArch64 observation should be identified separately from a physical one. The use of real Linux and WASI descriptors advances `backend-effect-portability/c2`, with that criterion remaining partial across the broader target matrix.

## Decision boundary and draft impact

The matching observations support use of this lifecycle as an executable discriminating case for backend research. The close-omission control establishes why file bytes and result alone are insufficient. This report adds no production target, backend or LLMLang ownership rule. The broader [PLAN §6.2](../../../PLAN.md#62-backend-selection-and-cross-backend-validation) requires extended resource cases across the target matrix.

## Reproduction and quality-gate review

```sh
fixture=research/compiler-and-translation/RT-13/REAL-DESCRIPTOR-LIFECYCLE-01
python3 -B "$fixture/run.py" --gcc /usr/bin/gcc --opt "$LLVM19_BIN/opt" \
  --llc "$LLVM19_BIN/llc" --wasm-ld "$LLVM19_BIN/wasm-ld" --node "$NODE24" \
  > /tmp/rt13-real-descriptor.json
cmp "$fixture/evidence.json" /tmp/rt13-real-descriptor.json
```

The same exact tool binaries and host version fields are needed for ledger equality. Each command has a 30-second limit. The runner computes expected behavior in Python without using an emitted artifact. Q1 traceability, Q2 method, Q3 claim scope, Q4 falsifiers and Q5 decision boundary were self-reviewed. Separate researcher review remains pending.
