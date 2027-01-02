# RT-13 repository workloads and generated LLVM boundaries

**Study ID:** `RT13-REPOSITORY-LLVM-WORKLOADS-01`
**Registry anchor:** [`llvm-workload-coverage`, criterion `c3`](../../research-management/registry/stage-6.json)
**Status:** Completed for the measured Linux x86-64 cohort
**Evidence type:** Executable and source inspection
**Baseline:** `392073a00dc38b816ed86e3ba59c2dc0d38447de`
**Toolchain server build source:** `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`
**Decision status:** No change to compiler, verification policy, or backend selection

## Problem and hypotheses

The [shared LLVM modes study](RT-13-SHARED-LLVM-MODES.md) covers generated scalar boundaries in ahead-of-time compilation (AOT) and LLVM ORC just-in-time compilation (JIT). Those fixtures do not exercise repository package import, dependency resolution, native entry points, or process I/O. This study tests whether the existing Linux Toolchain build can run two shipped workloads and retain the same independently expected observations at two optimization intents. It also replays generated arithmetic boundaries under the same intents on the same host and checks whether the Toolchain exposes direct LLVM or JIT for the shipped inputs.

The small freestanding [hello program](../../../examples/0001-hello-world.md) covers native entry and stdout. The hosted [calculator](../../../examples/0003-calculator.md) covers stdin, parsing, arithmetic, checked failures, formatting, and process exit. The generated signed addition and division cohorts exercise overflow, division by zero, and an ordered effect that the process examples do not expose directly. A change in any case's stdout, stderr, exit status, output slot, error status or trace would falsify the corresponding preservation claim. [Preregistered criteria and falsifiers](REPOSITORY-LLVM-WORKLOADS-01/criteria.json).

## Completion criteria and evidence

| Criterion | Observed result | Boundary |
| --- | --- | --- |
| C1 · Pin the repository programs | Recomputed Git blob identities for 298 files, including six packages and two task specifications, before and after the run. All six imported snapshots matched their shipped manifests. | Exact package bytes and selected snapshot only. |
| C2 · Independently check outcomes | 102 shipped process outcomes and 118,464 generated oracle comparisons matched across O0 and O3. | Two actual packages, 17 process cases, two generated families with 1,234 inputs each. |
| C3 · Repeated builds and process execution | Three independent compiler invocations per workload and optimization intent. Recorded durations, source and artifact identities, and native/debug sizes. | One shared host and separate phase definitions. |
| C4 · Probe unavailable paths | Four normal API requests rejected the direct backend and JIT selectors before compiler invocation. | Current Toolchain interface. Previous ORC observations apply to generated inputs only. |

[Raw results, package identities, and request/response receipts](REPOSITORY-LLVM-WORKLOADS-01/evidence.json).

## Prior art and alternatives

[ADR-016](../../../draft/adr/016-compiler-bootstrap.md) establishes Rust generation as the bootstrap. Keeping it in this cohort exercises the real package path while allowing LLVM-backed optimization on actual examples. Exporting the examples as handwritten LLVM IR would test a separate implementation and would lose the source correspondence. The [direct backend preservation prototype](../PROTOTYPES/LLVM-PRESERVATION-01/integer_fixture.py) makes the generated scope explicit and owns the input and value/slot/trace oracle. The earlier shared-modes study runs three generated families through AOT and ORC. This replay selects addition and division because the calculator has matching operation classes. Their integer widths, effects, and inputs differ from the calculator. Shifts and ORC remain in the earlier archive.

## Formal model and assumptions

An observation for a shipped case is the triple `(exit code, stdout bytes, stderr bytes)` produced by the returned ELF executable. The oracle implements the task rules with Python's arbitrary-precision integers and bounds the parsed operands and mathematical result to `[-2^63, 2^63 - 1]`. Division is computed from the absolute quotient and a sign correction, so it truncates toward zero. The oracle treats the first LF as the record boundary and recognizes only ASCII space, tab and CR as token separators. Program failure diagnostics and exit 1 come from the shipped calculator contract. The two hello cases require exact bytes even with unrelated arguments and stdin.

The direct oracle generates expected status, output-slot value and ordered effect events from the retained source interpreter. Its 1,234 distinct input pairs and enable-flag combinations per family include boundaries plus seeded inputs. Eight passes of the C driver per artifact check the same vector population. The total comparison count includes the repeats.

## Experiments and method

