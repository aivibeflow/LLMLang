# Matched JSON and SQLite timings for tracked package restart

**Study** `toolchain-workspace-recovery/c4` · **Experiment** `TRACKED-STORE-RESTART-COST-01` · **Baseline** `1a8ac7405b947119760204c0754011e14e1f59dd` · **Status** Partial · **Decision** No default store selected.

## Same tracked workload across the two durable stores

[PLAN §7.6](../../../PLAN.md#76-toolchain-server-and-semantic-development-api-rt-19) asks for candidate store and synchronization costs on the authorized workspace workload. The [tracked-import restart replay](RT-19-TRACKED-IMPORT-RESTART.md) checked one persistent store across direct HTTP and the independent MCP SDK through the maintained stdio bridge. This comparison times JSON and SQLite on that same toolchain, tracked-data, external checkout and competing-workspace sequence. The measured outcomes agree across all 16 store/front-end/history cells. [Preregistration](TRACKED-STORE-RESTART-COST-01/scope.md)

| Criterion | Independent result and check | Remaining scope |
| --- | --- | --- |
| `c4` · Benchmark candidate stores and synchronization strategies on this workload. Report authorization failures, recovery costs and untested authentication and durability conditions before recommending a configuration. | Eight matched JSON/SQLite pairs cover both frontends and both registered source fixtures. The runner verifies identical retained and fresh source, SPG and Git observations. The independent comparator rederives snapshot identities, exact fixture bodies, authorization counts and paired cost. [Raw replay](TRACKED-STORE-RESTART-COST-01/replay.json) · [comparator](TRACKED-STORE-RESTART-COST-01/compare.py) | Run both Git synchronization alternatives with these durable stores on one authorized competing-publication history. A coordinated interruption and independently authorized distinct principals remain outside this comparison. |

For each of fixtures 37 and 91, the ordinary Toolchain publishes old and fresh releases of the consumer and dependency. Each paired trial copies the same Git repository and commit objects. From an empty catalog it imports the exact old package paths, opens two workspaces and edits only one. It then repeats the ordinary old import, stops cleanly, checks out the fresh commit at the same paths, and opens the same catalog in a new process. Before refreshing it reads both retained workspaces and refuses a stale revision. An explicit ordinary import from the fresh checkout records the new package versions without rebasing either old workspace. A third daemon with an empty catalog imports the same fresh paths, reproduces both refreshed snapshots and refuses the old snapshot and workspace identifiers. The prior runner supplies the normal exact fixture operations and semantic oracle.

~~~mermaid
flowchart LR
  G["One exact Git commit pair<br/>copied into each trial"] --> M["JSON or SQLite<br/>fresh catalog"]
  M --> W["Import old releases, edit one workspace,<br/>repeat old import"]
  W --> C["Clean stop and external<br/>checkout of fresh commit"]
  C --> R["Restart retained catalog<br/>read workspaces and refuse stale edit"]
  R --> F["Explicitly import fresh releases"]
  C --> N["Separate empty-catalog process<br/>import the fresh releases"]
  F --> O["Same fresh SPG identities<br/>and independent Git verification"]
  N --> O
~~~

Each fixture has two measured pairs per frontend. Store order is balanced and the same logical CPU affinity is inherited. The direct HTTP route uses the maintained HTTP client. The stdio route uses an independent MCP Python SDK against the maintained bridge and the same HTTP daemon. The benchmark separates frontend session initialization from server readiness and each request. It excludes fixture publication, repository copying and independent Git inspection from the measured Toolchain spans.

## Observed costs

The table uses four paired observations per frontend. Each backend column shows median [minimum–maximum] in milliseconds. The paired difference is the median of the four individual `SQLite − JSON` deltas. Two sequential import RPC durations are summed within each import span. Ready times include the prior runner's 20 ms endpoint polling interval. Workspace readback includes both unchanged operational SPG and resource views. The Git checkout, separately established client session, authorization checks and independent comparator run outside the displayed import and workspace spans.

| Frontend and operation | JSON, ms | SQLite, ms | Paired difference, ms |
| --- | ---: | ---: | ---: |
| HTTP · empty daemon ready | 31.37 [20.75–76.97] | 42.96 [41.41–90.83] | +11.85 |
| HTTP · first old imports | 45.78 [26.77–62.89] | 47.43 [38.46–92.52] | +8.73 |
| HTTP · repeat old imports | 27.82 [21.65–32.27] | 30.24 [16.46–35.43] | +3.37 |
| HTTP · retained catalog ready | 31.16 [20.86–56.85] | 31.32 [20.79–45.41] | −5.63 |
| HTTP · read both retained workspaces | 26.53 [23.22–33.30] | 32.13 [22.95–85.61] | +3.56 |
| HTTP · refresh after restart | 34.20 [30.17–88.92] | 43.83 [33.25–55.66] | +11.21 |
| HTTP · fresh imports in empty process | 30.95 [25.71–107.20] | 47.08 [32.91–47.86] | +11.13 |
| MCP stdio · empty daemon ready | 31.32 [21.05–42.50] | 20.89 [20.86–41.92] | −10.45 |
| MCP stdio · first old imports | 54.78 [45.28–73.93] | 46.63 [36.42–68.88] | −5.18 |
| MCP stdio · repeat old imports | 38.87 [32.97–41.58] | 38.04 [27.53–44.26] | +0.24 |
| MCP stdio · retained catalog ready | 44.28 [24.65–55.80] | 41.81 [20.99–64.35] | +2.99 |
| MCP stdio · read both retained workspaces | 73.14 [53.03–104.60] | 84.65 [63.16–106.55] | +20.74 |
| MCP stdio · refresh after restart | 46.88 [37.04–51.00] | 58.22 [49.08–67.59] | +14.21 |
| MCP stdio · fresh imports in empty process | 48.18 [34.90–117.79] | 58.98 [36.06–65.07] | +5.14 |

![Matched JSON and SQLite startup, restart and import timings](TRACKED-STORE-RESTART-COST-01/latency.svg)

The SVG shows raw pairs on separate local scales. The summary retains all samples, including the separate checkout, reopened frontend and authorized stale-refusal costs. Store directions vary between samples and frontends, so these shared-host elapsed times cannot identify an overall faster store. The current import implementation clones, validates and stores catalog state even when the same snapshot ID is imported again. A shorter observed repeated import is not evidence that it avoids persistence. [Derived timing summary](TRACKED-STORE-RESTART-COST-01/summary.json) · [ordinary import implementation](../../../draft/src/server/lib.rs#L2578)

## Exact recovery, process and authority observations

In all 16 cells, the known old workspace revisions are 1 and 0 at their original immutable base. The old catalog has two snapshots and two workspaces before stopping. Both stores reload the exact serialized state, then retain both workspaces while adding two fresh snapshots. The separate clean daemon sees exactly the fresh two snapshots and no workspaces. Old snapshot and workspace requests there return `MissingReference`. Each Git state has 94 tracked package files. Read-only checks before and after daemon activity compare exact working-tree bytes, POSIX mode, HEAD, tree and blob identity. All compared package source and dependencies match the Git objects. Both stores preserve the same four observed release identities per fixture and the same local edit.

Every cell has three distinct daemon processes. The six ordinary invalid-credential probes per cell yield 96 HTTP 401 responses overall. They cover absent credentials on each process, an unrelated credential before restart, the prior credential after explicit rotation and the recovery credential against the separate clean daemon. The authorized client still receives the domain error `StaleRevision` for the old revision in each of 16 retained catalogs. These tests cover one configured local bearer at a time and exercise neither separate authenticated users nor per-resource grants. Endpoint and underlying state files had mode `0600` within the scratch roots.

| Catalog point | JSON main file | SQLite main file |
| --- | ---: | ---: |
| Graceful stop before restart | 32,628 B | 69,632 B |
| After restart and explicit refresh | 48,450 B | 94,208 B |
| Independent clean process after fresh import | 15,867 B | 28,672 B |

The file sizes are identical within each measured store/point, and SQLite reports an intact database in read-only `quick_check` at every recorded state. The measure excludes scratch directory, package, Git and any transient journal allocation. It records ordinary clean-stop persistence without simulating OS crash, storage failure or power loss.

## Scope of a store recommendation

The [earlier store benchmark](RT-19-PERSISTENT-STORE-BENCHMARK.md) times coordinated package publication recovery and actual prescribed process exits. The [Git strategy benchmark](RT-19-TRACKED-PACKAGE-SYNC-COST.md) compares a branch-only update and an atomic branch/receipt update with a real competing ref and a lost response after publication. The new result joins both durable backends to the ordinary tracked import fixture, using an external checkout under both frontends. It does not run either alternative Git publication strategy with a pending Toolchain record in the same scenario. The strongest common result is exact clean-restart recovery with this tracked import/refresh protocol. The storage-size and timing observations do not select a configuration for the interrupted joint publication case in [ADR-015's scope](../../../draft/adr/015-toolchain-server-semantic-api.md).

## Reproduction

Run on Linux x86-64 with the pinned server binary, CPython 3.12.14, Git 2.56.1, MCP Python SDK 1.29.0 and the existing verifier environment for the real fixture publications. The runner verifies the server digest and exact implementation and inherited fixture pins. Archived values are observations from one balanced schedule on a shared overlay filesystem with no page-cache control. The comparator independently verifies the raw role, source and authorization constraints and regenerates the table data and plot. GitHub rendering was not exercised.

```sh
study=research/toolchain-and-collaboration/RT-19/TRACKED-STORE-RESTART-COST-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$study/run.py" --server "$LLMLANG_SERVER_RESEARCH" > "$out/replay.json"
python3 -B "$study/compare.py" "$out/replay.json" --svg "$out/latency.svg" > "$out/summary.json"
```
