# RT-26 study plan — Performance of resource accounting and limits

**Status** — [Native prototype results](ACCOUNTING-OVERHEAD-01/README.md) cover representative workloads in all six categories. Production runtime and remaining provider and policy experiments are pending. The results include figures generated from retained measurements.

**Scope** — Compare resource accounting and enforcement overhead for CPU, memory, file and disk I/O, network I/O, task switches, and hardware and software performance counters. Start on Linux x86-64. Run a native prototype first, then repeat supported cases on the LLMLang runtime as its executor and providers become available.

## Questions and prior evidence

1. How much CPU time, wall time, and retained memory does metering add at a fixed amount of useful work?
2. How much extra cost does admission and settlement add over the same metrics when limits allow all work?
3. How do realized throughput, tail latency, fairness, and enforcement accuracy change near and above a limit?
4. Which cost scales with event frequency, worker count, hierarchy depth, or a shared ancestor?

The existing read experiment compares a fixed admission schedule with hierarchical admission and times the decision path separately from the syscall. The new study adds a metrics-only path and measures the full operation. The CPU migration and task-switch studies provide attribution controls. They leave the cost of production-scale instrumentation open. [Read experiment](RT-26-NATIVE-READ-ADMISSION-AND-RESOURCE-SYNTHESIS-2026-11-25.md) · [CPU migration](RT-26-MIGRATING-TASK-CPU-2026-11-24.md) · [Task switches](RT-26-TASK-SWITCH-ACCOUNTING-2026-11-25.md)

The metric definitions, task boundaries and guarantee classes follow the resource proposals for this study. Treat each proposal as a design under test. [RT-26 programme](RT-26-HIERARCHICAL-RESOURCE-ACCOUNTING-AND-ENFORCEMENT.md) · [Accounting proposal](../../../draft/adr/056-resource-accounting-and-attribution.md) · [Limits proposal](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/057-resource-limits-and-policy.md)

## Three modes and two comparisons

| Mode | Runtime work |
| --- | --- |
| **Off** | Run the same workload, task lifecycle, scheduling and provider with task resource collection and policy checks disabled. The independent harness still records timestamps, achieved work and correctness. |
| **Metrics** | Enable collection, attribution, and reporting for the selected metric. Keep admission, quota settlement and limiter policies disabled. |
| **Metrics + limits** | Collect the same metric using the same observation boundaries and reporting cadence. Also run the matching adapter's admission, settlement, and requested limit policy. Record the guarantee actually granted and its scope. |

Use one build with explicit mode selection where possible. Keep resource-independent work, the allocator/backend, affinity, warm-up, inputs and external measurement harness identical within each comparison. In the first pass, enable one resource at a time. Add a combined-metric workload afterwards to test interactions. Record instrumentation overhead and scope where the independent harness itself adds cost. Use separate validation runs for intrusive tracing.

- **Fixed-work comparison.** Configure the enforced mode with the real admission and settlement path active and enough headroom so every request is admitted. Require equal completed operation counts and useful outputs in all three modes before comparing runtime overhead. Report Metrics minus Off and Metrics + limits minus Metrics. For latency use differences or ratios with units and uncertainty. For throughput report relative change against Off and raw throughput.
- **Enforcement comparison.** Replay the same offered trace in the three modes around and above a configured limit. Record admitted and completed work, partial progress, refusals, waiting and cancellations separately. A mode that rejects work can finish the offered batch sooner. Compare time per completed unit and publish the outcome counts beside throughput. Use separate scenes for grant, wait, refusal, successful terminal settlement, and cleanup.
- **Unavailable case.** If a provider cannot supply a requested metric or enforce its requested scope, record the diagnostic and reason. Run the explicitly weaker or native-scope fallback only with its own label and effective guarantee. Present unavailable mode cells in each figure's companion table. Never encode them as zero.

The diagram shows the planned experiment and analysis paths. It represents no measurements.

```mermaid
flowchart LR
    W["One replayable workload and common harness"] --> O["Off"]
    W --> M["Metrics"]
    W --> L["Metrics + limits"]
    O --> F["Fixed completed work: overhead"]
    M --> F
    L --> F
    O --> E["Fixed offered work: effects of enforcement"]
    M --> E
    L --> E
    F --> P["Raw data, estimates, plots"]
    E --> P
```

## Resource workloads and required figures

Render a common set for **each** resource. Show throughput or CPU cost per useful unit, p50 and p99 full-operation latency, and sensitivity to workers or event size. Show all supported modes on the same axes for fixed-work figures. For saturation, report tail latency and admitted/completed/refused rates for the same offered workload. Show confidence intervals and sample counts. The table specifies additional resource-specific figures.

