# RT-11 — Concurrent verification requests to a single Toolchain catalog

PLAN §7.1 asks how cold and primed verification scale under concurrent Toolchain requests. This experiment measures one production Toolchain Server on loopback HTTP with a fresh SQLite catalog per batch. Four disjoint generated workspaces each contain 4, 16 or 64 I64 functions. Every function has an exact integer result contract. One entry function has one direct call to its helper. Other functions return distinct constants. The selected values also differ by workspace, so a cold request cannot inherit the verdict of another workspace in the same batch.

One, two or four initialized MCP sessions share the daemon. Each submits one request at a time until its assigned workspaces are verified. The primed profile verifies each workspace once before measurement. The cold profile has only authored edits. Both run with the usual host caches. The test excludes daemon startup, authoring, session negotiation and warm-up from elapsed wall time. No other tool request is mixed into a measured batch.

```mermaid
flowchart LR
    C["One, two or four MCP clients"] --> H["Single HTTP endpoint"]
    H --> L["Service lock covering dispatch"]
    L --> S["SQLite catalog and workspace views"]
    L --> V["Verification and applicable verdict cache"]
    V --> R["Verified subjects, call pins and cache counters"]
```

The production HTTP handler holds one service lock through synchronous tool dispatch. Separate sessions can concurrently submit work, while operations run through this shared admission point. This setup tests queueing and cache effects for one daemon. Multiple daemons and a parallel dispatch design would be separate alternatives.

## Measurements

The design covers 18 cells with five seeded-order batches each, for 360 timed requests. Each successful response includes the expected number of body obligations and the exact SPG caller, callee and required contract pin. Lowered proof subject, body and refinement outcomes agree by workspace across all trials. For every cold request, all four, sixteen or sixty-four verdicts miss. All corresponding primed verdicts hit. The [ledger](CONCURRENT-TOOLCHAIN-01/evidence.json) preserves batch wall time, request latency, proof roster hashes and per-request cache counts.

| Functions | Cache | Median requests/s at 1 / 2 / 4 clients | p90 request latency at 1 / 2 / 4 clients |
| ---: | --- | ---: | ---: |
| 4 | Cold | 0.94 / 0.95 / 1.03 | 1.35 / 2.23 / 3.88 s |
| 4 | Primed | 4.25 / 4.35 / 4.31 | 0.28 / 0.48 / 1.01 s |
| 16 | Cold | 0.79 / 0.91 / 0.82 | 1.47 / 2.49 / 4.86 s |
| 16 | Primed | 3.80 / 3.85 / 3.72 | 0.31 / 0.63 / 1.07 s |
| 64 | Cold | 0.57 / 0.56 / 0.60 | 2.13 / 4.34 / 6.71 s |
| 64 | Primed | 2.49 / 2.61 / 2.24 | 0.48 / 0.84 / 1.79 s |

![Batch throughput and request latency as client concurrency increases](CONCURRENT-TOOLCHAIN-01/concurrency.svg)

The top panels show every batch throughput and the cell median. Throughput divides four completed requests by elapsed time from the batch release to receipt of the last batch response. The bottom panels show median and nearest-rank p10–p90 latency pooled over 20 requests per cell. Individual latency includes time queued after submission. The ledger records 95% percentile bootstrap intervals over five whole-batch observations using 5,000 resamples and seed 332. At 64 functions, the cold one-client and four-client intervals are 0.51–0.64 and 0.56–0.63 requests/s. The intervals are coarse estimates of within-profile variability. They do not model independent variation across hosts or workloads.

Increasing the client count from one to four raised p90 latency in all six size and cache combinations. The largest median throughput gain was 0.09 requests/s for four functions with a cold cache. The largest decline was 0.25 requests/s for 64 functions with a primed cache, from 2.49 to 2.24 requests/s. These batches show no consistent throughput benefit from adding clients, which is compatible with serialized dispatch. Priming yielded about four to five times the median throughput of the corresponding cold profiles.

**Correction.** The [earlier report](https://github.com/aivibeflow/LLMLang/blob/a8e39b3b93aea8b4dde7aded2c316946b741ad01/research/toolchain-and-collaboration/RT-11/RT-11-CONCURRENT-TOOLCHAIN.md#L35) used the largest increase as a bound on changes in either direction. Recomputing the six differences from the original batch times gives a range of −0.249 to +0.091 requests/s, rounded after subtraction. The measurements, table and chart are unchanged.

At a 64-function size the highest observed daemon high-water RSS was 72.5 MiB. Linux `VmHWM` is lifetime peak process RSS after the batch and includes authoring and any priming. It excludes child solvers and the measurement clients. Those boundaries matter when estimating a full host budget.

Use these observed rates as bounded scheduling evidence for one daemon on this workload. The isolated proof cache comparison supports warming exact workspaces when available. Project workloads, mixed read and write traffic, sustained admission, simultaneous loaded daemons, and full solver process-tree memory remain unmeasured.

## Reproduce

Use CPython 3.12.14 and the locked Toolchain Server built with Rust 1.85.1, Boogie 3.5.5 and Z3 4.13.3. Start from source revision `75dbc5799c6b82d2e81448c49f9605ce4f098fde` with the [runner](CONCURRENT-TOOLCHAIN-01/run.py) and [chart generator](CONCURRENT-TOOLCHAIN-01/chart.py) in this report's directory. The ledger identifies the binaries and test harness sources by SHA-256. The host was an Intel Xeon Platinum 8370C running Linux 6.18.64 with affinity on CPUs 2–4, a four-CPU cgroup quota and a 16 GiB memory limit. Other research jobs were active on the host. Intervals describe the sampled batches under those conditions. Matplotlib 3.10.8 produces the plot. The SVG was parsed as XML. The Mermaid flow was checked against the locked server path. GitHub rendering remains unverified.

```sh
fixture=research/toolchain-and-collaboration/RT-11/CONCURRENT-TOOLCHAIN-01
PYTHONHASHSEED=37 taskset -c 2,3,4 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > concurrent.json
python3 -B "$fixture/chart.py" "$fixture/evidence.json" concurrency.svg
cmp "$fixture/concurrency.svg" concurrency.svg
```

To check the correction without running a server, execute the following from the repository root. It derives the one-to-four-client changes directly from the archived requests and elapsed times, independently of the summary rows.

```sh
python3 - <<'PY'
import json
from pathlib import Path
from statistics import median

ledger = Path("research/toolchain-and-collaboration/RT-11/CONCURRENT-TOOLCHAIN-01/evidence.json")
records = json.loads(ledger.read_text())["records"]
changes = {}
for size in (4, 16, 64):
    for cache in ("cold", "primed"):
        medians = {}
        for clients in (1, 4):
            batches = [r for r in records if (r["functions"], r["cache"], r["clients"]) == (size, cache, clients)]
            assert len(batches) == 5 and all(len(r["requests"]) == 4 for r in batches)
            medians[clients] = median(4e9 / r["elapsed_ns"] for r in batches)
        changes[size, cache] = round(medians[4] - medians[1], 3)
assert changes == {
    (4, "cold"): 0.091, (4, "primed"): 0.059,
    (16, "cold"): 0.035, (16, "primed"): -0.076,
    (64, "cold"): 0.023, (64, "primed"): -0.249,
}
PY
```
