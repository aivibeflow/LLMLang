# RT-25 — TCMalloc performance under concurrent allocation churn

**Research item:** RT-25 · [Performance and scalability plan](../../../PLAN.md#71-performance-and-scalability) · [RT-25 allocator research requirements](RT-25-MEMORY-ALLOCATOR-COMPATIBILITY-AND-BENCHMARKING.md)

**Status:** Bounded native experiment

**Baseline:** `4eecc2979853cb449dd296367af32594b800a14a`

**Evidence type:** Executable microbenchmark

**Updated:** 2026-11-30

## Problem and hypotheses

[Earlier RT-25 studies](RT-25-FOUR-PROVIDER-ALLOCATOR-REPLAY-2026-11-25.md) compared whole dependency-graph phases, which combine allocation with application work. [Concurrent address-space pressure](RT-25-CONCURRENT-PRESSURE-AND-SELECTION-SCOPES-2026-11-25.md) measured where allocation stops under a virtual-address cap. This experiment measures short-lived allocation throughput and resident memory with a fixed number of successful allocations. It models two possible LLMLang runtime patterns: worker-owned temporary objects and objects passed to another worker for release.

- **H1.** A TCMalloc implementation can complete more short-lived allocation cycles per second than glibc at the same worker count and size mix.
- **H2.** Changing which worker frees an object can change the ranking because the mix of cache, transfer and synchronization work changes.
- **H3.** A provider with higher throughput can retain more resident memory after release, even when the logical payload has returned to zero.

## Model, prior art and alternatives

Four providers run the same Linux C11 binary in fresh processes. glibc is the system baseline and jemalloc is a second general-purpose comparison. Debian gperftools TCMalloc Minimal 2.16 and the pinned modern Google TCMalloc build are distinct implementations. The latter uses the exact shared-library wrapper from the [earlier Google TCMalloc study](RT-25-MODERN-GOOGLE-TCMALLOC-2026-11-25.md). The probe reports whether its per-CPU caches are active inside each measured process, after warm-up. It also verifies that both public C symbols resolve to the same library. This is process-wide interposition. A handoff transfers the object between workers within that provider and preserves its deallocation ownership. [Google TCMalloc design](https://github.com/google/tcmalloc/blob/afcf25e3c76f099ca410b994c3621312d438ed10/docs/design.md) · [gperftools TCMalloc 2.16](https://github.com/gperftools/gperftools/blob/gperftools-2.16/docs/tcmalloc.html)

Each worker allocates 4,096 objects per round. The small profile cycles through 16, 32, 64, 128, 256 and 512 bytes. The mixed profile uses 64, 256, 1,024, 4,096, 8,192 and 16,384 bytes. The starting size depends on the worker index and round. Allocation writes the first byte, every 4,096-byte stride before the last byte, and the last byte. The consumer reads and checks those positions before freeing in a deterministic permutation. The stride is an object-relative offset. It does not guarantee the same physical page placement for different allocators.

```mermaid
flowchart LR
    A["Each worker allocates and touches its batch"] --> P["Barrier: all slot pointers are published"]
    P -->|Same-thread free| L["Producer checks and frees its own batch"]
    P -->|Handoff| H["Next worker in the ring checks and frees the batch"]
    L --> R["Barrier: all batches are freed"]
    H --> R
    R -->|Next round| A
```

The diagram shows the timed loop shared by both paths. The first barrier makes pointers and payload visible to the consumer. The second barrier prevents a producer from overwriting slots before deallocation ends. Both paths pay for the same barrier structure. At two workers the handoff crosses the two pinned CPUs. At four and eight workers, pairs of consecutive workers still alternate CPUs, with multiple workers assigned to each CPU.

## Experiments and method

**Fixture:** [C11 workload](TCMALLOC-CHURN-01/churn.c) · [Runner](TCMALLOC-CHURN-01/run.py) · [Raw observations and provenance](TCMALLOC-CHURN-01/observations.json) · [Chart generator](TCMALLOC-CHURN-01/plot.py)

- Each fresh process holds one diagnostic batch for a live RSS measurement, frees it, warms up for four rounds, then times 64 rounds. The runner verifies the exact `malloc` provider pathname, per-CPU mode availability for Google TCMalloc, completed cycle count and independently calculated live payload bytes. The probe verifies the bytes written by every producer.
- Wall-clock throughput counts one cycle per successfully allocated, touched, checked and freed object. The interval runs from the start barrier through the final release barrier, including handoff and synchronization. Separately, mean allocation-and-touch time divides the sum of worker wall-clock time in allocation loops by completed cycles. It excludes release and barriers, while including page touch, pointer bookkeeping and any preemption during those loops. It is not per-call `malloc` latency.
- Startup, held-batch, post-free and after-join resident set size (RSS) come from `/proc/self/smaps_rollup`. Peak RSS uses Linux's approximate `VmHWM` for the current address space. An initial instrumentation pass used `ru_maxrss`, which showed the same launcher high-water floor on all small-workload samples. The archived run uses `VmHWM` to avoid carrying that floor through `exec`. `VmHWM` and the rollup count pages differently, so a rollup observation can slightly exceed the reported peak. Post-free RSS is sampled after a 50 ms pause with idle workers still alive. RSS includes allocator metadata, thread stacks, libraries and any pages the allocator or OS retains. It cannot directly identify fragmentation or memory charged to an LLMLang task.
- Minor and major faults use process-wide `getrusage(RUSAGE_SELF)` deltas across the timed interval. A minor fault is serviced without an I/O-backed page read. The count includes all process threads and does not attribute faults to particular allocations.
- Seven shuffled trial blocks each run one fresh process per case. Each provider is tested at 1, 2, 4 and 8 workers for same-thread free and 2, 4 and 8 for handoff. One-worker handoff would duplicate the ownership relation. Linux restricts workers to CPUs 0 and 1 in round-robin order. Placement is explicit, thread scheduling and frequency remain uncontrolled.
- A separate sensitivity test runs seven shuffled pairs of the two-worker, mixed, same-thread case on glibc. One process per pair uses the default policy and one sets `GLIBC_TUNABLES=glibc.malloc.trim_threshold=-1`. The loader reports the maximum size threshold for this setting, which prevents automatic top-chunk trimming in the fixture. The setter also disables dynamic threshold adjustment. The comparison tests the combined effect of this setting. [glibc 2.41 allocator tunables](https://sourceware.org/glibc/manual/2.41/html_node/Memory-Allocation-Tunables.html) · [glibc 2.41 implementation](https://github.com/bminor/glibc/blob/glibc-2.41/malloc/malloc.c)

## Results and evidence classification

The primary comparison collected 392 processes and 425,721,856 completed allocation/release cycles. The 14 diagnostic processes are separate. Every primary sample passed the binding and workload checks. All 98 measured Google TCMalloc processes reported inactive per-CPU caches. The cgroup recorded 24 additional throttled periods during the full run, so the timings include some quota contention.

| Claim | Evidence and bounds |
| --- | --- |
| CHURN-01 | Experimental result. gperftools TCMalloc Minimal had the highest median throughput in all 14 tested workload cells. Observed ranges overlap in some cells. |
| CHURN-02 | Experimental negative result for a general modern TCMalloc speed claim. Google TCMalloc exceeded glibc's median in all seven mixed cases, but had a lower median in six of seven small cases. In the small two-worker case the medians changed order between same-thread release and handoff, with overlapping observed ranges. |
| CHURN-03 | Experimental result. Both TCMalloc variants kept about 44–45 MiB resident 50 ms after release in the two-worker mixed same-thread case, versus about 8 MiB for default glibc. |
| CHURN-04 | Experimental result. The glibc trimming diagnostic changed both throughput and resident memory. This supports a policy-sensitive explanation for much of the observed default-to-default throughput gap in that case. |

The following rates are medians of seven fresh two-worker processes per cell, in millions of completed cycles per second.

| Size classes | Release path | glibc | jemalloc | gperftools TCMalloc | Google TCMalloc |
| --- | --- | ---: | ---: | ---: | ---: |
| 16–512 B | Same thread | 41.06 | 56.03 | 113.46 | 30.15 |
| 16–512 B | Handoff | 35.84 | 41.13 | 88.88 | 38.09 |
| 64 B–16 KiB | Same thread | 1.50 | 2.92 | 22.37 | 10.32 |
| 64 B–16 KiB | Handoff | 1.21 | 2.81 | 22.20 | 10.23 |

![Four panels of throughput by size mix, release path and worker count](TCMALLOC-CHURN-01/throughput.svg)

**Figure 1.** Each point is the median of seven processes. Whiskers show the observed minimum and maximum. Marker shape and line style identify the provider. Both TCMalloc variants have lower mixed-workload throughput at eight workers than at two on the same two CPUs. The small-object cases have different ordering and sometimes wide spreads.

For the mixed, same-thread case with two workers, both workers together held 39.06 MiB of requested live payload at the diagnostic sample. The same workload produces these median allocation timing, fault and memory observations.

| Quantity | glibc | jemalloc | gperftools TCMalloc | Google TCMalloc |
| --- | ---: | ---: | ---: | ---: |
| Mean allocation and touch, ns/object | 1026.3 | 409.9 | 36.2 | 109.3 |
| Minor faults per 1,000 timed cycles | 948.50 | 120.40 | 0.04 | 0.09 |
| Live batch RSS, MiB | 40.04 | 47.58 | 44.91 | 43.54 |
| Process peak RSS, MiB | 40.02 | 201.94 | 45.08 | 43.96 |
| RSS after 50 ms with workers alive, MiB | 8.04 | 184.96 | 45.06 | 43.94 |
| RSS immediately after joining workers, MiB | 1.13 | 3.92 | 45.08 | 43.96 |

![Peak and post-free process RSS for the mixed size profile and both release paths](TCMALLOC-CHURN-01/memory.svg)

**Figure 2.** Peak and 50 ms post-free RSS for the mixed profile, with medians and full ranges. The 50 ms observations include idle worker threads. The later after-join samples in the table show why thread lifetime matters when comparing retained process memory.

### glibc trimming sensitivity

Each cell gives the median and observed range of the separate seven-process group. No major faults were observed in the primary or diagnostic processes.

| Mixed sizes, same-thread release, two workers | glibc defaults | glibc with automatic trimming disabled |
| --- | ---: | ---: |
| Million completed cycles/s | 1.24 (0.84–1.44) | 17.89 (13.35–18.71) |
| Minor faults per 1,000 cycles | 948.503 (948.503–948.503) | 0.008 (0.008–0.008) |
| RSS after 50 ms, MiB | 8.04 (8.03–8.04) | 40.09 (40.09–40.09) |

The tuned glibc group's range exceeds the observed range for Google TCMalloc in the corresponding primary case (9.70–11.48 million/s) and stays below gperftools TCMalloc (20.65–24.17 million/s). The result connects the measured speed gap to the interaction of the workload with reuse and trimming policy. The benchmark does not trace individual system calls or attribute the remaining gap to particular allocator internals.

## Limitations, decision boundary and draft impact

For LLMLang, this evidence supports comparing allocator policy alongside allocator identity. The results make short-lived, mixed-size batches a useful workload for evaluating both speed and post-release RSS. The modern wrapper should be evaluated on representative LLMLang traces with its cache mode recorded before extending this result to deployment.

This test uses deterministic batches, two size distributions and two pinned CPU cores on one Linux x86-64 guest. Four and eight workers oversubscribe those cores. The effects of provider internals, OS scheduling, page placement and shared host load are not isolated. All measured allocations are short-lived and all rounds use the same batch size. The benchmark omits mixed lifetimes, tail allocation latency, zeroed or aligned allocation, explicit trimming, sustained memory pressure, cross-process ownership, and representative Toolchain Server or compiler traces. The ranges summarize repeat-run variation and carry no statistical confidence level.

The older graph and virtual-address experiments answer separate questions. In particular, a higher process RSS after release does not imply a larger task-owned live payload or identify the cause of retention. RT-26 would need to account for logical task usage and independently characterize any process-level resident-memory control. [RT-26 hierarchical resource accounting](../RT-26/RT-26-HIERARCHICAL-RESOURCE-ACCOUNTING-AND-ENFORCEMENT.md)

No allocator default, supported per-CPU mode, or draft change is selected.

## Reproduction

**Tool versions:** Debian GCC 14.2.0-19, GNU Binutils 2.44, Bazel 9.3.0, glibc package `2.41-12+deb13u4`, jemalloc package `5.3.0-3`, CPython 3.12.14 and Matplotlib 3.10.8 with DejaVu Sans. The host was an AMD EPYC 9V74 KVM guest running Linux 6.18.57 with a cgroup allowance equivalent to two CPUs.

Rebuild the modern wrapper by following the [locked build instructions](RT-25-MODERN-GOOGLE-TCMALLOC-2026-11-25.md#reproduction). The measured wrapper matched the previously archived ELF SHA-256 `b1471ea864eebc4b21597df9a462d99e55929ea920b8a7f3aa09cbd1b3b50955`. Extract the [gperftools Debian package](https://deb.debian.org/debian/pool/main/g/google-perftools/libtcmalloc-minimal4t64_2.16-1_amd64.deb) with `dpkg-deb -x` after verifying archive SHA-256 `98fcefd2ae81bf1c332b84829e84b994b34b58f339416166b40682030d4a44e0`. Set `GOOGLE_TCMALLOC_LIB` to the built wrapper and `GPERFTOOLS_TCMALLOC_LIB` to the extracted `usr/lib/x86_64-linux-gnu/libtcmalloc_minimal.so.4`. The observations ledger records all four loaded library hashes, executable and source hashes, exact compile flags, selection seed and host settings.

```sh
fixture=research/runtime-and-systems/RT-25/TCMALLOC-CHURN-01
out=$(mktemp -d)
LC_ALL=C python3 -B "$fixture/run.py" --cpus 0 1 --trials 7 --seed 2530 \
  --glibc /lib/x86_64-linux-gnu/libc.so.6 \
  --jemalloc /lib/x86_64-linux-gnu/libjemalloc.so.2 \
  --gperftools "$GPERFTOOLS_TCMALLOC_LIB" --google "$GOOGLE_TCMALLOC_LIB" \
  --output "$out/observations.json"
LC_ALL=C MPLCONFIGDIR="$out/mpl" python3 -B "$fixture/plot.py" \
  --input "$fixture/observations.json" --output-dir "$out/charts"
cmp "$fixture/throughput.svg" "$out/charts/throughput.svg"
cmp "$fixture/memory.svg" "$out/charts/memory.svg"
```

**Expected output:** Exit zero, 392 primary samples and 14 glibc trimming diagnostic samples. At each worker count every timed process completes exactly `workers × 4,096 × 64` cycles and matches the deterministic live-payload calculation. RSS, elapsed times and cache mode can vary with the build and host. Change `--cpus` if CPU IDs 0 and 1 are unavailable. To plot fresh results, pass the new JSON as `--input` and skip the byte comparisons.

The final ledger was checked against the source digests and trial matrix. Separate native two-worker handoff smoke tests passed for all four providers. GCC's undefined-behavior sanitizer passed one local and one handoff smoke test with glibc. Both SVGs regenerated byte for byte and rendered locally. Mermaid 11.12.2 parsed the workflow. GitHub rendering and independent review are pending.