```mermaid
flowchart LR
  SPG["Pinned shipped SPG packages and dependencies"] --> API["MCP import_package and build_package"]
  API --> RS["Generated Rust and pinned rustc LLVM"]
  RS --> ELFA["x86-64 executable and split debug"]
  ELFA --> ABA["Exit, stdout and stderr"]
  SPEC["Task text and independent integer/parser oracle"] --> ABA
  CASES["Pinned process cases"] --> ABA
  GEN["Prior checked_sadd and checked_sdiv source slices"] --> IR["Exact previous LLVM IR hashes"]
  IR --> AOT["LLVM opt, llc and GCC link"]
  AOT --> ELFB["x86-64 executable with C driver"]
  GEN --> ORACLE["Prior interpreter and exact reference vectors"]
  ELFB --> ABB["Status, output slot and ordered effect trace"]
  ORACLE --> ABB
  API --> REJECT["Direct backend and JIT selector refusals"]
```

The upper lane checks the Toolchain package-to-process path. The lower lane checks a model-defined direct LLVM path. Both use Linux x86-64 and O0/O3 optimization intent. Each lane retains its own compiler and observation boundaries.

**Fixture:** [Process case population](REPOSITORY-LLVM-WORKLOADS-01/process-cases.json), actual package paths and blob rosters in the ledger, and the earlier [generated route](SHARED-LLVM-MODES-01/run.py) and [C driver](SHARED-LLVM-MODES-01/check.c). Reproduced IR and oracle vector SHA-256 digests matched both historical records exactly.

**Tool versions:** Rust 1.85.1 (LLVM 19.1.7), Debian LLVM 19.1.7, GCC 14.2.0, Python 3.12.14, glibc 2.41 and Linux 6.18.64. Host LLVM reported `icelake-server`, and the process affinity allowed logical CPUs 0–4. Generated code explicitly targeted `x86-64`. The server binary SHA-256 is `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`. Between the build source and package baseline, `git diff --name-only` finds no changes to the server implementation, only its README under `draft/build/server`.

**Build settings:** The normal MCP response remained `unchecked` for both import and build. The [pass-through trace](REPOSITORY-LLVM-WORKLOADS-01/rustc_trace.py) captured one package Rust input per build. Normal optimization used rustc's default O0 or explicit `-C opt-level=3` with `overflow-checks=yes`, `target-cpu=x86-64`, and `debuginfo=2` at both levels. Hello selected freestanding and calculator selected hosted. The direct route used `opt -passes=verify,default<O0>,verify` or its O3 equivalent, and `llc -mtriple=x86_64-unknown-linux-gnu -mcpu=x86-64 -O=0` or `-O=3`, with PIC object output. GCC built the C driver once using `-O2 -std=c17` and linked the direct AOT artifacts. The historical experiment used Clang as C compiler and link driver.

**Pairing and boundaries:** A deterministic order seeded with `6903` shuffles the four workload/intent cells per route and trial. The direct vector seed is `134`. Source checks, import, API probes, and C driver setup precede their corresponding timed loop. Toolchain build duration covers the MCP request, including Rust generation, compilation, linking and debug splitting. Direct build duration covers opt, llc and native link. Each process measurement includes launch through exit. The shipped row sums 2 or 15 process calls per build. Each direct row uses one C-driver process for all 9,872 comparisons. Timers report monotonic wall nanoseconds. Each spawned tool call is bounded at 45 seconds, and each shipped executable at 30 seconds, separately from the normal MCP timeout.

**Expected output:** The runner exits zero and emits one JSON document if source checks, all oracle comparisons, build dispositions, and both selector refusal classes hold.

## Results and evidence classification

Each cell contains three trials. Times are minimum / median / maximum in milliseconds. The byte columns give exact executable and optional split debug sizes, which were stable within each cell.

| Workload | Intent | Build wall ms | Process wall ms | Executable bytes | Debug bytes |
| --- | --- | ---: | ---: | ---: | ---: |
| Hello, Toolchain | O0 | 1555.763 / 1669.459 / 1799.038 | 0.964 / 1.039 / 1.325 | 17,560 | 598,712 |
| Hello, Toolchain | O3 | 1530.932 / 1584.399 / 1927.843 | 0.884 / 1.010 / 1.173 | 13,232 | 589,328 |
| Calculator, Toolchain | O0 | 2241.189 / 2300.943 / 2344.617 | 22.406 / 24.584 / 35.216 | 387,872 | 3,800,576 |
| Calculator, Toolchain | O3 | 2662.300 / 2768.947 / 4321.986 | 26.989 / 31.016 / 39.031 | 363,304 | 3,763,672 |
| Checked addition, direct AOT | O0 | 68.103 / 72.418 / 84.595 | 2.123 / 2.323 / 2.325 | 16,576 | — |
| Checked addition, direct AOT | O3 | 76.012 / 78.295 / 86.870 | 1.823 / 1.998 / 2.256 | 16,576 | — |
| Checked division, direct AOT | O0 | 70.213 / 71.053 / 94.856 | 1.854 / 2.413 / 2.444 | 16,576 | — |
| Checked division, direct AOT | O3 | 77.338 / 83.417 / 157.809 | 2.035 / 2.360 / 2.936 | 16,576 | — |

