# RT-25 — Concurrent allocation replay on macOS arm64

**Research item:** RT-25, [PLAN §0.2 parallel workload replay](../../../PLAN.md#02-establish-research-quality-and-decision-rules)

**Status:** Completed for the macOS producer/consumer fixture and its system provider

**Outcome:** The bounded workload preserves packet identity and payload checks across both producer counts. Four producers give lower observed packet throughput on this host.

**Decision status:** No allocator selected

**Baseline:** `9176a0144c43833b77511af6c1c71bdcea6d6797` (main)

**Evidence type:** Native executable replay, 2026-12-18

## Question and design

The [Linux concurrent allocator comparison](RT-25-ALLOCATOR-CONCURRENT-AND-ADDRESS-LIMIT-2026-11-25.md) runs a bounded cross-thread packet workload and separately measures address-space pressure. Can another host execute the same packet allocation and cross-thread release loop with the platform's default provider? Does adding producers increase packet throughput in this fixture? A provider mismatch, dropped or repeated packet, payload mismatch or checksum disagreement falsifies workload correspondence. Throughput is measured per completed packet so the different operation counts remain visible.

```mermaid
flowchart LR
    P["1 or 4 producers: allocate and fill 1,024 packets each"] --> Q["Bounded channel: 8 queued packets"]
    Q --> C["Single consumer: validate identity and bytes"]
    C --> F["Release each packet with the process provider"]
    F --> J["Join every producer; record elapsed time"]
```

The adapted runner reads the original Rust sources from the pinned Git tree. It preserves the timed producer/consumer loop, count, size and checksum rules. The macOS adapter tests the image owning each of the five C symbols using `dladdr`. It compares the image name directly because macOS system libraries can be in the dyld shared cache. Linux `/proc` memory sampling, CPU affinity and process address-space pressure are outside the native replay. Both profiles use Rust `System`; the five bindings resolve to `/usr/lib/system/libsystem_malloc.dylib`.

## Methods and results

Use Rust 1.85.1 (LLVM 19.1.7) with edition 2021, `-O` and warnings denied on an Apple M4 Pro with macOS 27.0.1 arm64. The runner clears inherited allocator overrides and uses nine paired trial blocks with a seeded per-block order, one fresh process per cell. Every process checks all packet bytes in one consuming thread. A separate integer oracle computes the count, payload and checksum from each packet's ordinal. The deliberately wrong expected provider is refused before spawning a producer.

| Producers | Completed packets/process | Requested payload bytes/process | Weighted checksum | Median million packets/s | Observed range |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1,024 | 15,161,344 | 7,861,725,308 | 0.1399 | 0.1396–0.1434 |
| 4 | 4,096 | 60,651,856 | 125,339,911,956 | 0.1235 | 0.1195–0.1244 |

![RT-25 macOS throughput by producer count](DARWIN-CONCURRENT-01/throughput.png)

Lines connect the two fresh processes in each randomized block. Diamonds show the two sample medians. All 18 samples agree with the oracle. The single consumer validates bytes and frees packets, so the measured rates combine allocations, producer execution, bounded channel transfers, checking, release and joining. The sample does not isolate an allocator-only cost or establish why the four-producer configuration is slower. The observed ranges are descriptive and the experiment supplies no confidence interval.

## Reproduction and limits

The [runner](DARWIN-CONCURRENT-01/run.py) preserves the exact source and adapter SHA-256 digests, compiler flags, seed and provider check. The [raw observations](DARWIN-CONCURRENT-01/observations.json) contain every elapsed time and the provider rejection. The chart renders with Matplotlib 3.9.4.

```sh
study=research/runtime-and-systems/RT-25/DARWIN-CONCURRENT-01
out=$(mktemp -d)
python3 -B "$study/run.py" --rustc /path/to/rustc-1.85.1 > "$out/observations.json"
MPLBACKEND=Agg python3 -B "$study/plot.py" "$out/observations.json" "$out/throughput.png"
```

Q1–Q2 pin the workload and host and describe the measurement. Q3 records a bounded native result and independent packet oracle. Q4 includes refusal of the wrong provider and checks every packet. Q5 keeps selection open. This study adds a second platform for functional packet workload correspondence. It does not compare providers on macOS, rerun matched pinned-CPU Linux timing, measure resident memory, or qualify a representative end-to-end LLMLang workload. Those trade-offs need a workload whose runtime, graph processing and allocation cost can be measured separately. Mermaid source was inspected as text.
