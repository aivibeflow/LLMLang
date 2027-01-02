# RT-00 — Claim audit of five unflagged compiler reports

**Registry study:** `corpus-claim-evidence`, criteria c3 and c4.
**Scope:** All five RT-13 reports added between 24ba4ca6322aafd5c279ce49121eb0be12edcd33 and 3794e115ab7bd27d3b887c9633e86ebd3e6139c8.
**Decision status:** No new policy or compiler selection.

The [previous implementation census](RT-00-RECENT-IMPLEMENTATION-CLAIM-CENSUS.md) established that a report can pass structural inspection while its material claims still need review. The new cohort tests that issue on compiler, debug and resource-lifetime evidence. The exact structural checker produces zero warnings for each original report. Their conclusions still need 29 claim groups, with different falsifiers for execution, source evidence and policy.

## Evidence and decision boundaries

A claim group combines findings with an identical observation and decision scope. The status, bytes and close order of one file lifecycle share an independent state oracle. Debugger availability has a separate evidence scope. The [claim ledger](RT13-UNFLAGGED-CLAIMS-01/claims.json) identifies each group through exact original wording and records the check, class, limits, falsifier and affected decision. The [receipt](RT13-UNFLAGGED-CLAIMS-01/evidence.json) resolves original source lines and registry statuses and records independent observations.

```mermaid
flowchart LR
    D[Exact Git delta] --> R[Five reports with zero structural warnings]
    R --> C[29 material claim groups]
    C --> E[Exact archived inputs and receipts]
    E --> A[Independent arithmetic and descriptor state oracles]
    E --> H[Fresh native Linux lifecycle replay]
    E --> S[Producer or source inspection where raw records end]
    A --> V[Scoped evidence and decision status]
    H --> V
    S --> V
```

The audit uses structural warnings to describe the cohort. It checks the claims with exact stored inputs, independently constructed oracles and one fresh executable route. It identifies producer assertions where only a merged ledger or input pin survives.

| Original report | Claims | Independent audit result |
| --- | ---: | --- |
| [Matched backend modes](../../compiler-and-translation/RT-13/RT-13-MATCHED-BACKEND-MODES.md) | 7 | Regenerated 4,596 vectors and their full checked-add output hash. All 60 archived process trace hashes match the independent expectation for 275,760 checked calls. Counting distinct reversed payload sequences yields 3,661 changes and first witness (0, 1, 0). Two ledgers agree on exact artifact and recorded callback identities. |
| [Linux and WASI descriptor lifecycle](../../compiler-and-translation/RT-13/RT-13-REAL-DESCRIPTOR-LIFECYCLE.md) | 6 | Rebuilt the expected result, byte stream and liveness from access and length for 28 archived cases. Verified four skipped-close controls and two missing-import records. Independently compiled the archived C in two modes and reproduced seven normal cases and one omitted close per mode on the current Linux host. |
| [AArch64 and RV64GC Linux-user lifecycle](../../compiler-and-translation/RT-13/RT-13-REAL-DESCRIPTOR-LINUX-USER.md) | 5 | Reconciled the 28 ordinary observations and eight extra trace projections with the equivalent Linux state. In every profile the skipped close moves the probe before harness cleanup. Matched all eleven profile IDs against the exact matrix. The archived execution used QEMU guest ABIs and one host kernel. |
| [Raw Linux descriptor lifecycle](../../compiler-and-translation/RT-13/RT-13-REAL-DESCRIPTOR-RAW-LINUX.md) | 5 | Translated the signed syscall results for 28 ordinary cases and matched the earlier Linux records. Twelve tracer projections distinguish ordinary close, delayed harness close and invalid input. The receipt records the wrong-machine link refusal. The AArch64 execution used QEMU. |
| [Repository LLVM workloads](../../compiler-and-translation/RT-13/RT-13-REPOSITORY-LLVM-WORKLOADS.md) | 6 | Independently rehashed 298 Git blobs, checked all 102 archived process triples and regenerated the two 1,234-vector oracle files. A separate count reconciles 118,464 aggregate field comparisons, with eight checked observations per vector per direct AOT artifact. The four ordinary MCP selector refusals match the request schema and exact selected snapshots. |

### What the raw evidence can establish

The timed matched-mode results cover 10 launches per profile and include spawning, process input, execution and captured output. The recomputed medians range from 5.05 ms for the generated Rust process to 30.58 ms for the ORC process. ORC's separate internal materialization samples yield 6.80 / 7.44 / 40.67 ms minimum, median and maximum. Cranelift's receipt contains no comparable timer. The original report archives the measurements and chart. This audit adds no fresh timing.

The direct AOT workload stores an aggregate checked count, exact fixture inputs and model hashes. These permit independent reconstruction of the expected file and verification of the denominator. Per-call native arithmetic observations are unavailable for direct comparison. For Debug/Release the records preserve exact sidecar digests and callback origins. The wrong GCC origin's equivalent machine text and raw Linux roots' equality remain producer assertions in the pinned source. The saved MCP refusals establish a request-schema boundary. The original runner additionally checks that the compiler trace and output directory stayed empty before logging those refusals.

In all three archived descriptor cohorts the skipped-close control preserves successful status and output bytes, while the live probe distinguishes it from an ordinary close. A regular-file descriptor, one host kernel and the declared guest adapters delimit the results. Concurrent descriptor reuse, late close failure and physical target equivalence remain open.

## Decision and reproducibility

The audit supports the observed native and emulated cases within [PLAN §6.2](../../../PLAN.md#62-backend-selection-and-cross-backend-validation). The exact [Stage 6 registry](../registry/stage-6.json) records bounded workload coverage and model backend modes as met. Wider target-matrix resource testing and matched mode performance, portability and maintenance remain open. The [Stage 0 corpus criteria](../registry/stage-0.json) remain open beyond this five-report delta.

The [preregistration](RT13-UNFLAGGED-CLAIMS-01/preregister.json) fixes the exact roster and falsifiers. Use Git, CPython 3.12.14 and a Linux x86-64 host C compiler. The archived inputs are retrieved from Git objects. The only fresh artifact is a small native C executable, built at O0 and O2 and used with fresh temporary files. The remaining checks run independent calculations or inspect exact earlier records. The replay works without prepared JIT drivers or guest toolchains.

```sh
study=research/research-management/RT-00/RT13-UNFLAGGED-CLAIMS-01
PYTHONHASHSEED=37 python3 -B "$study/check.py" > /tmp/llmlang-rt13-unflagged.json
cmp "$study/evidence.json" /tmp/llmlang-rt13-unflagged.json
```
