# Four compiled resource profiles through full delivery publication

**Study** [synthesis-candidate-comparison/c2](../registry/synthesis.json) · **Experiment** COMPILED-DELIVERIES-01 · **Updated** 2026-12-25
**Outcome** Completed comparison, negative ranking result. Exploratory executable research. No architecture or specification decision.

## Question and scope

Can any of the four [candidate vectors](CANDIDATE-COMPARISON-2026-11-25.md) be ranked first from common implementation evidence? **No.** Even for the integrated finite profiles below, no sole leader survives the registered rule. For the complete vectors, necessary observations are missing. This answers the ranking question without assuming equal capabilities or settling the separate recommendations study.

The [single-order comparison](END-TO-END-FIXED-ORDER-PUBLICATION.md) shared an interpreter and narrowed actor coverage. The [stdout comparison](ORDINARY-STDOUT-DELIVERY-COMPARISON.md) measured already built native deliveries. Neither interval enters these scores. Here each implementation takes the same [typed source](../../language-design/RT-03/PARSED-RESOURCE-PROFILES-01/workload.py) through compilation to Python bytecode, execution, Git object storage and local SQLite publication. A package must preserve **all six** labelled permutations of requests a and b and cancellation x. Sequential profiles run six supplied inputs. C3 consumes six explicitly ordered queues. Enumeration makes no prediction about real scheduler probabilities.

| Matrix profile | Executed integration in [run.py](COMPILED-DELIVERIES-01/run.py) | Unimplemented or outside the claim |
|---|---|---|
| C1 pure-first | Compiled calls replace immutable frames and materialize ordered descriptions for publication | General purity checking and external I/O adapter |
| C2 ownership | Direct calls mutate a single owner and consume outstanding leases | Static alias checks, unsafe code and native memory semantics |
| C3 isolated concurrency | A fresh worker and FIFO per permutation process messages on a private owner, then join | Process isolation, pooled actors, races between senders and fairness |
| C4 handlers | Compiled generators suspend at primitives and forward through nested calls to an explicit resuming owner handler | General effect rows, handler stacks and multiple resumptions |

The shared parser and primitives isolate these implementation choices. C3 includes thread creation, C4 includes suspension. Costs cannot be attributed to language semantics alone. The finite term “lease” means a logical resource returned or released on settlement.

## Registered comparison

The [protocol](COMPILED-DELIVERIES-01/protocol.json) pins the source and fixtures at `f25b80b649f1b15fb717574890eefde24e694e25`. Before observation, Git push and ls-remote agreed on `9c3fad80e73b862dad4097a5c665af336d47b1d8` on `work-1098-candidate-comparison-dec25`. [Raw 37](COMPILED-DELIVERIES-01/raw-37.json) and [raw 91](COMPILED-DELIVERIES-01/raw-91.json) followed at `aef7bd3497be82546a3b27560d00d8a00e88d263`. No amendments, failed sweeps, retries, discarded observations, model calls or participants.

Each replay checks 768 inputs per route before timing. Variation covers starting balance, job deltas, retention, grants, cancellation target and cleanup depths. Sorting by the five stratum fields in the protocol and cycling the 16 job pairs gives 48 inputs. Splitting by target gives two matched workloads of 24 inputs. Within each replay four balanced blocks pair all routes for each target. Seed 91 reverses block and target order. These are repeated sweeps on one host, not independent samples of applications.

~~~mermaid
flowchart LR
    A[Typed source and 24 inputs] --> B[Read, check and compile once]
    B --> C[Six executions per input]
    C --> D[Archive packet and commit selection per input]
    O[Untimed reference evaluator] --> D
    D --> E[Reopen catalog and read exact Git objects]
    E --> F[Separate direct semantic reconstruction]
~~~

Timing starts at B and ends after the last D. Bare Git and WAL setup on tmpfs, reference construction and E–F are outside. SQLite uses synchronous FULL. The size metric counts canonical packet bytes, excluding Git compression, database and host overhead. No durability, billing or production trust inference follows.

## Acceptance and independent checks

Each replay matched 18,432 ordered views across the four implementations. The runner uses the uncompiled evaluator, trace checker and archived digests. It checks reopened selections, ordered history, integrity and exact Git bytes. Separately, [audit.py](COMPILED-DELIVERIES-01/audit.py) imports no producer code. From each input and order it derives cancellation precedence, grants, underflow, writes, settlement, retained roles and the exact branch, call and cleanup journal by source location. It reconstructs source, provider, subject, action, packet hash, byte length, Git blob and tree and the sorted cohort. Raw semantic hashes bind the six views jointly. Clock readings and live readback depend on the local runner and host.

