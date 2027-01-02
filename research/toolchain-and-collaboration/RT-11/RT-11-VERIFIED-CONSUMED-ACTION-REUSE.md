# RT-11 — Exact local reuse after an ordinary consumed-contract check

**Study** `compiler-invalidation`, criterion `c2`. **LLMLang baseline** `173e7ecd67c28ca9717d7d94750e199bdf6d7bc9`. **Disposition** Bounded local research cache comparison. Ordinary Toolchain compiler reuse remains unimplemented in this route.

[PLAN §3.2](../../../PLAN.md#32-incremental-analysis-and-invalidation) asks whether reuse after a consumed dependency edit preserves the clean artifact and which actions invalidate. The [ordinary C build replay](RT-11-CONSUMED-CONTRACT-SHARED-LIBRARY.md) already established byte-identical complete outputs while the ordinary route recompiled every request. The [earlier local reuse experiment](RT-11-NATIVE-PACKAGE-REUSE.md) shipped a greeting through a whole-package research adapter. The new discriminator combines the exact consumed-premise edit, an unchanged full build result, current ordinary verification on every request and a two-file output inventory. [Preregistered scope](VERIFIED-CONSUMED-ACTION-REUSE-01/scope.md)

## Exact verified subject and complete result

The provider returns 41 under the same exact implementation and provided Contract. The consumer's call changes its required interval from [40, 41] to [41, 42]. The caller's own result guarantee remains [40, 42]. The changed consumer is published by the ordinary Toolchain after verification. A separately authored [40, 43] premise stays UNKNOWN and ordinary publication refuses it. No unaccepted candidate reaches the reuse comparison.

Both the fresh build and candidate path import the exact accepted consumer and dependency packages. Immediately before obtaining an artifact, the runner opens that exact workspace and requires normal `verify_workspace` success with the exact call edge and model query. The local action record names the consumer snapshot, dependency snapshot and version, caller, callee, required Contract, verified query, tool identities and build settings. It retains both result roles and exact digests from a normal compiler invocation. The one-entry research cache returns the complete pair only on this exact match with intact bytes. No artifact is published by the research cache. On a miss it runs ordinary `build_package`. The existing verification and build routes are unmodified. An independent C observer checks each returned artifact outside the measured request.

~~~mermaid
flowchart LR
    A["Exact accepted consumer and dependency snapshots"] --> V["Current ordinary verification of call and query"]
    V --> K["Bind exact action key and delivered roles"]
    K --> H["Exact action and both files: research cache handoff"]
    K --> M["Changed required premise or absent file: ordinary build"]
    H --> O["Compare complete ELF and header against independent clean build"]
    M --> O
    O --> C["Fresh C observer returns 41"]
~~~

The edited call has a different action key and generated Rust source despite having the same ELF and header bytes as the original. A narrower artifact-identical lookup would not establish current required-Contract applicability. The tested policy conservatively recompiles under the new verified action. It also recompiles when the retained header is absent, even if current proof verdicts and the retained ELF are intact.

## Observed work and cost

Three measured pairs start with independent fresh and candidate catalogs. Route order is balanced across the three observed repetitions. The candidate primes the original action, repeats it, changes the consumed premise, repeats the edited action and then removes its private retained header. These private lookup operations leave the normal artifact directory and publications alone. Durations use a monotonic clock. Verification includes opening the pinned snapshot and receiving the normal exact verification response. Lookup/build includes reading and checking the in-memory deliverables or issuing the normal native build and reading its outputs. Authoring, imports and independent C execution are outside these intervals. The reused verifier itself has observable warm verdict hits. The total elapsed difference therefore includes both normal proof-cache state and compiler execution. It does not isolate a general native speedup.

| Request | Native compiler calls per request | Ordinary verdict hits / misses | Verification median [range], ms | Lookup or build median [range], ms | Total median [range], ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Independent fresh edited build | 1 | 0 / 3 | 1219.88 [1207.43, 1393.39] | 293.32 [278.03, 301.74] | 1521.63 [1485.46, 1686.72] |
| Prime baseline | 1 | 0 / 3 | 1206.79 [1136.57, 1357.24] | 319.12 [268.27, 333.11] | 1539.90 [1404.84, 1676.37] |
| Exact baseline repeat | 0 | 3 / 0 | 206.39 [201.10, 276.96] | 4.01 [3.15, 4.01] | 209.55 [205.12, 280.97] |
| Edited request after baseline | 1 | 1 / 2 | 938.13 [885.05, 972.68] | 343.04 [299.56, 422.81] | 1315.72 [1184.61, 1360.94] |
| Exact edited repeat | 0 | 3 / 0 | 201.37 [198.69, 212.78] | 3.11 [2.89, 3.61] | 204.26 [202.30, 215.89] |
| Edited request after removing cached header | 1 | 3 / 0 | 220.42 [213.70, 336.53] | 264.81 [261.33, 274.84] | 481.75 [478.51, 611.37] |

![Paired costs for fresh, changed-premise and exact-repeat requests](VERIFIED-CONSUMED-ACTION-REUSE-01/timings.svg)

Each line joins requests from the same repetition. Circles mark fresh edited builds, squares changed-premise misses and diamonds exact edited hits. Each panel uses its own millisecond scale. The raw ledger retains all six request types and exact durations. Ranges describe three samples per row on one shared host.

All 18 requests obtain a current ordinary VERIFIED response in the measured run. The adapter records six exact hits with zero new native compiler calls. The other twelve requests invoke the native compiler once each. Every changed-premise miss has the same generated source and compiler flags as its independent edited rebuild after normalizing temporary operand paths. The delivered ELF has 3,550,272 bytes and the header 162. All requests match their entire raw byte identities and produce 41. No false hit occurs in these cases. The changed-premise and incomplete-header misses are warranted by the declared scope and inventory. Avoidable misses outside these exact action boundaries were not measured. The second full run repeats the disposition, proof counters, compiler work and exact deliverables under a different Python hash seed, with independently recorded times.

## Scope and reproduction

This supplies the scoped reuse, invalidation, byte comparison and cost experiment for the local research candidate. It does not supply a normal Toolchain cache entry point or demonstrate partial work inside the compiler. A production decision requires an ordinary integration that verifies the result correspondence and exact action closure under the intended tool environment. The current action key captures this closed fixture's known scope and package identities. It does not establish comprehensive host toolchain discovery, safe projections past changed exact premises, remote trust, or durable cache recovery. [Ordinary build implementation](../../../draft/src/server/lib.rs#L2604) · [ADR-039](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/039-unified-compilation-and-contract-verification.md)

Linux x86-64, CPython 3.12.14, Rust 1.85.1, .NET 8.0.419, Boogie 3.5.5 and pinned Z3 4.13.3-1. The runner checks the exact source and tool digests against the existing C-library cohort. Use that cohort's verifier environment. The [independent comparison](VERIFIED-CONSUMED-ACTION-REUSE-01/compare.py) recalculates action digests, dispositions, observed invocation counts, exact current verification results and cost from the [first run](VERIFIED-CONSUMED-ACTION-REUSE-01/raw.json) and [functional repeat](VERIFIED-CONSUMED-ACTION-REUSE-01/repeat.json). Fresh timing samples can vary. The summary and SVG regenerate from the archived observations. Diagram and SVG structure were checked. Hosted rendering was unverified. [Runner](VERIFIED-CONSUMED-ACTION-REUSE-01/run.py) · [Aggregates](VERIFIED-CONSUMED-ACTION-REUSE-01/evidence.json) · [Plot generator](VERIFIED-CONSUMED-ACTION-REUSE-01/chart.py)

~~~sh
study=research/toolchain-and-collaboration/RT-11/VERIFIED-CONSUMED-ACTION-REUSE-01
PYTHONHASHSEED=37 python3 -B "$study/run.py" "$LLMLANG_SERVER" "$BOOGIE" "$Z3" "$RUSTC" \
  > /tmp/rt11-reuse-observed.json
python3 -B "$study/compare.py" "$study/raw.json" --repeat "$study/repeat.json" \
  > /tmp/rt11-reuse-evidence.json
cmp "$study/evidence.json" /tmp/rt11-reuse-evidence.json
python3 -B "$study/chart.py" "$study/raw.json" /tmp/rt11-reuse-timings.svg
cmp "$study/timings.svg" /tmp/rt11-reuse-timings.svg
~~~
