# RT-25 — Native allocator replays across host and link boundaries

This study extends PLAN §§0.2 and 7.1 after the [four-provider baseline](../../research-management/RT-00/RT-00-PLAN-BASELINE-REPLAYS.md). It checks thread ownership transfer with the five exact dynamic Linux libraries and exercises scoped allocation and release in three executable-linked configurations. The [macOS arm64 replay](RT-25-DARWIN-CONCURRENT-REPLAY-2026-12-18.md) supplies a distinct platform observation. Portability across arbitrary client allocators remains a per-owner interface requirement.

```mermaid
flowchart LR
    A["Dynamic provider selected before process startup"] --> Q["Concurrent ownership transfer and exact byte checks"]
    B["Executable-linked mimalloc"] --> E["Inspect Rust, public C and component ownership"]
    E --> X["Refuse a wrong component before freeing"]
    Q --> P["Separate address-limit and retry control"]
```

All dynamic allocation symbols are checked against the intended library before the workload starts. In the executable-linked configurations, the probe checks symbol ownership, initialization and prefix preservation. An independent oracle recomputes the expected per-block checksums.

## Dynamic replay on Linux

Rebuilding Google TCMalloc from commit `afcf25e3c76f099ca410b994c3621312d438ed10` with the exact Bazel 9.3.0 configuration produced the archived ELF SHA-256 `b1471ea864eebc4b21597df9a462d99e55929ea920b8a7f3aa09cbd1b3b50955`. All five runtime library hashes match the original records. The 100 fresh processes reproduce the exact ordered count, payload bytes and checksum for the one- and four-producer workloads. All ten address-limited processes reached a recoverable allocation refusal and succeeded after releasing retained allocations. Retained chunk counts match the original run. Peak memory measurements vary.

| Provider | Median µs per checked packet, 1 / 4 producers | Median process HWM in MiB, 1 / 4 producers |
| --- | ---: | ---: |
| glibc | 20.94 / 23.43 | 1.48 / 2.08 |
| jemalloc | 20.77 / 26.06 | 3.78 / 5.72 |
| mimalloc | 18.89 / 24.03 | 1.93 / 3.38 |
| gperftools TCMalloc minimal | 19.02 / 23.76 | 6.51 / 7.37 |
| Google TCMalloc | 22.38 / 22.42 | 5.12 / 5.87 |

![Paired workload profiles by allocator with recorded time and memory variability](ALLOCATOR-HOST-LINK-REPLAY-01/concurrent.png)

The [raw Linux ledger](ALLOCATOR-HOST-LINK-REPLAY-01/concurrent.json) records each process, seed, duration and observed memory. The chart shows median and p10–p90 per ten-process profile. The timer includes checking every transferred byte. The values reflect an Intel Xeon Platinum 8370C with Linux 6.18.64, two allowed CPUs and other workloads sharing the host. The relative ordering of some timing medians changes from the archived AMD run. The memory observations preserve the lowest glibc median for both producer counts in both recorded systems. The timing evidence supports keeping the platform default in this mixed packet fixture pending application-specific measurements.

## Executable-linked configurations

The same [static selection probe](RT-25-STATIC-ALLOCATOR-SELECTION-2026-11-25.md) was rebuilt against Debian mimalloc 3.7.2+ds when the 3.7.1 archive was unavailable at the tested mirror. Source and ELF identities change. The ordered observations match all three prior profiles and all 108 layout controls. A named Rust global allocator redirects the Rust observations and leaves direct public C allocation on glibc. The executable-linked override redirects both observed Rust and C allocation routes. Explicit component ownership handles the same 108 wrong-component release refusals. The 2.0.9 alignment refusal also reproduces exactly. [Static ledger](ALLOCATOR-HOST-LINK-REPLAY-01/static.json)

For the observed integration boundary, an explicit component allocator is suitable when the component exposes its own release path and native ownership is checked before access. Use a process-wide override only where the deployment actually controls link order and the allocator contract at all observed boundaries. This comparison covers shared-library Linux interposition, executable-linked Linux allocation with dynamic glibc, and the separate archived macOS system profile. Fully static libc, additional target/link combinations, application-level performance during concurrent pressure, and production Toolchain allocator selection remain open.

## Reproduction

Use the [modern Google TCMalloc build procedure](RT-25-MODERN-GOOGLE-TCMALLOC-2026-11-25.md), the five pinned libraries and the [concurrent runner and chart commands](RT-25-ALLOCATOR-CONCURRENT-AND-ADDRESS-LIMIT-2026-11-25.md). Run with Rust 1.85.1, CPython 3.12.14, GCC 14.2.0 and Matplotlib 3.10.8. Keep the same processor affinity for a matched replay on this host. For the static fixture use CMake 3.31.6 and the existing command with Debian source file `mimalloc_3.7.2+ds.orig.tar.xz`, SHA-256 `9f8a5c6d00f5dc5cd288079c1b86bbdf307f7b826f1ac06c63d283644364f0aa`. The earlier 2.0.9 source hash stays pinned. Mermaid rendering on GitHub remains unverified.