Across both seeds all eight correct control packets published. All eight changed dispositions with the same balance failed trace comparison and all eight omitted-order packets failed coverage. Only the correct selection survived in each history. The audit also rejects dropped or duplicated sweeps, stale source, substituted subject, changed control verdict, substituted semantic hash and missing end time. Synthetic equal costs tie all four. Deleting a required cost withholds ranking.

## Weight sensitivity and uncertainty

For each seed and target divide each wall time by C2 in its block and take the median of four ratios. Apply the same rule to bytes. Minimize the geometric mean with target a share and time share independently drawn from 0, ½ and 1. Complements weight target b and bytes. These hypothetical priorities have no adoption status. A ratio at most 1.05 times the minimum joins the leading tier. A sole leader must persist across both seeds and every one-block deletion. The audit checks log scores against direct products.

| Equal shares, cost relative to C2 | C1 | C2 | C3 | C4 |
|---|---:|---:|---:|---:|
| 37 | 1.006 | 1.000 | 1.139 | 1.012 |
| 91 | 1.002 | 1.000 | 1.114 | 1.014 |

Across 64 timed sweeps, 1,536 selections took 24.935338123 s summed wall time. Each route used 124,088 bytes for a and 123,992 for b per sweep. Bytes alone tie all four. At equal shares C1, C2 and C4 stay together under every deletion. With only target a and time, the full tier changes from C1/C2/C4 to C1/C2 between seeds. None of the nine combinations has a stable sole leader. [All tiers and costs](COMPILED-DELIVERIES-01/summary.json) list full then four deletions per seed, with keys ordered by a share then time share.

![Paired time ratios by seed, target and profile with four-block ranges](COMPILED-DELIVERIES-01/ranges.svg)

Ranges show observed variation, not confidence intervals. For example C3 on target a at seed 37 spans 0.930–1.332 despite a median of 1.297. Git process launch and host load can obscure execution costs. More independent hosts and a matched retained-worker workload could separate startup from sustained delivery.

## Complete-vector boundary

Against the [ten requirements](CANDIDATE-COMPARISON-2026-11-25.md#shared-comparison), these runs give one shared front end, finite semantic checks without a translation proof, one resource program and local runtime observations. They lack independent full front ends, assurance for complete pipelines, representative expressiveness tasks and target-wide runtime budgets. Simplicity reviews, agent trials, incremental edits, foreign calls, deployed security policy and evolution tests are absent. For each missing criterion separately, assigning it 10% and leaving 90% for observed costs withholds the full ranking. No missing score is set to zero. The smallest extension for incremental behavior is a common grant-policy edit through each compiled pipeline with an independent dependency oracle and cold and warm publication timing. Even that would leave the other dimensions unresolved.

## Reproduction

Use CPython 3.12.14, SQLite 3.53.1, Git 2.56.1 and Linux x86-64 with tmpfs at /dev/shm and the pinned commits available. A clean worktree repeated both runs separately from scoring. [Replay results](COMPILED-DELIVERIES-01/replay/summary.json) retain the same nine unresolved outcomes in 29.011281192 timed seconds. Fresh times and tiers may vary.

~~~sh
set -e
study=research/research-management/planning-and-synthesis/COMPILED-DELIVERIES-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/run.py" > "$out/raw-$seed.json"
done
python3 -B "$study/audit.py" "$out" > "$out/fresh.json"
python3 -B "$study/audit.py" | cmp - "$study/summary.json"
python3 -B "$study/audit.py" "$study/replay" | cmp - "$study/replay/summary.json"
python3 -B "$study/chart.py" | cmp - "$study/ranges.svg"
~~~

The archived comparisons produce no output and exit 0. The fresh audit writes JSON to fresh.json.

```research-verdict
{
  "study": "synthesis-candidate-comparison",
  "criterion": "c2",
  "protocol": {"commit": "9c3fad80e73b862dad4097a5c665af336d47b1d8", "path": "research/research-management/planning-and-synthesis/COMPILED-DELIVERIES-01/protocol.json"},
  "observations": ["research/research-management/planning-and-synthesis/COMPILED-DELIVERIES-01/raw-37.json", "research/research-management/planning-and-synthesis/COMPILED-DELIVERIES-01/raw-91.json"],
  "independent_check": "research/research-management/planning-and-synthesis/COMPILED-DELIVERIES-01/audit.py",
  "controls": "Correct packets publish. Wrong dispositions and omitted orders fail. Mutated receipts fail independent reconstruction.",
  "paired_analysis": "Two target cohorts, four paired blocks per seed, two seeds and every one-block deletion across nine weight settings.",
  "cost": "64 registered sweeps took 24935338123 ns in aggregate with no failures. Canonical bytes tie within each target.",
  "outcome": "No sole leader survives. Full-vector ranking is withheld under positive weight on any missing criterion.",
  "limitations": "Compiled finite resource profiles on one local host. Complete language implementations and common observations across all ten criteria remain unavailable."
}
```
