# RT-26 three-mode resource accounting experiment

**Result** — Native prototype measurements for all six resource dimensions. The production LLMLang executor and resource broker are not available in the tested checkout. The measurements characterize this prototype and its Linux host.

The study compares [three planned modes](../RT-26-ACCOUNTING-OVERHEAD-STUDY-PLAN.md). Off performs the same useful operation and leaves accounting and policy disabled. Metrics records observations without limiting work. Metrics + limits also checks and settles a configured limit. All modes retain identical external timing probes within their case.

## Design and coverage

The runner sampled 50 workload, worker, hierarchy and pressure configurations, with 30 independently started processes per mode and configuration. The 4,500 processes offered 4,341,600 operations. A fixed-work block admitted every operation in every mode and verified the same output checksum. A pressure block offered the same operation count in all modes and used a binding threshold in the third mode. The order of the three modes was randomized within each paired block. Batch elapsed time spans the timed worker sections, excluding setup, warm-up and export. The timed operation includes decision, effect, and settlement. The raw histograms also separate admission and settlement stamps. The clock probes are part of these measured paths.

Each worker kept its own accounting subtotal. Allocation metrics additionally maintained logical live and peak capacity with a shared mutex. The limit path used one mutex to check and reserve all configured levels together and to settle once after the operation. The prototype represents depth with ancestor ledger entries held under the same mutex. Its multicore contention is a controlled shared-ledger model. It does not implement the full LLMLang scope, grant and lifecycle protocols.

| Resource | Work and enforced metric in this experiment |
| --- | --- |
| CPU | Arithmetic bodies of 512 and 8,192 iterations. Thread CPU-clock deltas around each body. The limit applies a cooperative threshold at the next admission check. |
| Memory | Allocate, initialize and free 64 B and 4 KiB buffers. Metrics collect logical cumulative bytes plus live and peak occupancy. The tested limit is a strict cumulative logical allocation budget. |
| File I/O | Read 128 B and 4 KiB from tmpfs, and write 4 KiB to a warmed overlayfs file. The quota covers bytes returned by mediated file operations. The tested file variants do not measure physical storage. |
| Network I/O | IPv4 loopback, 64 B and 1,200 B UDP, and 4 KiB TCP. Each operation sends then receives its payload. The quota covers application-delivered bytes. |
| Task switches | Synthetic dispatch to either of two continuation states with one or 128 body iterations. The strict quota covers dispatch count. Context-management overhead belongs to a future real-executor experiment. |
| Performance counters | Touch one or four fresh 4 KiB pages per operation. Measure minor faults via thread-scoped `getrusage` and check an observed threshold before dispatch. All six attempted `perf_event_open` events returned `EPERM` here, including cycles and instructions. Results for those interfaces are unavailable. |
| Combined workload | Allocate, read 4 KiB, run an arithmetic slice, and exchange the payload on loopback. Record CPU, faults, dispatches and logical memory, file and network quantities. The configured limit applies to logical read bytes. |

The host was a Xeon Platinum 8573C on Linux 6.18.57 with GCC 14.2.0, glibc 2.41 and Python 3.12.14. Workers used one or four allowed logical CPUs pinned by the program. The environment exposed a four-CPU cgroup quota. [Run manifest](evidence/manifest.json) records configuration, seed, exact sources and the compressed data digest.

## Fixed-work results

The table shows the median worker CPU cost per completed operation for four workers, ledger depth two, and the primary workload of each resource. The last columns show the median of paired CPU-cost differences with 95% bootstrap intervals across process repeats. These differences are computed within each workload block. Interval estimates report sampling variability on this host.

| Workload | Off (ns) | Metrics (ns) | Metrics + limits (ns) | Added by metrics (ns) | Added by limits (ns) | Accepted p99 across modes (ns) |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| CPU, 512 iterations | 1,263 | 1,743 | 2,265 | +473 [432, 522] | +493 [412, 554] | 1,172 / 1,746 / 16,320 |
| Allocation, 64 B | 138 | 668 | 1,135 | +529 [449, 567] | +444 [321, 545] | 169 / 15,953 / 20,894 |
| File read, 128 B | 1,538 | 1,427 | 1,356 | -81 [-185, 71] | -22 [-154, 84] | 20,730 / 20,134 / 19,640 |
| UDP, 64 B | 1,524 | 1,582 | 2,232 | +53 [-28, 164] | +645 [560, 789] | 2,739 / 2,856 / 20,134 |
| Synthetic dispatch | 132 | 146 | 661 | +16 [-4, 31] | +517 [474, 571] | 170 / 227 / 17,802 |
| Minor faults, one page | 48,541 | 45,099 | 44,713 | -3,674 [-10,669, 317] | +4,123 [-6,947, 9,468] | 410,173 / 348,062 / 358,922 |
| Combined, 4 KiB | 44,844 | 48,551 | 49,068 | +1,376 [-2,855, 7,968] | -1,946 [-8,054, 2,966] | 245,079 / 337,868 / 263,838 |

