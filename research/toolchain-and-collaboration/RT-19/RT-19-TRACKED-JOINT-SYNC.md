# Joint benchmark of durable workspaces and tracked Git recovery

**Study** `toolchain-workspace-recovery/c4` · **Experiment** `TRACKED-JOINT-SYNC-01` · **Baseline** `ee8451e2919dfa917ed6f3fb5e605456544cc9e3` · **Disposition** Matched comparison completed for the registered local workload · **Decision** No production configuration adopted.

## Question and outcome

[PLAN §7.6](../../../PLAN.md#76-toolchain-server-and-semantic-development-api-rt-19) asks how alternative stores and synchronization strategies behave on a common workspace history. The [persistent store benchmark](RT-19-PERSISTENT-STORE-BENCHMARK.md), [Git strategy benchmark](RT-19-TRACKED-PACKAGE-SYNC-COST.md) and [ordinary tracked import restart](RT-19-TRACKED-IMPORT-RESTART.md) supplied separate denominators. This follow-up crosses the two supported durable stores and the two exact local Git strategies on one two-release tracked Git history with competing workspaces, observed Git interruption and recovery. Both stores retain acknowledged workspaces. Only the strategy that writes an operation receipt recovers the exact intended publication after a lost reply and a subsequent branch move. [Preregistration](TRACKED-JOINT-SYNC-01/scope.md)

| Criterion | Independent result | Boundary |
| --- | --- | --- |
| `c4` · Benchmark the candidate stores and synchronization strategies on this workload. Report authorization failures, recovery costs and untested authentication and durability conditions before recommending a configuration. | 64 matched local histories cross JSON and SQLite, the two Git strategies, both maintained test frontends, two exact source fixtures and four normal/refusal/interruption scenarios. Ordinary Git and native-process cuts, initial and recovery costs, matched fresh catalogs and 384 real local HTTP 401 outcomes are retained. [Raw replay](TRACKED-JOINT-SYNC-01/replay-37.json.gz) · [independent comparison](TRACKED-JOINT-SYNC-01/compare.py) | The result supports a conditional local Git recommendation. The separate competing-workspace and permission criterion `c3`, integrated production coordination, multiple authenticated principals and physical durability require their own evidence. |

## What was compared

The unchanged earlier ordinary publisher produces both valid versions of the consumer and independently pinned dependency. One exact Git commit history per fixture supplies all cells. Each trial opens two old-base workspaces and makes the same authorized edit to one. That acknowledged draft remains distinct from the already published target snapshot the Git worker attempts to select. The normal catalog and Git repository remain separate resources. The experiment harness coordinates sequences around real operations without introducing a unified durable journal.

The Git worker is the exact prior comparison script. Branch-only publication requests a compare-and-swap of the branch with the precise expected parent. The branch-and-receipt variant also creates an exact operation reference, in the same Git ref transaction. Its recovery names that receipt. The original worker's receipt ref is isolated separately for every cell. The branch-only worker instead looks at the current branch. The competing advance is one valid child of the target commit whose tree contains the exact old release. It supplies a distinct branch commit, with the two original releases providing the full tracked source cohort.

~~~mermaid
sequenceDiagram
  participant W as Native Toolchain and durable catalog
  participant G as Exact Git ref worker
  participant R as Separate recovery worker
  participant C as Independent clean catalog
  W->>W: Import old snapshots and acknowledge one local edit
  G->>G: Select target with branch CAS or branch and receipt
  G--xG: Exit after ref write before response on cut cases
  W--xW: Idle daemon SIGKILL after acknowledged edit on cut cases
  Note over G,R: Optional independent writer advances branch
  R->>G: Read exact branch or receipt
  W->>W: Restart, retain both old workspaces and import actual head
  R->>W: Exact selected target in separate checkout if receipt resolves
  W->>C: Compare actual tracked tree and any receipt-selected target
~~~

The recovery worker runs in a new process after the relevant Git cut and optional branch movement, before the native catalog readiness and import observations. It does not change the Git refs. The normal Git and Toolchain operation boundaries are measured separately. In the interrupted variants the Git worker actually exits 74 after verifying its write and before sending any response bytes. Only then does the harness kill the idle native daemon. No daemon interruption during a native commit, storage write or open durable transaction is exercised.

Normal application access uses the maintained bundled direct HTTP client or the independent MCP SDK through the maintained stdio bridge. The exact publisher, initial catalog, restarted catalog and independent clean comparator use separately configured loopback credentials. The stale workspace demonstration uses a valid new local token. Both OS-level Git operations and the competing advance run under the fixture coordinator's trusted local permissions.

## Recovery and elapsed observations

| Scenario, per strategy | Branch only | Atomic branch and receipt |
| --- | --- | --- |
| Ordinary publication | Eight writes accepted, later lookup recovers exact current target | Eight writes accepted, later lookup recovers exact target |
| Lost reply, branch unchanged | Eight actual exit-74 cuts, eight recoveries | Eight actual exit-74 cuts, eight recoveries |
| Stale Git predecessor | Eight Git refusals preserving competitor and receipt absence | Eight Git refusals preserving competitor and receipt absence |
| Lost reply, branch then moved | Eight actual exit-74 cuts, eight unresolved lookups | Eight actual exit-74 cuts, eight exact recoveries from receipt |

Across 32 paired cut cells the native daemon also stops via SIGKILL. Every restarted catalog retains both old workspace revisions and source/pins. After an independent branch move, every cell imports the actual branch's old release tree. In the receipt strategy's eight moved-head recoveries an independently materialized checkout resolves the receipt-selected target, and a separate empty native catalog checks those exact fresh snapshots. None of the eight unresolved branch-only instances imports the target using the expected fixture identity. All 64 fresh comparator processes see the expected current tracked source and refuse the prior draft workspace identity. All 16 stale Git applications leave the competing ref untouched. All 64 authenticated stale workspace operations refuse. Every catalog observation has no pending production record at the observed cut, and each local invalid/missing/retired bearer returns HTTP 401. [Derived outcome matrix](TRACKED-JOINT-SYNC-01/summary.json)

Each strategy column below summarizes eight observations across both exact fixtures, both durable stores and both frontends, with execution order balanced. The table uses median [minimum–maximum] in milliseconds. A Git action includes a fresh worker launch and exact publication, refusal or cut. Git lookup is a separate fresh worker request, so its time describes an unresolved lookup or a returned recovery as labeled. It does not include branch movement, workspace reload or subsequent validations.

| Span | Branch only, ms | Branch and receipt, ms |
| --- | ---: | ---: |
| Ordinary initial Git action | 61.97 [53.85–96.64] | 60.89 [56.67–116.70] |
| Initial action with stale predecessor | 59.73 [53.67–78.85] | 58.44 [55.16–75.29] |
| Git lookup after loss, unchanged head | 57.11 [55.01–65.20] | 57.09 [52.30–75.80] |
| Git lookup after loss and head move | 56.49 [54.59–99.20] | 58.39 [50.73–94.84] |
| Native daemon ready after loss and head move | 21.10 [20.77–51.16] | 21.01 [20.79–41.38] |
| Read both old workspaces after loss and head move | 46.98 [22.16–132.33] | 48.13 [20.72–112.06] |

![Paired lookup and daemon restart durations for moved-head cases](TRACKED-JOINT-SYNC-01/moved-recovery.svg)

The moving-head receipt case also pays for independently materializing the exact recovered commit and importing it separately. The measured import and verification span on that checkout is 82.13 [61.81–220.78] ms in the retained catalog and 82.15 [59.75–203.08] ms in the separate clean catalog. Those spans include normal import RPCs, exact SPG checks and Git source readbacks. Detached checkout creation is outside them. The raw ledger retains each individual matched trace and the comparator reports paired changes. The timing overlap and mixed pair differences do not establish a general latency ranking. In the moved-head case, retained-workspace readback medians for JSON and SQLite are 45.39 and 46.98 ms with branch-only lookup, and 53.69 and 39.54 ms with the receipt. These are four matched store pairs per strategy, with both frontends and both source fixtures. The paired SQLite-minus-JSON medians are +10.10 and −4.54 ms respectively. The daemon ready span includes polling at 20 ms.

## Conditional local choice and remaining evidence

For a local checked publication that must identify the exact intended commit after a later branch move, prefer the atomic branch-and-receipt transaction within this tested profile. Its advantage is that the separate retained receipt supplies identity while the main ref points elsewhere. The branch-only method's current-head read ceases to be sufficient for this recovery question. This recommendation requires a kept receipt namespace with appropriate writer and reader permissions. Different ref mechanisms or retention policies need dedicated tests. Either supported local persistent store preserves the acknowledged draft in the tested idle process-stop scenario. The observed timings and the [paired tracked store measurements](RT-19-TRACKED-STORE-RESTART-COST.md) do not select a default durable store across workloads.

The fixture authority can perform local Git ref transactions and application bearer rotation. The study does not establish how a production Toolchain package admission policy binds that Git authority, an external path scope or multiple principals. It does not interrupt an in-flight catalog write, implement a cross-system transaction or test device durability. [ADR-015](../../../draft/adr/015-toolchain-server-semantic-api.md) and the `c3` workflow gate remain unchanged.

## Reproduction

Use Linux x86-64, CPython 3.12.14, Git 2.56.1, MCP SDK 1.29.0, and the exact pinned server plus ordinary verifier environment for fixture publication. The successful measured replay uses RAM-backed workspace scratch and holds the producer and clients on one logical CPU. An initial overlay run stopped on the Git cut assertion and did not capture its cause. The subsequent measured run retained the same named case order and completed all cells. The JSON archive contains no tokens. Regenerated report aggregates and SVG are independently checked against exact fixture input, ref, source and authority evidence. Durations do not represent disk or remote deployment. GitHub SVG rendering was outside validation.

```sh
study=research/toolchain-and-collaboration/RT-19/TRACKED-JOINT-SYNC-01
ram=$(mktemp -d /dev/shm/rt19-joint.XXXXXX)
out=$(mktemp -d)
set -o pipefail
TMPDIR="$ram" PYTHONHASHSEED=37 python3 -B "$study/run.py" --server "$LLMLANG_SERVER_RESEARCH" \
  | gzip -n > "$out/replay-37.json.gz"
python3 -B "$study/compare.py" "$out/replay-37.json.gz" --svg "$out/moved-recovery.svg" > "$out/summary.json"
rmdir "$ram"
```
