# RT-13 matched Debug, Release and JIT checked-add modes

**Study ID:** `RT13-MATCHED-BACKEND-MODES-01`

**Registry criteria:** [`backend-mode-alternatives/c2` and `c3`](../../research-management/registry/stage-6.json)

**Status:** Completed for the bounded Debug/Release alternative comparison. Performance coverage extends to JIT on the same host and input, with remaining portability and maintenance work.

**Baseline:** `a2bdd53425e67d6108182174f5cc1df7461d1a8b`

**Evidence type:** Executable and linked debug inspection

**Decision status:** No change to the Rust bootstrap, default build configuration or target policy.

## Problem and hypotheses

[Shared LLVM modes](RT-13-SHARED-LLVM-MODES.md) replayed three generated arithmetic workloads through AOT and ORC, and a separate Cranelift cohort used a different workload size. The [callback origin study](RT-13-DWARF-CALLBACK-SOURCE-ORIGINS-2026-11-24.md) checked LLVM and Rust source locations for two linked callback instructions. This follow-up asks whether separately generated Debug and Release alternatives preserve the same observations as shared LLVM AOT, preserve observable callback origins with their intended debug packaging, and produce a concrete diagnostic for a wrong source or artifact association. It also asks what changes when the same 4,596-input workload is launched through AOT and both prepared JIT engines.

The hypothesis is exact agreement for status, final output slot and ordered callbacks. A control preserving these values except callback order must fail the semantic oracle. A structurally valid debug file that maps both effects to the second source site must fail the source attribution check even if its executable is correct.

## Completion criteria

The [preregistered scope and falsifiers](MATCHED-BACKEND-MODES-01/criteria.json) fix one target, six mode profiles, one corpus, two linked source sites and the independent diagnostics.

| Criterion | Observed result | Boundary |
| --- | --- | --- |
| Debug and Release semantic comparison | Direct LLVM O0/O3, mode-specific GCC C++ Debug and generated Rust Release all match the fixed reference. ORC and Cranelift also match all same workload observations. | Native x86-64 checked signed addition with an ordered callback and output slot. |
| Debug information and diagnostics | Both Debug variants resolve both callback PCs directly. Both Release variants recover the same origins with an CRC-matched detached file and, for Rust, a generated-source line map. Wrong line, debug pair and source controls are distinguished. | Offline linked DWARF resolution, one scoped compiler diagnostic and finite operation admission. |
| Matched process results | 60 timed fresh process launches over two complete replays account for 275,760 checked calls. All exact AOT executable and split-debug digests, ORC input and Cranelift machine bytes agree across independent build roots. | Startup, execution, and output capture. AOT build and debug splitting are separate. |
| Portability and maintenance | The route table records actual compiler and loader dependencies, debug packaging and available diagnostics, and identifies unsupported live debugger or JIT-symbol observation. | One Linux host, one ABI and a prepared JIT driver per engine. No cross-target run or measured package maintenance effort. |

## Prior art and alternatives

[ADR-016](../../../draft/adr/016-compiler-bootstrap.md) establishes Rust as the existing bootstrap. The earlier [JIT conformance study](RT-13-SHARED-JIT-CONFORMANCE-2026-11-25.md) proves the value of checking ordered effects and a retained output slot for the bounded case. Here the shared AOT implementation is the earlier LLVM IR with source locations at the two ordered effects. A separately generated C++ implementation provides the GCC Debug route at `-Og -g`. Generated Rust O3 provides the separate Release route, with its debug file distributed independently of the executable. The two JIT engines use their archived native drivers. A production comparison of real repository-source JIT and alternate Debug providers remains distinct from this finite model.

## Formal model and assumptions

An observation has a status, a 32-bit output word initialized to an exact sentinel, and one or two callback payloads in exact order. The admitted source emits the first operand and checks signed 32-bit addition only when enabled. Overflow returns status 1 without changing the output slot. On success, it emits and stores the result. An independent Python integer interpreter supplies the complete expected list for 500 edge tuples and 4,096 seeded inputs. The reused archive also pins the input and reference hashes.

The source-origin check parses the source fixture for the two callback locations, then identifies each machine instruction by disassembling the actual linked `probe_0` symbol. It verifies DWARF structure and uses each exact program counter to recover a source location. GCC uses emitted `#line` coordinates. The LLVM emitter supplies source positions in IR. Rust emits generated-file positions, which the runner composes with a checked mapping of exact generated-file statements. The Release debug link binds the requested filename and embedded CRC against exact sidecar bytes, and the ledger separately records SHA-256 identities of both the sidecar and the executing ELF.

