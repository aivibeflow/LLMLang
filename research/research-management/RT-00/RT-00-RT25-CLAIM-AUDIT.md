# RT-00 claim audit across the RT-25 allocator research partition

- **Registry study** `corpus-claim-evidence/c3,c4`
- **Experiment** [RT25-CLAIM-AUDIT-01](RT25-CLAIM-AUDIT-01/preregister.json)
- **Corpus revision** `023b7f5d98db3771dc1b29123c0821b8d3703c42`
- **Status** Complete for the defined document selection and the recorded claim inventory. Whole-corpus criteria remain open.
- **Evidence type** Exact source review and independent recalculation from archived executable observations.

## Scope and hypotheses

Allocator performance, ABI ownership and deployment suitability depend on different evidence. A compatible owner-routed C/Rust fixture can justify a bounded pairing without measuring a maintained application. A process-level RSS comparison can rank tested observations without accounting for task-owned bytes. Those distinctions affect how the allocator evidence can be carried into [PLAN §7.1](../../../PLAN.md#71-performance-and-scalability), the [allocator integration criteria](../registry/stage-7.json) and the [cross-platform criteria](../registry/stage-0.json).

The [preregistered scope](RT25-CLAIM-AUDIT-01/preregister.json) takes every direct Markdown report under [RT-25](../../runtime-and-systems/RT-25) from the pinned Git tree. It includes proposals, earlier evidence-gap reports, single-host experiments and newer cross-target observations. It uses structural warnings only as a separate observation. An inventory unit is a paragraph or table row covering one decision-relevant statement, or a closely related group with the same evidence and falsifier. The [claim annotations](RT25-CLAIM-AUDIT-01/claims.tsv) and [machine-readable ledger](RT25-CLAIM-AUDIT-01/evidence.json) bind all 44 selected units in 15 documents to exact line intervals, complete revision-qualified URLs, 27 supporting paths and affected criterion IDs.

The warning checker flags 13 documents. The [parallel LLMLang packets](../../runtime-and-systems/RT-25/RT-25-LLMLANG-PARALLEL-PACKETS.md) and [TCMalloc churn](../../runtime-and-systems/RT-25/RT-25-TCMALLOC-ALLOCATION-CHURN-2026-11-30.md) reports have zero structural warnings and contribute nine claim units. Their observations still require independent role, count, runtime profile and denominator checks. The audit records 25 units with an independent calculation against retained measurements, three with partial recalculation or an artifact-identity join, and 16 exact source readings. The last two groups preserve producer-observation or prospective-policy scope where the underlying experiment or data are unavailable.

```mermaid
flowchart LR
    T["Pinned RT-25 Git tree"] --> R["15 reports"]
    R --> W["Structural warning status"]
    R --> C["44 claim units with revision and lines"]
    C --> S["27 supporting source paths"]
    S --> A["Independent arithmetic and ownership checks"]
    S --> P["Source-only and producer-scope rulings"]
    W --> L["Claim ledger"]
    A --> L
    P --> L
```

The paths from claim units are distinct from the structural check. Only source identity, supporting observations and an independently checkable method determine which results transfer.

## Independently checked observations

| Claim population | Independent result | Evidence boundary |
| --- | --- | --- |
| Archived and fresh Linux packet cohorts | Reconstructed counts, payload bytes and weighted checksums for 100 processes per host. Each host retains ten address-cap controls. All ten match between the two runs in retained chunk count and succeed on retry. Glibc has the lowest median observed HWM at both producer counts on both hosts. | Packet time includes channel transfer and byte checks. Address-limit evidence is a Linux virtual-address exercise. Byte validation and exact hash fields come from retained process receipts. |
| Darwin system allocator | All 18 observations reproduce the two expected packet signatures. The nine paired trials give one-producer median 0.1399 million packets/s and four-producer median 0.1235 million packets/s. The wrong-provider status is 101. | Native macOS arm64 observations for one system provider and a single consuming thread. No same-host provider comparison or RSS series. |
| Concurrent address-cap placement | In 280 requests there are 28 worker-startup refusals. All 49 completed cases whose aggregate payload exceeds the nominal cap applied the cap after warm-up and had an existing virtual extent above it. The 49 split into 21 glibc, 21 modern Google TCMalloc and seven mimalloc cases. | Previously reserved virtual mappings and real resident pressure are distinct. The observation does not establish a task quota. |
| Synthetic dependency graphs | The 16 original, 48 expanded and 24 modern-wrapper process receipts all use the same traversal checksum. Median and observed range values are reconstructed by provider and phase. In the four-provider run mimalloc is lowest for live graph RSS and glibc is lowest for peak RSS. | A common result digest supplies correspondence at its measured scope. Fixture geometry and workload assumptions are pinned separately. |
| TCMalloc churn | Recomputed 392 primary processes, 425,721,856 cycles, 14 same-size/workload comparison cells and 14 separate diagnostic processes. All 98 modern Google TCMalloc primary processes show inactive per-CPU caches. gperftools has the highest median throughput in all 14 cells. The glibc trim control changes median throughput from 1.24 to 17.89 million cycles/s and median post-free RSS from 8.04 to 40.09 MiB. | Allocator cache mode, process memory and the trimming setting constrain inference. The diagnostic cannot isolate individual system calls or establish general provider rankings. |
| Executable-linked and component ownership | Both executable-linked receipts match 108 aggregate layout and wrong-component controls across three configurations. The earlier component receipt covers four profiles with 270 cases and 180 foreign refusals each. The FFI CSV reproduces all 64 direction/length/pattern digests from the exact byte formula. | FFI CSV is one saved semantic projection. Original two-build equality and refusal-event totals remain producer assertions. Component checks stop short of individual retained event traces. |
| Native parallel LLMLang packets | Independent packet checksums are 7,591,638 and 8,513,761. Both retained replays have 30 parallel, ten serial and ten refusal observations and 250 symbol resolutions. All four changed event orders are independent parallel releases. Driver and archive identities differ across builds. | Stable result, selected provider and release roles survive normalized replay. Address equality is a retained boolean, and the second-allocation refusal is a fixture control before allocator delegation. |

## Decision and reproduction boundaries

The [original two-provider workload-fit report](../../runtime-and-systems/RT-25/RT-25-WORKLOAD-FIT-RECHECK-2026-11-24.md) remains a dated gap analysis. Later experimental records add allocator routes, build variants and an LLMLang workload on Linux. They leave representative Toolchain performance, broader native target/linkage and production allocator selection open. The older lack of Rust at a historical recheck has no bearing on the present executor. The successful modern TCMalloc lock replay is bound by its retained build receipt, archived dependency lock and ELF digest; this audit did not build the ELF again.

No selected claim supplies a new normative allocator decision. The reviewed partition gives precise follow-up subjects for existing open plan work and exposes which statements need original logs or a matched platform to transfer. Stage 0 c3 and c4 stay open across the rest of the corpus and for unavailable per-claim evidence in this partition.

Run the [checker](RT25-CLAIM-AUDIT-01/check.py) in a checkout with the baseline Git objects present. The run uses Python 3.12.14 and Git 2.56.1. The output rejects a changed packet checksum and out-of-range report coordinate. It emits the complete warnings, annotations, source identities, arithmetic and comparison receipts. Hash seeds 37 and 91 reproduce identical bytes. The diagram was inspected in source. No fresh native measurement, network acquisition or hosted rendering was performed.

```sh
study=research/research-management/RT-00/RT25-CLAIM-AUDIT-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "/tmp/llmlang-rt25-claim-$seed.json" || exit 1
  cmp "$study/evidence.json" "/tmp/llmlang-rt25-claim-$seed.json" || exit 1
done
```