| Resource | Workload, metrics, and applied limit | Additional required plots and independent checks |
| --- | --- | --- |
| **CPU** | Run arithmetic slices of roughly 1, 10, 100 and 1,000 µs between dispatch boundaries, plus a long unchecked slice. Cover both coroutine kinds when available, another task on the same worker, blocking offload, migration and cleanup. Sum per-worker CPU-clock deltas by task. Use a cooperative task CPU threshold at checked boundaries and a separate native-scope CPU control where supported. | Plot added CPU ns per interval versus useful interval duration, and a CPU attribution error distribution with pinned, migrated and delegated cases. Plot threshold-to-observation delay and CPU overshoot versus maximum unchecked interval. A dedicated-thread workload provides a CPU attribution reference. Label native process or container results by their effective scope. |
| **Memory and allocation** | Allocate and free initialized buffers of 64 B, 4 KiB and 1 MiB with short and retained lifetimes. Vary cross-thread release, ownership transfer, reuse and shared aliases. Track requested allocation volume, logical live bytes, and peak. Record allocator-retained, mapped and resident bytes separately. Enforce a logical live-byte cap and optionally compare a native address-space cap at process scope. | Plot ns per allocation/free and throughput versus allocation size and contention. Plot logical live bytes, reserved capacity, allocator-retained bytes and sampled RSS over time with labelled axes or panels. Plot refusals versus requested live bytes. An independent allocation/free trace calculates exact live and peak bytes. Paired touches compare mapped and resident memory. Keep allocator choice fixed within each comparison. |
| **File and disk I/O** | Read and write blocks of 128 B, 4 KiB and 1 MiB. Run tmpfs for broker and syscall cost, warm-cache storage, and a separately labelled device-backed case whose cache/direct-I/O setup is verified. Count logical bytes and operations, and collect separate provider-scoped backing-storage counters. Apply logical byte or operation quota and rate control. Include short operations, cancellation before/after kernel progress, and concurrent sibling requests. | Plot admission and settlement latency separately from syscall time and end-to-end latency. Plot sustained logical throughput and IOPS versus block size and workers. Plot held, committed and refunded capacity over a short read and late cancellation, aligned to the terminal receipt. Validate actual bytes against file contents and kernel return values. If the device path is unverified, report only confirmed workloads. |
| **Network I/O** | Use TCP and UDP loopback at small-message, MTU-scale and large application-write sizes, then repeat selected cases on a controlled physical link if available. Compare connection reuse and concurrent flows. Record delivered stream bytes and dequeued datagram bytes separately, and label transport and wire counters by source scope. Limit a defined logical quantity and an optional per-scope rate. Include truncated UDP, retransmission controls where available, and competing readers. | Plot throughput and tail latency versus message size and flows. Plot offered versus delivered and dequeued bytes over time, with the bucket cap and refill of any enabled rate limiter. Add a flow fairness chart with per-flow delivered rate and Jain's index where workloads are comparable. Validate receiver payload and sequence numbers independently. A capture has link-level meaning only at its stated observation point. |
| **Task and coroutine switches** | Use a deterministic ping-pong, yield storm, producer/consumer, and nested task tree. Vary ready-path completion, actual suspension, owner change, same-worker and migrated resumption, and cancellation during cleanup. Count dispatch, suspend and owner-change separately. Apply a dispatch quota or an active-task lease and retain cleanup attribution. Keep native context switches separately scoped. | Plot ns per dispatch versus runnable tasks and workers. Plot grouped event counts per run for dispatch, suspension and owner change with an independent scheduler trace. Use a separate panel for OS context switches. Plot backlog or time-to-resume near the limit and show how much cleanup ran before terminal publication. |
| **Hardware and software counters** | Use fixed compute, branch, cache-stride and page-touch kernels. Test available event groups for cycles, instructions, cache/branch misses, page faults and native context switches. Compare per-event and batched reads, with sampling periods and multiplexing windows recorded. Use a documented cooperative threshold for the selected event when supported. Put any native enforcement in its actual provider scope. | Plot ns per sample versus events per group and sampling cadence. Plot relative error or coverage versus enabled/running time and sampling period. Plot detection lag and overshoot for supported thresholds. Include capability and permission outcomes. Compare with an independent native counter run and exact controls where possible, such as a deterministic page-touch fixture. [Perf counter boundary](RT-26-LINUX-PERFORMANCE-COUNTER-BOUNDARY-2026-11-24.md) |

Record OS restrictions on memory, disk, network and counters. A live CPU or PMU measurement supplies an observed value. Strict admission requires a sound pre-effect bound for the stated metric. A watchdog or periodic sample must be reported at its actual enforcement scope and with its observed delay. [CPU timer scope](RT-26-CPU-TIMER-SCOPE-2026-11-25.md) · [Provider authority](RT-26-RESOURCE-AUTHORITY-BOUNDARY-2026-11-25.md)

## Scalability, policy, and correctness workloads