![Minimum, median and maximum build and process wall times for the four workload shapes at both optimization levels.](REPOSITORY-LLVM-WORKLOADS-01/timing.svg)

The four panels use separate time scales. The table provides all endpoints and shows that the process batch definitions differ.

| Claim | Evidence class | Result and falsifier |
| --- | --- | --- |
| RT13-RW-01 | Experimental result | All 12 analyzed Toolchain builds emitted Linux x86-64 ELF executables and debug companions. In 102 process observations, the independent oracle agreed on exact status and bytes. A single different observed triple falsifies agreement for that artifact and case. |
| RT13-RW-02 | Experimental result | All 12 direct AOT artifacts matched the exact earlier model, output-slot and trace oracles. A changed vector or IR identity, or a driver mismatch, defeats this comparison. |
| RT13-RW-03 | Experimental result | Both ordinary workloads had smaller executables at O3. Their three raw executable and debug SHA-256 values per cell were all distinct despite stable generated Rust per workload and stable sizes per cell. The direct AOT artifacts had identical per-cell hashes. The study records identity and does not diagnose the source of Rust artifact variation. |
| RT13-RW-04 | Observation | The advertised build schema and both attempted selectors for both packages show that this Toolchain build has no direct LLVM/ORC selector through `build_package`. A supported schema selector and completed direct build on these snapshots would reverse this result. |

### Negative results and unavailable paths

The calculator cases included zero divisor, overflows in all four operators, an out-of-range operand and an extra token. They checked distinct diagnostics and empty stdout on status 1. Both `backend: "llvm"` and `mode: "jit"` returned `InvalidArguments` for both snapshots, with no compiler invocation or artifact. The refusal concerns the request schema. It gives no direct LLVM translation verdict for those LLMLang packages.

An initial run completed the ordinary builds but could not import a transitive reference module absent from the sparse checkout. A rerun with the unchanged module materialized completed both routes. The archived ledger only includes the complete run. The earlier LLVM ORC matrix remains available for its exact generated fixtures.

## Limitations and threats to validity

This study bounds compatibility to this host, two shipped package snapshots, their pinned dependencies, and fixed process and model cases. It does not establish compiler or optimizer soundness. The actual and generated cohorts use different source languages at the lowering boundary, data widths and measurements. They support no equivalent-workload speed ratio. The 3 trials per cell expose spread but are too few to infer timing distributions or resolve the effects of concurrent host load and first-build cache state. Tool and artifact digests identify the measured files. Dynamic library closure, all codegen environment details, runtime syscall traces, instruction selection equivalence, and byte reproducibility of the Rust artifacts remain unmeasured.

## Decision boundary and draft impact

This report supplies the actual repository-workload evidence requested by `llvm-workload-coverage/c3` alongside measured generated boundaries, with unsupported selectors preserved in the ledger. Criterion c3 asks for a combined workload set, repeat runs and unsupported-path reporting. This cohort meets that wording at the common target and paired optimization intents. The separate same-program comparison through both compiler lanes remains open. Maintain claim scope at the two observed lanes. Keep the production backend decision and the separate Debug/Release/JIT alternatives study open. An API-supported direct lowering of one of these exact snapshots, checked against the same process oracle and generated artifact identities, would add a case for a matched same-program comparison. No proposal changes executable semantics, accepted verification architecture, or the bootstrap route.

## Reproduction and quality-gate review

From the repository root, pass the prior prepared server and tools to the experiment. Use an original checkout matching the pinned example and dependency file sets for `--repo-sources`. The runner verifies the exact server digest and historical oracle identities.

```sh
exp=research/compiler-and-translation/RT-13/REPOSITORY-LLVM-WORKLOADS-01
python3 -B "$exp/run.py" --repo-sources "$PWD" --server "$LLMLANG_SERVER" \
  --rustc "$RUSTC_1851" --cc /usr/bin/gcc --opt "$LLVM19_BIN/opt" \
  --llc "$LLVM19_BIN/llc" > /tmp/rt13-repository-llvm.json
python3 -B "$exp/chart.py" "$exp/evidence.json" > /tmp/rt13-repository-llvm.svg
cmp "$exp/timing.svg" /tmp/rt13-repository-llvm.svg
```

The source oracle reads pinned package bytes, while the independent process oracle derives expected output from task requirements and mathematical integer operations. The direct reference derives expected outcomes from the prior interpreter and checks identity against its retained ledger before execution. Q1 traceability, Q2 method, Q3 claim classes, Q4 negative controls, and Q5 decision boundary were self-reviewed against the [quality protocol](../../research-management/QUALITY-REVIEW-PROTOCOL.md). Review by a separate researcher remains pending.
