# RT-19 tracked package synchronization cost

`TRACKED-PACKAGE-SYNC-COST-01` supplies partial evidence for `toolchain-workspace-recovery/c4`. It compares two local Git publication strategies on the same package update produced by the ordinary Toolchain. The question is whether either strategy can identify the exact publication after a reply is lost and the branch subsequently moves, and what each request costs in this fixture. The experiment was scoped before execution at `6fbcc215` on baseline `fc6035976d5ed00f8f2381864bd3c953780fc447`. [Scope](TRACKED-PACKAGE-SYNC-COST-01/scope.md)

## Workload and mechanism

The fixture publishes an ordinary provider returning 42, applies a presentation rename, and publishes an ordinary provider returning 43. The rename commit is the exact expected predecessor. The immediately following provider-43 commit carries the intended snapshot and 47 tracked export members. The selected provider changes and the pinned caller still names the earlier compatible provider and required contract. A separate competing commit has the predecessor's tree and parent equal to the predecessor commit. Each trial creates a disposable local clone. The competing commit stands for an independent ref writer in that clone. [Ordinary tracked package study](../RT-24/RT-24-GIT-TRACKED-PACKAGE-RECOVERY.md)

A compare-and-swap (CAS) updates a Git ref only when it still points at the expected predecessor. The branch strategy writes the branch alone and can recover an exact matching current head. The receipt strategy updates the branch and creates a dedicated operation ref in the same local Git ref transaction. That second ref points at the exact publication and remains available across the separate branch move in this fixture. Its use in a shared system would require a defined receipt namespace, retention policy and authority. One store and a SQLite outbox remain separate design alternatives. [Protocol comparison](RT-19-TRANSACTION-RECOVERY-PROTOCOL-COMPARISON-2026-11-24.md)

```mermaid
flowchart LR
  A["Ordinary Toolchain export"] --> B["Verify exact predecessor and target commits"]
  B --> C["Branch CAS"]
  B --> D["Branch CAS and receipt in one Git ref transaction"]
  C --> E["After a lost reply, inspect current branch"]
  D --> F["After a lost reply, inspect operation receipt"]
  E --> G["A moved branch leaves the original publication unresolved"]
  F --> H["The surviving receipt identifies the original commit"]
```

The diagram follows the two recovery observations after the same successful publication. The measured branch-only client uses a current-head equality check. Other strategies that inspect additional evidence such as reflogs were outside this comparison.

## Observations

| Scenario | Initial branch | Branch only | Branch and receipt |
| --- | --- | --- | --- |
| Ordinary request | Expected provider-42 predecessor | 3/3 published | 3/3 published |
| Exit after publication and before reply | Expected provider-42 predecessor | 3/3 recovered exact target | 3/3 recovered exact target |
| Stale predecessor before request | Competing commit | 3/3 refused | 3/3 refused |
| Exit before reply, then branch moved to the competing commit | Expected provider-42 predecessor | 3/3 unresolved | 3/3 recovered exact target |

Every interrupted trial forced exit 74 after Git confirmed the write and before any response bytes. Both stale paths preserved the competing branch and no receipt appeared. The recovery requests preserved every ref. The ordinary reimport check reopened a representative published tree per strategy, enumerated each Git blob and reconciled all 47 member digests with the ordinary producer export before import. Both fresh catalogs returned `unchecked` for the same target snapshot, selected provider and retained caller edge. The fixture separately produced an ordinary `VerificationFailed` with failure kind `provider-guarantee` for an incompatible retarget. That refusal is a contract check. This local Git comparison leaves authentication and authorization testing to the ordinary workspace route. [Raw observations](TRACKED-PACKAGE-SYNC-COST-01/evidence.json)

![Local Git request timings in milliseconds plotted as circles for branch and squares for branch and receipt](TRACKED-PACKAGE-SYNC-COST-01/latency.svg)

The figure plots individual samples from the 24 timed requests. Each strategy and scenario has one excluded warmup and three measured fresh processes, with execution order alternated within cases and reversed across cases. The clock runs from Python worker launch through captured response and process exit. It covers the Git command with process startup overhead. Clone, producer work, fault injection, ref move, outside ref inspection and ordinary catalog import were outside the clock. The initial request is timed for the ordinary and stale scenarios. The fresh recovery request is timed for each interrupted scenario. Each timing distribution has three observations on one host, so the medians and extrema describe the run. [Latency checks and figure generator](TRACKED-PACKAGE-SYNC-COST-01/chart.py)

| Timed request | Branch median (min–max), ms | Branch and receipt median (min–max), ms |
| --- | ---: | ---: |
| Initial publication | 50.75 (48.66–57.41) | 51.01 (48.65–74.69) |
| Recovery after process exit | 57.16 (53.71–57.64) | 54.04 (47.90–73.04) |
| Initial request with stale parent | 57.82 (54.87–60.78) | 65.91 (58.67–68.22) |
| Recovery after the head moves | 73.32 (57.84–76.79) | 72.18 (48.31–92.59) |

## Reproduction and remaining evidence

From a checkout containing the exact RT-24 input files, select the prepared native Toolchain server from source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. Expose Boogie and Z3 using `BOOGIE` and `Z3`, with their runtime environment. The artifact records the server executable digest, Git and Python versions, solver tool fingerprints and exact fixture and package identities. The command fixes the first Python hash seed. A second execution with seed 91 checked the same disposition outcomes, file count, selected providers and retained caller edge. The repeat generated distinct snapshot and Git identities. In both package versions, the four members with changed digests were `package.json` and the verification-run dump, JSON and JSON index. The verification obligations and run records with time and run ID removed agreed. The timing table and figure use seed 37. [Seed 91 repeat](TRACKED-PACKAGE-SYNC-COST-01/replay-91.json)

```sh
study=research/toolchain-and-collaboration/RT-19/TRACKED-PACKAGE-SYNC-COST-01
PYTHONHASHSEED=37 python3 -B "$study/check.py" --checkout "$PWD" \
  --server "$LLMLANG_SERVER_RESEARCH" > /tmp/rt19-tracked-sync.json
python3 -B "$study/chart.py" --input /tmp/rt19-tracked-sync.json \
  --output /tmp/rt19-tracked-sync.svg
```

To check both retained runs and recreate the archived figure, run `python3 -B "$study/chart.py" --replay "$study/replay-91.json"`.

Criterion `toolchain-workspace-recovery/c4` remains partial. The bounded Git comparison fixes its input package and tests actual `git update-ref` behavior. The candidate JSON and SQLite stores were compared separately under the persistent workload. The outstanding test runs both stores and the Git synchronization strategies on the same ordinary authorized workspace with competing providers 43 and 44, preserving the exact request, catalog, branch and receipt outcomes after each prescribed exit. Ordinary grant and denial traces, remote authentication, cross-store coordination and physical durability are still open. No store recommendation follows from these local measurements. [Persistent store benchmark](RT-19-PERSISTENT-STORE-BENCHMARK.md)
