# RT-33 — ordinary cold/warm construction receipts and measured phases

**Stage 2:** `vcg-08-paired-benchmark/c4` remains **open**. **Baseline:** `104e76523b98b909732251fc27c2b018699ea9fe`. **Evidence:** new ordinary Toolchain measurements on one benign exact construction workload; no checked certificate on this run.

## What the comparison adds

The [initial phase benchmark](../RT-33-VCG-PHASE-BENCHMARK.md) used separate commands and independent Lean replay. [Certificate-phase material](../RT-33-VCG-CERTIFICATE-PHASE.md) timed solver-issued certificates on two point projections. [Composition](../RT-33-VCG-COMPOSITION-PHASE.md) measured compatibility/conflict and structure-composition jobs, not initializer behavior. [State-certificate deadline](../RT-33-VCG-STATE-CERTIFICATE-DEADLINE.md) holds a U64 nonnegative Account initializer's solver response to compare admissions, not latency. [F32 restart](../RT-33-F32-VERIFIER-CATALOG-RESTART.md) studies persisted verifier artifact identity. [POB-028](../../PROOF-OBLIGATION-BENCHMARK/POB028-DETACHED-FRAME-01/REPORT.md) exercises an ordinary functional postcondition `record_result`. This separate workload uses the *ordinary structure-construction* path on an authored U8 shelf-count initializer and its operation-exit upper bound; it measures real application persistence of positive job verdicts between two requests in the same clean catalog.

The [protocol](protocol.json) and [exact new subject](subject.json) were published before observations at [20689066](https://github.com/aivibeflow/LLMLang/commit/206890660434f08938819bf753f8934781521a2d), then the [audit](audit.py) at [acef2579](https://github.com/aivibeflow/LLMLang/commit/acef2579be9eeacb1bac6984d99a5cf9c0f6a420) and [available tool lane](tool-lock.json) at [96ee6362](https://github.com/aivibeflow/LLMLang/commit/96ee636274304af6f5d6bda45b392d256b2c7277). No change to the production source: the freshly built stock binary was reused only after checking the whole `draft` Git tree is identical at the exact current baseline and the [recorded build](../../PROOF-OBLIGATION-BENCHMARK/POB028-DETACHED-FRAME-01/build-inputs.txt). Linux x86-64, CPython 3.12.16, pinned Z3 4.13.3. The existing optional cvc5/Carcara lane was not active. The official cvc5 executable was staged, but pinning Carcara 1.2.0 from authentic source reached an unavailable GNU m4 build dependency; the package lookup did not locate m4. No fake checker or weaker checker settings were used.

## Observations

Six matched pairs, each a fresh ordinary memory catalog followed by a repeat on that same exact selected workspace revision. One first pair was discarded as planned; a separate journal-disabled pair was retained as an instrumentation control but not pooled. CPU affinity was CPU 8, the highest permitted logical CPU, on a shared host. No OS page-cache flush. The independent audit checks the stored exact field-copy source over all 256 U8 values and compares actual cold/warm verification outputs: both structure compatibility and exact constructor roles are VERIFIED, with unchanged semantic output, no unsupported role, and no diagnostic failure. This is not evidence of ordinary native program execution. The [wire control](wire-control.py) checks exact corresponding compatibility/constructor verdicts and both pre-check SMT request prefixes across the measured and control cohorts, with solver options and the fixed timeout retained.

| Observable | Cold median [min, max] | Warm median [min, max] |
| --- | ---: | ---: |
| Full ordinary `verify_workspace` RPC, ms | 125.53 [117.52, 131.79] | 9.52 [7.71, 10.10] |
| Ordinary `workspace obligations` prepare span, ms | 29.91 [28.29, 36.52] | Not emitted; plan reused |
| Separately attributed native encoding | Not instrumented | Not instrumented |
| Z3 check request/reply spans, ms | 16.33 [14.27, 30.48] | Not performed |
| Native certificate checking | Not performed | Not performed |
| Daemon lifetime peak RSS at request exit, KiB | 31,048 [30,564, 31,228] | 31,230 [30,596, 31,488] |

These are observed ranges for six samples per column, not extrapolated performance estimates. The daemon high-water mark includes initialization and prior activity, excludes child solver/checker memory, and is not lane-specific allocation. Z3 spans include pipe/protocol time; separately isolated solver CPU and encoder latency were not measured. The generation prepare span may include stages of planning/encoding preparation and is not pure source generation. The total is independently measured, not reconstructed from potentially nested spans.

The exact stored body is 94 UTF-8 bytes and the compact stored rule row 358 bytes. The cold pre-check SMT request prefixes, including solver options and fixed timeout, occupy 223 bytes for compatibility and 204 for construction; full captured protocol frames occupy 316 and 245 bytes. The construction query requires a bounded U8 variable and tests the negated upper bound. Each cold request starts precisely two live Z3 checks and writes two positive exact job receipts, 511 and 376 bytes. Every warm request shows two verdict hits, two constructor/compatibility values reproduced, and no solver checks or new receipt writes. The ordinary `verification_runs` history-match counters and certificate counters stay zero: this is actual *local state-job verdict receipt* reuse, not replay of a checked artifact from package history. Do not infer a certificate size or time from it.

The kernel raw and monotonic clocks recorded 25.145 and 25.153 ms for the separate 25-ms sleep control. The untimed-journal pair independently gave the same two→zero actual solver transport checks and exact status/receipt counters. [Raw samples](samples.json), [computed phases](summary.json) and [wire comparison](wire-summary.json) preserve measured classifications and units. Both postprocessing passes replay under Python seeds 37 and 91 with identical ledgers.

## Remaining scope and reproducibility

This advances only one stock ordinary workload. Separately instrumenting native encoding and a real checked proof route on matched complete subjects, and broad coverage of applicable VCG families, remain open. Compiler/backend rankings, point-level summaries as full proofs, and timing estimates for absent phases do not follow.

~~~sh
study=research/formal-verification/RT-33/VCG-ORDINARY-CONSTRUCTION-RECEIPT-PHASE-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/audit.py" "$study/samples.json" \
    | cmp "$study/summary.json" - || exit 1
  PYTHONHASHSEED="$seed" python3 -B "$study/wire-control.py" "$study/samples.json" \
    | cmp "$study/wire-summary.json" - || exit 1
done
~~~

For new ordinary samples use the [runner](probe.py) with an exact checkout containing both recorded Git revisions, the pinned server and Z3, a fresh local scratch catalog path, and a new output file. Fresh elapsed and RSS observations vary. This work changed no production source, trust policy or shared registry.