- Start with 1 and 4 workers to match the earlier read experiment. Add 2 and 8 when available, then a separate case at the supported worker limit. Compare a flat scope with depth 2 and depth 8, and independent scopes with siblings contending for the same ancestor. Vary fan-out, operation rate and reporting cadence one axis at a time before selected cross-products.
- Replay under-limit, near-limit and over-limit offered rates using a pilot capacity estimate pinned in the workload manifest. Use the same offered trace and limit configuration throughout a block. For wait policies record queue time and age of the oldest eligible request. Separate useful progress during a burst from steady-state rate.
- Add a policy overhead ablation within Metrics + limits for immediate refusal, wait/refill, and an authorized handler. Compare handler dispatch, decision latency and application; track CPU and allocations consumed by the handler. Exercise delayed and duplicate decisions, missed timer periods, revocation, delegation and unused-capacity reclamation. [Timer refill](RT-26-TIMER-REFILL-2026-11-25.md) · [Limit handlers](RT-26-LIMIT-HANDLER-SETTLEMENT-2026-11-25.md)
- Gate performance analysis on operation correctness and ledger invariants. Capacity stays held until exact settlement, no receipt is counted twice, and scope totals agree with an independent event ledger. Include a control with an invocation completing after cancellation acknowledgment, a short I/O result, and a stale receipt. A violated invariant produces a failed cell and a minimal trace. Keep such records visible.
- End with a combined workload in which a task builds or reads a buffer, processes it on a cooperative worker, then delegates I/O. Hold all six metric mixes constant for the selected configuration. Run both a representative offered load and a controlled burst. Analyze interactions with the single-resource results.

## Measurement protocol and analysis

1. Record the exact repository revision, mode/configuration digest, build flags, toolchain, Python and plotting dependencies, machine, CPU affinity and topology, kernel, allocator, filesystem/device, network topology and relevant permissions. Pin compiler optimization. Run debug configurations for correctness, and report optimized measurements separately.
2. Use a documented warm-up and reset procedure. Randomize mode order within each blocked workload/host repetition using recorded seeds. Start with a pilot, then target at least 30 independently started processes per measured cell and at least 10,000 completed observations per timed operation population when reporting p99. For rare outcomes report the count and omit unstable quantiles according to the predeclared minimum. Do not discard pauses or outliers silently. Report exclusions and failures with reasons.
3. Preserve raw or losslessly aggregated per-observation timings needed for percentiles, plus per-run outcome totals. Compute p50, p95 and p99 for the defined operation population. Bootstrap paired mode differences over independent repetitions for 95% intervals. Report absolute units and ratios. Collect throughput, CPU per useful unit, peak RSS of the runtime, allocation overhead, measurement coverage, and the resource-specific accuracy, limit and fairness results above. Compare on equivalent useful work for overhead claims.
4. Produce a reproducible measurement report with its figures. Separate native-prototype performance from production LLMLang runs. If a target, permission or feature is unavailable, include the affected workloads and fallback scope. Any overhead or overshoot threshold adopted after the pilot must be labelled and checked on separate validation runs.

## Artifacts and figure generation

Use a dedicated directory `ACCOUNTING-OVERHEAD-01/` under RT-26 for the future harness and report artifacts. Keep representative raw data in versioned JSONL or CSV and retain a manifest with source revision, command lines, machine configuration, metric IDs/units, workload IDs, input seeds, run ordering and file digests. Each run row identifies the resource, mode, provider, worker and scope configuration, offered/admitted/completed work, refusals, actual and held quantities, timings, and outcome. Unavailable or invalid measurements carry an explicit reason.

The study deliverable includes the native and LLMLang harnesses for supported slices, `summarize.py`, and a reproducible Matplotlib `plot.py`. Store a pinned environment for the scripts and provide commands from a clean checkout to regenerate tables and plots without a live service. Generate SVG and PNG figures and link them from the report. Each figure names the metric, scope, unit, series, baseline, number of runs and uncertainty. Use the same visual encoding for the three modes. Mark capability gaps and changed measurement scopes. Provide labelled logarithmic axes where needed. Do not interpolate across unavailable measurements.

| Required figure set | Contents |
| --- | --- |
| `figures/overhead-<resource>.*` | Three modes, fixed-work throughput or CPU per useful unit, and p50/p99 latency with uncertainty. |
| `figures/scaling-<resource>.*` | Mode cost across worker count and hierarchy depth, showing independent scopes versus a shared ancestor. |
| `figures/enforcement-<resource>.*` | Offered and completed work, state- or resource-specific time series, and labeled limit or fallback for each available mode. |
| `figures/detail-<resource>-*.*` | Resource-specific attribution error, memory/settlement timelines, event counts, and precision or scope plots defined above. |
| `figures/combined.*` | Total overhead and tail latency for the combined workload, with the per-resource and policy costs shown separately where attributable. |

## Execution order and completion criteria

1. Reproduce the existing read benchmark and deterministic resource controls. Extend its native harness to the three modes and collect complete fixed-work and enforcement results for logical read bytes. This calibrates the method and plot scripts.
2. Add the other resource workloads and target capability checks. Evaluate single-resource overhead, accuracy and enforcement before combining metrics. Publish the required figure sets and explicit cells for provider limitations.
3. Repeat on the production runtime when the corresponding dispatcher, scope and provider land. Start with a logical read budget after the basic executor and cancellation support. Repeat across workers and both coroutine kinds when available. [Threads plan](../../../plan-threads.md) · [Runtime and resource milestones](../../../PLAN.md#521-hierarchical-resource-accounting-and-limits-rt-26)

The performance study is complete when every resource has comparable fixed-work results for the supported modes, an enforcement result or explicit unavailable outcome, resource-specific charts, retained data and a reproducible plotting command. The report can then state the measured costs and their limits for each tested configuration.