The shared update dominates small allocations in Metrics. The test makes two synchronous live occupancy updates per allocation. Moving observational statistics to a less contended implementation is a separate comparison. A strict cap must still reserve under a synchronized authority before the effect.

For short CPU work, the clocks add visible cost, and synchronized cap checks increase the tail. The synthetic dispatch and small UDP cases show a larger tail when the shared admission ledger is enabled. The 128-byte file case and the combined and minor-fault cases have wide paired intervals. The primary four-worker measurements do not resolve an added CPU cost there. A negative central estimate inside an interval spanning zero is inconclusive. The 4 KiB tmpfs read has a different cost profile and is available in the detailed results.

| Figure | PNG | SVG |
| --- | --- | --- |
| CPU | [Plot](figures/overhead-cpu.png) | [Vector](figures/overhead-cpu.svg) |
| Memory and allocation | [Plot](figures/overhead-memory.png) | [Vector](figures/overhead-memory.svg) |
| File I/O | [Plot](figures/overhead-file.png) | [Vector](figures/overhead-file.svg) |
| Network | [Plot](figures/overhead-network.png) | [Vector](figures/overhead-network.svg) |
| Synthetic dispatch | [Plot](figures/overhead-switches.png) | [Vector](figures/overhead-switches.svg) |
| Software counter fallback | [Plot](figures/overhead-counters.png) | [Vector](figures/overhead-counters.svg) |
| Combined workload | [Plot](figures/overhead-combined.png) | [Vector](figures/overhead-combined.svg) |
| Operation size and provider variants | [Plot](figures/operation-scaling.png) | [Vector](figures/operation-scaling.svg) |

The per-resource figures pair fixed-work latency and throughput with completed throughput and refusals under pressure. The p99 value is the median of each process's accepted-operation p99. The cohort has at least 10,000 observations for displayed p99 estimates. It is not a pooled percentile.

## Behavior under pressure

The strict cumulative limits on allocation bytes, logical file bytes, delivered network bytes, synthetic dispatches, and the combined workload's logical read bytes recorded zero excess across their tested runs. Each admitted half of the fixed offered count by construction. The outcomes show the tested broker's invariants, not an estimate of the cost of a physical or process-wide resource limit.

The measured-CPU threshold had overshoot. The maximum observed excess at four workers was **3.956 ms** over a configured **0.950 ms** task-group proxy limit. Concurrent checks happened before the next settlement, and a single long interval could report substantial consumption at once. This is an observed maximum on this host, not an upper bound. The software-counter fallback recorded a maximum excess of **3 minor faults** at four workers. Pressure CPU ns per completed operation includes refusal attempts. Use fixed-work deltas for overhead claims. [Limit fidelity](figures/limit-fidelity.png) · [Vector figure](figures/limit-fidelity.svg)

Independent same-host replays reproduced the stored controls for CPU migration, blocked native read cancellation, and TCP and UDP byte settlement. The control figure illustrates why charging the origin worker's span misattributes CPU during migration and why a pending read keeps its reservation until terminal disposition. The existing short-read and hierarchical reservation fixtures were also replayed. [Control figure](figures/attribution-and-settlement-controls.png) · [Vector figure](figures/attribution-and-settlement-controls.svg) · [Control provenance](evidence/controls/manifest.json)

## Remaining experiments

The native study validates the three-mode protocol for representative workloads in all six categories. The next production comparison needs the LLMLang dispatcher, migration, and resource providers. Production stackful and stackless context switches, combined execution with real offload, and heap/TLS implementation footprint cannot be inferred from this synthetic dispatch loop.

Hardware and native perf-event cases require permission to observe the requested events. Physical storage, physical network and rate/handler latency need representative fixtures. The pressure runs here use immediate refusal. Revocation, timer refill, live-resource enforcement, fair scheduling and durable resource policy retain their own RT-26 experiments and acceptance gates. This study does not quantify production overhead for them. Four workers and ledger depths two and eight establish a short scaling comparison. A larger topology and separate-scope runs are needed to locate scalability limits.

## Reproduce

Use the [runner](run.py), [benchmark source](bench.c), [independent controls](controls.py), [summary script](summarize.py) and [plot script](plot.py). Run from this directory. The timings vary between runs. The manifest records the reproduction parameters, and the [retained data](evidence/runs.jsonl.gz) rebuilds the published [summary](evidence/summary.json) and figures.

```sh
LC_ALL=C PYTHONHASHSEED=0 python3 -B run.py --output /tmp/rt26-evidence
python3 -B controls.py --output /tmp/rt26-evidence/controls
python3 -B summarize.py /tmp/rt26-evidence --output /tmp/rt26-evidence/summary.json
MPLCONFIGDIR=/tmp/rt26-matplotlib python3 -B plot.py /tmp/rt26-evidence/summary.json \
  --controls /tmp/rt26-evidence/controls --output /tmp/rt26-figures
```

Install Matplotlib 3.10.8 for the published figures. `runs.jsonl.gz` stores one JSON line per measured process, with nanosecond histograms encoded as original value and count pairs. The [figure manifest](figures/manifest.json) records the summary and output hashes.
