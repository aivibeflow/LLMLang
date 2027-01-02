# RT-36 — Exact premise impact across multiple consumers

- **Study:** `conditional-proof-authority`, criterion `c2` (partial evidence only).
- **Experiment:** `PREMISE-IMPACT-01`.
- **Baseline:** `153976c60f209f761da543f3a8b7e3e3760287f9`.
- **Status:** Finite model measured. The required production publication check is open.

## Question and scope

Given a known change to a proof receipt or its authorization, can an incremental checker update all affected consumers without discarding unrelated evidence? We compare a reverse-dependency invalidator with a fresh policy verdict given the same abstract statuses. The exact first edge, second edge and shared leaf identities are the archived roles in the [two-edge RT-32 experiment](../RT-32/RT-32-TWO-EDGE-PREMISE-AUTHORITY.md). The additional consumers, independent leaf and every authority transition are synthetic. Local proof status is held fixed: the study changes the applicability of its premises, not the truth of the implication.

```mermaid
flowchart LR
  T["Two-edge consumer"] --> A["First required occurrence"]
  T --> B["Second required occurrence"]
  F["First-only projection"] --> A
  A --> X["Shared leaf"]
  B --> X
  C["Unrelated control consumer"] --> D["Independent edge"]
  D --> Y["Independent leaf"]
```

Arrows point from consumers to what they require. A change at the shared leaf traverses the reverse arrows and reaches both related consumers. A change to the second occurrence must not reach the first-only projection or the unrelated control. This graph is illustrative of this finite fixture, not a production dependency topology.

## Protocol and independent comparison

The [protocol](PREMISE-IMPACT-01/protocol.json) was published at `f41006148b31f0459714e89ce97c1029faed4504`. The first hosted attempt exported no observations because `structuredClone` was not available. The portability amendment at `77706871b9023794adf72af89e38332af3627318` replaced the copy operation and made the alias control explicit; the cohort and decision rule did not change. The complete roster was rerun after that amendment.

Every one of five exact positions can be current, missing, stale, disputed or withdrawn. For every initial state, replace every position with each of those five statuses. The [candidate](PREMISE-IMPACT-01/evaluate.mjs) uses memoized forward closure and reverse reachability to invalidate the cache; the [independent audit](PREMISE-IMPACT-01/audit.mjs) uses a flattened table of each consumer's required positions and recomputes its masks from scratch. The closed-only display mask is the publication-eligible mask; the conditional-draft display includes all fixed local theorems. Neither grants publication when any required premise is unavailable or its authority has been withdrawn. Separate masks preserve missing, stale and disputed evidence versus withdrawn authorization, so withdrawal by itself does not turn a checked statement into a mathematical failure.

The [raw rows](PREMISE-IMPACT-01/rows.txt) encode all warm transitions, one line per initial state. A line contains 25 three-character words, ordered by receipt position and replacement status. Each word encodes six three-bit masks, least-significant bits first: eligible for publication, missing, stale, disputed, withdrawn, and recomputed. The three bits distinguish the two-edge consumer, first-only projection and unrelated control. The published [summary](PREMISE-IMPACT-01/summary.json) is recomputed from these semantics and checked for each raw cell. The evidence contains no production permission changes or actual publication writes.

## Observations

| Observation | Result |
| --- | ---: |
| Initial catalog states | 3,125 |
| Single-position transitions compared | 78,125 |
| Changed / unchanged transitions | 62,500 / 15,625 |
| Candidate/fresh verdict or impact differences | 0 |
| Warm recomputed consumer decisions | 87,500 |
| Fresh consumer decisions for the same roster | 234,375 |
| Closed publication-eligible decisions, across all transitions and consumers | 6,875 |

All verdict and influence masks agree. For the fixed topology, changing any given position occurs 12,500 times. The impact fan-outs in role order are 2, 1, 2, 1, 1, giving 87,500 recomputations. For publication eligibility, the two-edge consumer requires three current positions, and the other two each require two. The independent tally is `78,125 × (1/125 + 1/25 + 1/25) = 6,875`. These are counts of decisions, not latency, throughput or deployment performance.

Both predeclared controls produce falsely eligible results. Deleting the reverse edge from the shared leaf to the first occurrence leaves the first-only projection eligible after that leaf is withdrawn (observed bit mask 6, correct 4). Replacing the second exact scope with the first scope leaves the two-edge consumer eligible when only its second receipt goes stale (observed 7, correct 6). The unrelated consumer remains eligible in both controls. Recomputing everything avoids the first defect but would not fix conflating scope identities; exact input binding and complete dependency discovery are separate obligations.

## Replay and remaining criterion

Use a JavaScript runtime with ES modules, for example Node.js:

```sh
node research/formal-verification/RT-36/PREMISE-IMPACT-01/replay.mjs
```

The command checks role identities against the archived receipt, reruns all transitions, compares the archived rows byte-for-byte and prints the computed summary. Supplying one output pathname writes fresh rows there. The candidate and independent audit were run in the hosted JavaScript environment directly from their pinned Git versions. The command-line wrapper was not run in a separate terminal. No Toolchain, Lean, external solver, native code or authority API was invoked by this experiment.

Full recomputation is simpler to justify on small graphs; selective recomputation has a smaller affected frontier here but depends on complete reverse edges and exact scopes. This replay does not establish that a live Toolchain discovers all those edges, maps real receipts to the five statuses, checks competing publication policies atomically, authenticates issuer withdrawal, or handles overlapping changes. Leave [criterion c2](../../research-management/registry/stage-2.json) open. The next discriminating check is an ordinary multi-consumer publication on a real issuer route, comparing fresh and incremental admission while withdrawing one shared leaf or rotating one occurrence, with an unrelated consumer and historical receipt retained as controls.
