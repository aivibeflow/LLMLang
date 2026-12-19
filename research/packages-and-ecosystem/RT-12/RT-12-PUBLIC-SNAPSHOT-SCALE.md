# RT-12 — Persistent snapshot packaging at three workload sizes

PLAN §§7.1 and 7.2.1 ask how an immutable content store, public snapshot API and portable package archive behave as workload size grows. This benchmark extends the [persistent snapshot replay](RT-12-PUBLIC-SNAPSHOT-REPLAY-2026-11-25.md). It compares the existing SQLite WAL adapter and a separate in-memory provider through the same public metadata, dependency iterator and object stream API. It varies the memory sorting budget and verifies a different physical ZIP codec against the same exact closure.

Each fixture is a rooted star of 16, 128 or 1,024 immutable objects, with one required edge per leaf. Objects contain 1 KiB of bytes. Half are deterministic pseudorandom blocks, and half contain a short unique prefix followed by zeros. The exact fixture generation and shuffle seed are 333. Each archive is built with a 32- or 4,096-record sorting budget and a separate 64 KiB SQLite spool cache setting. There are five fresh processes per configuration, for 60 samples. SQLite prepares a new task-local database through public insertion. The application worker and database are fresh, with operating system page caches left active.

```mermaid
flowchart LR
    M["In-memory provider"] --> P["Leased public snapshot reads"]
    S["SQLite WAL provider"] --> P
    P --> A["Canonical index and stored ZIP"]
    A --> D["Repack unchanged members with DEFLATE"]
    A --> V["Verify archive, membership and payload hashes"]
    D --> V
```

The archive assembly timer starts at the request to the public Provider and ends when the archive is ready. Separate stages measure provider preparation, verification, repacking and verification of the repacked bytes. The pinned package archive writer emits stored ZIP. The repacker uses the default DEFLATE level of the pinned zlib. Both physical layouts are compared against the same logical manifest, object inventory and independently recomputed payload hashes.

## Results

Exact stored and DEFLATE artifact digests are equal across providers and sorting budgets within each codec and size. The two different codecs produce different physical digests. All archives pass both the package verifier and the separate ZIP member/hash audit. The public API does one metadata read, one dependency-iterator read and one stream per object, totaling 1,024 payload bytes per object. Each stream closes. The prior concurrent recheck also verifies isolation of a leased reader and behavior under a writer append. The benchmark observes preparation and read/write phases sequentially.

| Objects | SQLite assembly, medians for budgets 32 / 4,096 | Stored archive bytes | DEFLATE archive bytes | SQLite verified DEFLATE, median at budget 4,096 |
| --- | ---: | ---: | ---: | ---: |
| 16 | 10.3 / 11.3 ms | 26,752 | 15,128 | 6.8 ms |
| 128 | 35.4 / 35.1 ms | 207,744 | 113,322 | 24.1 ms |
| 1,024 | 269.2 / 256.9 ms | 1,655,680 | 898,718 | 172.3 ms |

With 1,024 objects and budget 4,096, the in-memory assembly median is 212.5 ms. SQLite spends a separate 3.45 s median preparing the fixture with one public insertion per object. The worker peak RSS, including fixture data and all operations, is 25.0 MiB median for SQLite at budget 32 and 25.3 MiB at 4,096. The DEFLATE repack takes 82.8 ms median on the 1,024-object SQLite configuration at the larger budget and saves 45.7% of stored archive bytes. The benefit applies to the tested content mix. It will change with entropy, network bandwidth, distribution codec support and the authority rules for alternate physical archives.

![Assembly times and exact stored versus compressed archive size by object count](PUBLIC-SNAPSHOT-SCALE-01/results.svg)

Points represent medians. Error bars span observed minimum to maximum per five-process configuration. Both vertical axes are logarithmic. Exact archive sizes have no error bars because all samples at the same size and codec agree byte for byte. The [raw ledger](PUBLIC-SNAPSHOT-SCALE-01/evidence.json) includes every duration, RSS observation, cutoff, archive size and public operation count.

For this fixture, 4,096 records is a candidate upper budget for read-heavy assembly of about 1,000 similar objects under sufficient memory. Keep a bounded spill fallback for lower memory budgets or larger closures. The 16-object timings give no basis to prefer the larger budget for small inputs. Consider the compressed distribution path for this payload mix when saving about 0.76 MB per 1,024 objects is worth the measured local repack cost and current publication authority covers the compressed bytes. Random lookups benefit from a separate published index and block-local reads. The [codec and lookup comparison](RT-12-INDEX-COMPRESSION-2026-11-25.md) evaluates raw, whole compressed and block compressed indexes. The [multi-provider retrieval fixture](RT-12-MULTI-PROVIDER-RETRIEVAL-2026-11-25.md) repeats its exact integrity and fallback verdicts. These results give testable threshold candidates for the fixture. Remote throughput, production workloads, cache eviction and multi-tenant service levels remain open.

## Reproduction

Use CPython 3.12.14, SQLite 3.53.1, zlib 1.3.2 and Matplotlib 3.10.8. The measured host is Linux 6.18.64 x86-64 with an Intel Xeon Platinum 8370C and CPU affinity 4. Other research builds shared the host. The [runner](PUBLIC-SNAPSHOT-SCALE-01/run.py) records source digests and all measurement settings. Reproductions should agree on content and artifact digests with the same versions. Timing and RSS vary. The diagram was checked against the tested data paths and the figure parsed as SVG. GitHub rendering remains unverified.

```sh
fixture=research/packages-and-ecosystem/RT-12/PUBLIC-SNAPSHOT-SCALE-01
PYTHONHASHSEED=7 taskset -c 4 python3 -B "$fixture/run.py" > snapshot-scale.json
python3 -B "$fixture/chart.py" snapshot-scale.json results.svg
```