```mermaid
flowchart LR
  source["One pinned checked-add source"] --> llvm["Shared LLVM Debug and Release"]
  source --> gcc["Separate C++ Debug via GCC"]
  source --> rust["Separate Rust Release"]
  source --> jit["LLVM ORC and Cranelift JIT"]
  llvm --> link["Linked ELF and optional separate debug file"]
  gcc --> link
  rust --> link
  link --> inspect["Resolve exact linked callback PCs"]
  link --> execute["Native process effects and output slot"]
  jit --> execute
  source --> model["Independent case and source-site oracle"]
  model --> inspect
  model --> execute
```

Debug inspection and actual execution are separate checks. The case path applies the same expected status, output and trace to every mode. The source path checks actual linked AOT callback addresses rather than using the textual source offsets as the result.

## Experiments and method

**Fixture:** [Experiment runner](MATCHED-BACKEND-MODES-01/run.py), [fixed C process driver](MATCHED-BACKEND-MODES-01/driver.c), [prior JIT corpus and trace hashes](JIT-SHARED-CONFORMANCE-01/evidence.json), and [prior DWARF helper](DWARF-ORIGINS-01/run.py). The [first](MATCHED-BACKEND-MODES-01/evidence.json) and [second](MATCHED-BACKEND-MODES-01/replay.json) ledgers record exact tool, compiler input, executable and detached debug identities.

**Tool versions:** LLVM 19.1.7, GCC and G++ 14.2.0, Rust 1.85.1 with LLVM 19.1.7, GNU binutils 2.44, Cranelift 0.116.1 from the archived native probe, Python 3.12.14 and host Linux 6.18.64 x86-64. Both runs used logical CPU 4. The ORC and Cranelift executable SHA-256 values are pinned before JIT execution. The separate C++ Debug build disables exceptions and RTTI because this bounded C ABI fixture has no exception behavior.

**Expected output:** Zero exit when each preserving process matches all 4,596 full case observations, both release debug links resolve their actual callback sites, and all controls produce their declared dispositions.

Each replay prepares four AOT artifacts outside fresh-process timing and primes all six launch paths once. Five shuffled batches give one process sample per profile per batch. Every process computes and prints all 4,596 observations. The wall timer includes spawn, input, execution and output collection. ORC reads the same triples from a case file and reports internal JIT preparation separately. The other modes receive the same input stream on stdin. Cranelift also writes CLIF and finalized code during the process. The runner checks exact semantic output after the process timer stops. The graph compares complete process observations, and cannot isolate language or engine throughput from their different drivers and preparation paths.

## Results and evidence classification

Each row summarizes ten process samples over the two independent roots. The timed workload has 4,596 cases per process. AOT ELF and detached DWARF sizes are exact; the JIT driver and its optional metadata are separate artifacts.

| Profile | Fresh process min / median / max, ms | Executable or driver bytes | Detached DWARF bytes |
| --- | ---: | ---: | ---: |
| Shared LLVM Debug O0 | 4.31 / 5.76 / 13.04 | 17,144 | — |
| GCC C++ Debug Og | 4.35 / 5.16 / 14.15 | 20,112 | — |
| Shared LLVM Release O3 | 3.70 / 5.16 / 6.85 | 16,296 | 9,352 |
| Generated Rust Release O3 | 4.02 / 5.05 / 7.19 | 16,336 | 11,816 |
| LLVM ORC O3 | 28.48 / 30.58 / 112.29 | 56,560 | — |
| Cranelift speed | 8.43 / 9.08 / 14.53 | 3,306,872 | — |

![Fresh-process timing range and median for six modes driven by the same checked-add cases.](MATCHED-BACKEND-MODES-01/timing.svg)

The ORC internal materialization timer reports 6.80 / 7.44 / 40.67 ms. The ordinary Cranelift probe records 174 finalized code bytes and 452 bytes of CLIF but does not expose a matched internal materialization timer. Native AOT build/link times from the two preparations range from 46.52 to 71.46 ms across these artifacts. Detached-debug packaging adds 4.39–7.16 ms in the measured Release cases. The prepared JIT executable sizes omit their loader dependencies and describe a different packaging boundary.

| Linked AOT profile | Callback PCs, hexadecimal | Recorded DWARF lines | Recovered origins |
| --- | --- | --- | --- |
| Shared LLVM Debug | `131a`, `134f` | 2, 7 | 2, 7 |
| GCC C++ Debug | `1306`, `1330` | 2, 7 | 2, 7 |
| Shared LLVM Release | `1316`, `1329` | 2, 7 in detached DWARF | 2, 7 |
| Generated Rust Release | `1316`, `1324` | 9, 13 in detached DWARF | 2, 7 |

The [comparison receipt](MATCHED-BACKEND-MODES-01/comparison.json) keeps the stable evidence separate from the observed timing spread. No simulator, debugger UI or source navigation integration is inferred from the DWARF check.

