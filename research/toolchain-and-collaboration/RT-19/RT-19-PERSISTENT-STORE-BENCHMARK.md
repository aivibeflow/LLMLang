# RT-19 — Paired native timings for JSON and SQLite workspace recovery

**Study** `toolchain-workspace-recovery`, criterion `c4`. **Baseline** `1f80e0fbeb075862c82a6f887099b363ade56b95`. **Disposition** Timed comparison of two ordinary stores under one package publication protocol. Git synchronization alternatives remain unmeasured.

[PLAN §7.6](../../../PLAN.md#76-toolchain-server-and-semantic-development-api-rt-19) asks for comparative costs under the authorized workspace workload. The [native recovery experiment](RT-19-PERSISTENT-MCP-WORKSPACE-RECOVERY.md) established exact recovery after two interrupted package-commit phases on both supported persistent stores. This experiment reuses that workload and independently checks its observable outcomes while timing normal operation. The [earlier protocol comparison](RT-19-TRANSACTION-RECOVERY-PROTOCOL-COMPARISON-2026-11-24.md) describes the broader synchronization alternatives and does not treat different storage engines as different Git protocols. [Preregistered scope](PERSISTENT-STORE-BENCHMARK-01/scope.md)

## Matched workload and clocks

The linked Rust daemon serves the same independent HTTP MCP client on JSON and SQLite. The baseline exports result 42 through a direct caller. Competing workspaces propose 43 and 44 at the same successor binding version, with an independently pinned package dependency. The ordinary commit control uses the 43 workspace revision from an isolated copy of the original catalog after a clean daemon stop. It has the same authorized subjects as the subsequent interruption trials. Copying the directory and establishing the authorized session lie outside the commit timing.

~~~mermaid
flowchart LR
    R["Fresh catalog and ordinary endpoint"] --> A["Authorize matched edits and external-write controls"]
    A --> P["Gracefully stop the prepared daemon"]
    P --> C["Copy: uninterrupted commit of the exact 43 workspace"]
    P --> V["Original: stop after pending record, before publication"]
    V --> E["Restart: discard staged package"]
    E --> H["Retry and stop after package publication"]
    H --> O["Restart: reconcile published package and exact catalog"]
    C --> I["Compare accepted outputs and dependency pins"]
    O --> I
~~~

Initial starts and recovery starts use the same monotonic launch-to-fresh-endpoint span. The endpoint check polls at 20 ms, so these times include endpoint detection delay and process scheduling. Uninterrupted commit timing includes the full normal `commit_workspace` request, verification, package output and response. Authorization timings cover the missing-credential HTTP request and response, before and after final recovery. They do not measure rejected authenticated requests or the expense of issuing credentials. The two instrumented launch spans are present in the raw ledger and excluded from the comparison table. Recovery costs exclude the injected stop, external observer, test-side validation, and shutdown. No timings are inferred by subtracting unlike operations.

After one warm-up per backend, five sequential pairs use balanced seeded order and one pinned CPU. Each measured backend case starts from a fresh scratch catalog. Page cache and co-resident host activity remain uncontrolled. Both recovery branches use the same server implementation and vary the state store. JSON writes its records by buffered serialization, file sync and replacement. SQLite stores the record payloads under separate state and pending rows. Package publication uses the same staged-directory transition in both. The elapsed observations include these ordinary paths under one protocol. [JSON record writes](../../../draft/src/server/lib.rs#L3114) · [SQLite and JSON state stores](../../../draft/src/server/state_storage.rs#L24) · [Package journal](../../../draft/src/server/lib.rs#L2499)

## Timed observations

| Timed span | JSON median [range], ms | SQLite median [range], ms | Paired median SQLite − JSON, ms |
| --- | ---: | ---: | ---: |
| Initial daemon start | 20.86 [20.69, 21.05] | 20.98 [20.75, 41.43] | +0.08 |
| Uninterrupted edited commit | 694.40 [664.74, 1104.21] | 762.13 [657.15, 802.10] | +31.70 |
| Restart after staged-only exit | 61.42 [43.05, 83.00] | 41.13 [41.07, 74.44] | -8.56 |
| Restart after published exit | 64.41 [61.31, 104.09] | 43.88 [41.18, 65.42] | -20.07 |
| Missing-credential refusal before restart | 0.56 [0.46, 1.00] | 0.67 [0.49, 0.78] | +0.02 |
| Missing-credential refusal after restart | 0.83 [0.52, 1.06] | 0.75 [0.72, 0.77] | -0.06 |

![Paired latency observations for six ordinary Toolchain spans](PERSISTENT-STORE-BENCHMARK-01/timings.svg)

The plot links each JSON circle and SQLite square from the same pair. Each panel has its own linear millisecond axis. The table and plot use the same raw nanosecond observations. The descriptive ranges show the measured minima and maxima with five observations per backend. These are not uncertainty bounds for a deployment.

All ten measured cells pass the earlier source, SPG, dependency, package and external Git preservation oracle. The 20 forced daemon exits reach their named c3 process points and recover as expected. The ten uninterrupted and corresponding recovered packages match in file names and 43 of their 47 byte digests. The four changed files contain verification-run time identities and their package metadata. The already-published package itself retains all 47 digest matches across restart. All 20 no-credential requests receive HTTP 401, and all authorized stale, competing-target and external-destination controls retain their declared refusals.

## Scope and reproduction

SQLite reached the endpoint sooner in all five staged-recovery pairs and in four of five published-recovery pairs. The paired median differences were −8.56 and −20.07 ms, respectively. Initial start and missing-credential responses were close across stores. Uninterrupted commits had a +31.70 ms paired median for SQLite, with both directions observed and with overlapping ranges. The 20 ms endpoint poll, shared host, small paired cohort and differing operation costs limit conclusions about backend choice.

Both backends have comparable correctness for these measured process schedules. These results compare an empty daemon startup and two recovery decisions, including a discard and a reconciliation of an already published package. Alternative synchronized Git working-tree and ref strategies need an integrated common workload and matching decision boundaries. Criterion `c4` stays partial on that comparison. Physical durability after power loss, multiple principals and independent authenticated remote adapters, concurrency, storage growth and general workload distributions remain unmeasured. No configuration is selected.

Linux 6.18.64 x86-64 on one logical CPU of an Intel Xeon Platinum 8370C, overlay filesystem, CPython 3.12.14 and Git 2.56.1. The server executable at build source `fdf47ad8a698af20c11f6d75985d2b29e3d74c6a` matches the exact server, library and Cargo lock identities of this baseline. The runner checks the binary digest, and records the verifier executables and source pins. Use the same local solver environment as in the native c3 reproduction. Raw timing values change on fresh runs. The summary and SVG regenerate deterministically from the archived ledger. The diagram was checked against the observed sequence and the SVG structure was parsed. Local raster and hosted rendering were unverified. [Runner](PERSISTENT-STORE-BENCHMARK-01/run.py) · [Raw timings](PERSISTENT-STORE-BENCHMARK-01/raw.json) · [Independent comparison](PERSISTENT-STORE-BENCHMARK-01/compare.py) · [Plot generator](PERSISTENT-STORE-BENCHMARK-01/chart.py) · [Aggregates](PERSISTENT-STORE-BENCHMARK-01/evidence.json)

~~~sh
study=research/toolchain-and-collaboration/RT-19/PERSISTENT-STORE-BENCHMARK-01
PYTHONHASHSEED=37 python3 -B "$study/run.py" "$LLMLANG_SERVER" /tmp/rt19-store-run.json
python3 -B "$study/compare.py" "$study/raw.json" > /tmp/rt19-store-evidence.json
cmp "$study/evidence.json" /tmp/rt19-store-evidence.json
python3 -B "$study/chart.py" "$study/raw.json" /tmp/rt19-store-timings.svg
cmp "$study/timings.svg" /tmp/rt19-store-timings.svg
~~~
