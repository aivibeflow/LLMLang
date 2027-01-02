# RT-19 — Process recovery and publication schedules on macOS

**Research item:** RT-19, [PLAN §0.2 recovery and concurrency checks](../../../PLAN.md#02-establish-research-quality-and-decision-rules)

**Status:** Completed for the local SQLite/Git coordinator and filesystem schedule fixtures

**Outcome:** The eight process-exit cases, seven supplemental controls and all 133 reader/writer schedules agree with the archived results.

**Decision status:** No production publication or recovery policy selected

**Baseline:** `9176a0144c43833b77511af6c1c71bdcea6d6797` (main)

**Evidence type:** Fresh subprocess, SQLite, Git and filesystem replay, 2026-12-18

## Problem and method

[Process recovery](RT-19-SQLITE-GIT-PROCESS-RECOVERY-2026-11-24.md) and [publication generations](RT-19-GENERATION-PUBLICATION-2026-11-25.md) test two independent parts of the [candidate contract](RT-19-PUBLICATION-RECOVERY-CONTRACT-2026-11-25.md). This replay asks whether those exact probes reproduce on macOS. A different durable acceptance/receipt state after a process exits, two winners for the same expected generation, or a partial read under the lease policy would refute the corresponding result.

```mermaid
flowchart LR
    A["SQLite accepts snapshot and records intent"] --> G["Git publishes branch and receipt"]
    G --> J["SQLite records completed outcome"]
    A --> R["New process retries after interruption"]
    G --> R
    R --> P["Compare recovered tree, root and outcome"]
    W["Publisher switches complete generation"] --> C["Collector attempts retirement"]
    L["Reader takes lease and pins descriptor"] --> C
    L --> V["Read and compare manifest and file digests"]
```

The first fixture uses real Python subprocess exits, local SQLite and local Git repos inside temporary directories. It checks interrupted and retried acceptance, a lost reply, pre-publication Git movement and two competing submitters. The second uses deterministic interleavings of directory operations. It runs actual reads, rename, retire and advisory lock calls, without depending on thread scheduling. The wrapper extracts pinned source and reaggregates the schedule outcomes independently. The native calls and reference SHA-256 manifest rules are shared with the original studies.

## Results

The SQLite/Git comparison reproduces all eight archived states and exact recovered commit, tree and root IDs. Different requests competing for the same base yield one published result and one stale acceptance. Identical concurrent requests return the same outcome. The remaining controls verify historical receipt recovery after divergence, refusal of changed bytes under the same key, pending accepted work after Git advances, incomplete-inventory refusal and exact reconstruction by a fresh clone. The [raw ledger](DARWIN-RECOVERY-REPLAY-01/evidence.json) preserves the environment and outcome evidence.

| Publication/read policy | Schedules | Exact old | Exact new | Inconsistent | Unavailable |
| --- | ---: | ---: | ---: | ---: | ---: |
| In-place file replacement | 70 | 5 | 1 | 64 | 0 |
| Generation switch, per-file resolution | 21 | 1 | 11 | 9 | 0 |
| Pinned directory, immediate retirement | 21 | 5 | 6 | 0 | 10 |
| Pinned directory and retirement lease | 21 | 15 | 6 | 0 | 0 |

The lease deferred retirement 20 times and every deferred retirement succeeded after release. This replay supports both the generation-pinning and local retention predicates on this host. The tests enumerate declared schedules and use a cooperating collector. They impose no progress bound on a reader that holds its lease indefinitely.

## Reproduction and scope

Use CPython 3.12.12, Apple Git 2.54.0 and SQLite 3.50.4 on macOS 27.0.1 arm64. The replay records the full SQLite source ID. The compiled SQLite identity and Git/Python versions differ from the original recovery study. The outcome tables and their per-case observations are compared separately from platform metadata.

```sh
study=research/toolchain-and-collaboration/RT-19/DARWIN-RECOVERY-REPLAY-01
out=$(mktemp)
python3 -B "$study/run.py" --output "$out"
cmp "$study/evidence.json" "$out"
```

Q1–Q2 bind the fixture and environment. Q3 records real local subprocess outcomes and exhaustively enumerated schedules within the fixture. Q4 includes interrupted, conflicting, incomplete and stale cases. Q5 limits the claim to the tested coordinator and collector. The faults bracket native Git transactions and cover process failure while the host is alive. Physical power loss, interruption inside Git's ref update, external effects across repositories, network-filesystem behavior and integrated production Toolchain recovery remain unmeasured. Mermaid source was inspected as text.