### Negative results and unavailable paths

All six reversed-effect controls yield 3,661 mismatches, confined to ordered payloads. The first witness is `(0, 1, 0)`. Status 0 and slot 1 still agree while `[0, 1]` becomes `[1, 0]`. The alternate C++ Debug mapping with both effects attributed to line 7 passed DWARF structural validation and matched the full execution reference. Its executable `.text` bytes matched the preserving Debug build. The independent source-site checker reported `CallbackOriginMismatch`. A detached Release file from the wrong artifact failed the debuglink CRC check. A C++ callback-name error was actually compiled and reported at checked source line 7. The restricted source parser refuses an unsupported arithmetic operation before any native build.

Neither GDB nor LLDB was present on this runner. The linked AOT artifacts and sidecars are sufficient inputs for a later debugger stepping test. The prepared ORC and Cranelift interfaces execute the model but expose no source-PC debugger registration in these experiments. The [prior JIT reference driver](JIT-SHARED-CONFORMANCE-01/run.py) and this report's command preserve runnable JIT inputs. An earlier ordinary Toolchain replay [refused direct LLVM and JIT request selectors](RT-13-REPOSITORY-LLVM-WORKLOADS.md) for its shipped examples. That interface result is separate from the experimental JIT execution in this study.

## Portability, maintenance and limitations

| Mode family | Actual dependency and maintenance footprint | Remaining discriminator |
| --- | --- | --- |
| Shared LLVM AOT Debug and Release | One checked lowering, LLVM optimizer and object generator, GCC link and optional split-debug packing. Both measured ELF images depend on libc. | Run an actual source debugger using linked origins and check variable lifetimes and stepping under both intents. |
| Separate GCC Debug and Rust Release | Maintain a separate C++ lowering with explicit source coordinates and a Rust lowering with a bound generated-source map and detached DWARF. Both measured ELF images depend on libc. | Re-run after a representative source refactor and record mapping churn and maintenance effort. |
| LLVM ORC and Cranelift JIT | Prepared ORC driver loads LLVM 19.1, libstdc++, libc. The Cranelift driver contains the Cranelift codegen path and declares libgcc, libm, libc and the dynamic loader. Neither probe provides an audited live source-debug registration path. | Use shared input/output and materialization instrumentation and validate actual code registration and the same workload on a second platform. |

The experiment checks one x86-64 ABI on one host through small reproducible prototypes. It does not measure sustained warm throughput, portability to another target, debugger variable fidelity, developer maintenance labor or production configuration cost. Timings include normal host variability, and the outlying ORC measurements remain in the ledger.

## Decision boundary and draft impact

The two Debug and Release alternatives meet the bounded diagnostic and debug-artifact comparison in [PLAN §6.3](../../../PLAN.md#63-llvm-backend) and `backend-mode-alternatives/c2`. The same-corpus process comparison advances `c3`. Exact cross-target, matched materialization instrumentation, and measured maintenance remain open. No production backend or shipping Debug/Release configuration is selected.

## Reproduction and quality-gate review

Pass the previously prepared ORC and Cranelift binaries. The runner rejects a different binary digest. Use an allowed logical CPU and the same LLVM and binutils tools. The chart script compares exact artifact and semantic identities independently of durations and can reproduce the archived chart.

```sh
fixture=research/compiler-and-translation/RT-13/MATCHED-BACKEND-MODES-01
for ledger in evidence replay; do
  taskset -c 4 python3 -B "$fixture/run.py" --cc /usr/bin/gcc --cxx /usr/bin/g++ \
    --rustc "$RUSTC_1851" --opt "$LLVM19_BIN/opt" --llc "$LLVM19_BIN/llc" \
    --objcopy /usr/bin/objcopy --objdump "$LLVM19_BIN/llvm-objdump" \
    --dwarfdump "$LLVM19_BIN/llvm-dwarfdump" --addr2line "$LLVM19_BIN/llvm-addr2line" \
    --readelf /usr/bin/readelf --orc "$ORC_PROBE" --cranelift "$CRANELIFT_PROBE" \
    > "/tmp/rt13-modes-$ledger.json"
done
python3 -B "$fixture/compare.py" /tmp/rt13-modes-evidence.json /tmp/rt13-modes-replay.json
python3 -B "$fixture/compare.py" --chart > /tmp/rt13-modes.svg
```

The first comparison summarizes fresh receipts and the final command redraws the archived chart. Q1–Q5 were self-reviewed for exact provenance, method, claim scope, negative controls and decision limits. Semantic checks use an independent source evaluator. Source-location checking derives callback locations from the original fixture and reads actual linked disassembly and DWARF. Independent researcher review remains pending.
