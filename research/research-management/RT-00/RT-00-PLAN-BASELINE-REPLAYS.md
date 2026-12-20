# RT-00 — Replay representative allocator, proof and publication studies

- **Research item** — [PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules).
- **Status** — Completed for the listed replays on Linux x86-64.
- **Baseline** — `9176a0144c43833b77511af6c1c71bdcea6d6797`.
- **Decision status** — Candidate evidence only.
- **Evidence** — Native fixture observations, checked proof replay and bounded independent checks.

## Question and method

Which representative outcomes survive a fresh execution at the plan baseline? The tests below pin the inputs and check each listed invariant. We compare exact output bytes for the proof and deterministic schedule ledgers, compare outcome fields after recording known source and environment differences for SQLite/Git, and check allocator correctness against an independent arithmetic prediction. Exact ledger equality alone cannot certify the implementation or establish a new trust policy.

The diagram shows the differing authorities for comparison. “Exact result” means the newly generated ledger matches the tracked ledger byte for byte. A semantic outcome comparison names and retains the differences. The negative controls for each claim run along its own path.

```mermaid
flowchart LR
    S["Pinned research inputs and tool binaries"] --> P["Lean and LLVM proof replays"]
    S --> G["Filesystem and SQLite/Git schedules"]
    S --> A["Native allocation and ownership transfer"]
    P --> E["Exact ledgers and refusal controls"]
    G --> C["Exact schedule coverage and named crash outcomes"]
    A --> O["Independent payload totals and address-limit retry"]
```

| Claim | Evidence and result | Limits and falsifier |
| --- | --- | --- |
| RT00-REPLAY-13 | LLVM `opt` 19.1.7 reconstructed the pinned O0/O3 modules. Lean 4.36.0 replayed all 20 checked-add theorems and the receipt matched byte for byte. The runner refused an unrelated LRAT certificate and left an unsupported `add nsw` instruction outside its profile. | Any mismatch in reconstructed IR, formula digests, theorem outcomes or refusal would invalidate this replay. It covers the admitted model and reuses its encoding. The optional prior SMT and native cross-check was outside this run. |
| RT00-REPLAY-32 | The VAC-03 proof-artifact ledger reproduced byte for byte on Lean 4.36.0 and SQLite 3.53.1. Ordinary import still accepted the archived declaration after a meaning change, while a freshly generated proof and exact closure reuse refused it. Five storage and proof controls also reproduced. | One theorem and one dependency module. The replay does not establish that arbitrary SPG source facts bind to Lean or that cached proofs survive arbitrary dependency edits. |
| RT00-REPLAY-19A | The generation-publication ledger reproduced byte for byte. All 133 schedules were accounted for independently by enumerating every binary word with the correct reader and writer counts, then checking the per-side order. Loose file replacement yielded 64 inconsistent observations in 70 schedules. With a pinned directory and retirement lease, all 21 schedules yielded a complete generation. | Missing schedules, mixed-generation success or incorrect retirements would falsify the bounded claim. The coverage check shares the per-side operation order and counts stored in the fixtures. Filesystem and lock behavior come from this Linux host. |
| RT00-REPLAY-19B | Current SQLite/Git outcomes agree for all eight process-exit cuts and seven controls, including competing writers and concurrent identical operations. The earlier byte-for-byte wrapper failed at its first fixture. The recheck isolated two differences: Git 2.56.1 replaced Git 2.52.0, and `src/impact_planning.py` had a different input digest. Both differences remain in the receipt. | Equivalent outcome rows across these input changes do not reconstruct an identical historical execution. A changed `cases` or `controls` row would falsify the present comparison. This fixture does not exercise sudden power loss or remote deployment. |
| RT00-REPLAY-25 | All 24 transfer runs on glibc, jemalloc, mimalloc and gperftools matched the independent totals. Each used one or four producers with a bounded queue of eight. In all eight address-limit runs allocation eventually refused a 4 MiB chunk and a retry after release succeeded. | The work covers one host and four exact provider libraries. It records integrity and pressure outcomes. Elapsed-time and memory-ranking comparisons were outside scope. It leaves modern Google TCMalloc, target expansion and real Toolchain workloads open. |

[Proof and publication replay receipt](PLAN-BASELINE-REPLAYS-01/replays.json) · [Current SQLite/Git raw output](PLAN-BASELINE-REPLAYS-01/rt19-sqlite.json) · [Allocator raw observations](PLAN-BASELINE-REPLAYS-01/allocator.json)

The allocator predictor groups tickets by the period of the size and byte-tag functions and computes the weighted position sum independently of transfer order. It uses the same sizes, tag constants and workload length as the Rust fixture. For one producer the prediction is 1,024 vectors, 15,161,344 payload bytes and checksum 7,861,725,308. For four it is 4,096 vectors, 60,651,856 bytes and checksum 125,339,911,956. The executable also checks every ticket and payload. Three trials per provider and producer count use shuffled order with seed 2526. The address limits are 96 and 192 MiB. Native libraries are checked by resolving the allocator functions to the expected library in the probe. The ledger retains the observed chunk counts as workload-specific pressure controls. This study makes no comparative throughput claim.

## Reproduce

The proof results were reproduced under CPython 3.12.14, SQLite 3.53.1, Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`, Debian LLVM 19.1.7 package `19.1.7-3+b1`, Git 2.56.1 and Linux 6.18.64 x86-64. The tool binary digests and archived output paths are in the replay receipt. The RT-13 fixture emits inherited tool metadata for the optional historical cross-check. Actual executable identity for this run comes from the new receipt. The SQLite/Git prototype comparison permits no differences in its named outcome sections. Exact output for the three other replays is also available at their referenced archived paths.

```sh
fixture=research/research-management/RT-00/PLAN-BASELINE-REPLAYS-01
out=$(mktemp -d "$PWD/.rt00-replays.XXXXXX")
python3 -B "$fixture/replay.py" --lean "$LEAN_436" --opt "$OPT_19" --output "$out"
cmp "$fixture/replays.json" "$out/replays.json"
```

For the allocator recheck, supply Rust 1.85.1 at `4eb161250e340c8f48f66e2b929ef4a5bed7c181` and the exact library files identified in the receipt. This run used Debian glibc `2.41-12+deb13u4`, jemalloc `5.3.0-3`, mimalloc `2.0.9+ds-2` and gperftools `2.16-1`. See the [four-provider setup](../../runtime-and-systems/RT-25/RT-25-FOUR-PROVIDER-ALLOCATOR-REPLAY-2026-11-25.md#reproduction) for the pinned library packages. Exact arm order, payload totals and retry checks can be compared across replays. Peak RSS and process environment depend on the host.

```sh
python3 -B "$fixture/allocator.py" --output "$out/allocator.json" \
  --rustc "$RUSTC_1851" --glibc "$GLIBC_LIB" --jemalloc "$JEMALLOC_LIB" \
  --mimalloc "$MIMALLOC_LIB" --gperftools "$GPERFTOOLS_LIB"
```

Q1 and Q2 pass for the named source, binary and output identities. Q3 and Q5 pass with proof claims restricted to the admitted models and executable observations restricted to the host and controls. Q4 passes for the stated archive refused cases, full paired schedules and pressure tests. An independent opcode semantics model would be required to check the LLVM encoding itself. Mermaid syntax was checked as source. The results support using these fixtures at the evidence gate. See the separate [24-document technical review](RT-00-DOCUMENT-QUEUE-REVIEW.md). The full material claim map remains open.
