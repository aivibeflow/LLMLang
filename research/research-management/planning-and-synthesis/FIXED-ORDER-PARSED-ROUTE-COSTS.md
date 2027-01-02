# Costs of fixed-order routes on one typed resource workload

- **Registry study ID:** [`synthesis-candidate-comparison`](../registry/synthesis.json)
- **Research item:** Synthesis §6.5, `FIXED-ORDER-PARSED-COST-01`
- **Status:** Completed for the fixed-order parsed fragment and two measured boundaries
- **Outcome:** Conditional, no integrated candidate rank
- **Decision status:** No decision requested
- **Baseline:** `2c4fecc94ca989f2fc2994f4e8e3df7f38f589f0`, PR #1090
- **Evidence type:** Executable controlled comparison and sensitivity analysis
- **Updated:** 2026-12-20
- **Normative boundary:** Exploratory only

## Problem and hypotheses

The [common parsed profile comparison](PARSED-PROFILE-PUBLICATION-COMPARISON.md) checks one typed source from execution through a local publication gate but leaves timing and allocation unmeasured. The [candidate assessment](CANDIDATE-COMPARISON-2026-11-25.md) calls for comparable integrated workloads and approved scoring criteria. This follow-up tests whether the three fixed-order execution routes differ after holding all 768 typed resource cases, observed effects, settlement and delivered order fixed. It compares the interpreter alone and the interpreter through the same canonical publication packet encoder. It also tests whether the result can distinguish routes when the measurement priorities or missing dimensions vary.

A route participates in a cost comparison only after its exact full observations match the independent reference in the specified scope. The hypothesis that any one exposed route is cheaper depends on the clock, peak heap measure and chosen boundary. The hypothesis that the fixture directly ranks complete language designs would require common implemented routes and evidence across the remaining criteria.

## Completion criteria and evidence

| Criterion and observable test | Expected outcome or falsifier | Observed result and scope | Evidence and independent check | Remaining work |
| --- | --- | --- | --- | --- |
| c1 · Four candidate vectors have explicit evidence requirements for ten criteria. | Existing reports preserve the bounded and unmeasured categories. | Prior evidence remains applicable to its original scope. | [Candidate comparison](CANDIDATE-COMPARISON-2026-11-25.md) and [common parsed publication](PARSED-PROFILE-PUBLICATION-COMPARISON.md) | No new c1 claim. |
| c2 · Pin workloads and weights before scoring. Compare integrated implementations with independent checks and show how missing observations or changed weights affect any ranking. | Mismatched trace, settlement or envelope scope excludes a route. Unpaired or mixed tracing/timing invalidates scoring. Reversals prevent stable rank claims. | Three shared-evaluator fixed-order routes, 768 cases, two benchmark boundaries, two complete replays. Measurements distinguish interpreter cost in some cases while tier membership varies across weights and missing-axis scenarios. | [Protocol](FIXED-ORDER-PARSED-COST-01/protocol.json), [raw seed 37](FIXED-ORDER-PARSED-COST-01/raw-37.json), [raw seed 91](FIXED-ORDER-PARSED-COST-01/raw-91.json), and [analysis](FIXED-ORDER-PARSED-COST-01/evidence.json). The scorer rejects a clock sample with a missing field. | c2 remains open. Independent production implementations and common measured end-to-end workloads, approved weights, and other criteria remain necessary. |

## Prior evidence and alternatives

[RT-03](../../language-design/RT-03/RT-03-PARSED-RESOURCE-PROFILES.md) defines the typed subset and the independent finite trace checker for cancellation, balance update, cleanup and settlement. C1 dispatches through an immutable frame and effect description. C2 dispatches through one mutable owner. C4 uses the same owner as C2 and checks whether each operation is handled before forwarding it. They share the parser and evaluator and have the same full ordered result in the one fixed scope. This comparison evaluates these actual Python routes. Several alternative sources of cost, including a compiler's lowering, collected runtime traces, foreign effects and production allocation, remain separate.

C3 consumes a mailbox and its published candidate scope requires all six deliveries. We checked its observable for the same single order on all 768 inputs as a scope control, and checked the earlier executable ledger's 768 one-order envelope refusals. That scope is insufficient for including C3 in the cost ranking. The [earlier publication gate](PROFILE-PUBLICATION-COMPATIBILITY-AUDIT.md) and the common parsed publication experiment retain their independent Git tree and SQLite authority results.

## Formal model and assumptions

One sweep evaluates every archived case exactly once, in archive order, with the same delivery `a,x,b`. Its timed result is the warmed interpreter's complete semantic outcome and journal. The packet boundary also includes serializing the ordered trace, journal and settlements into the actual prior envelope shape, along with its scoped action digest. Precomputed subject identities, parsed source and cases are reused. Results are transient in both boundaries.

```mermaid
flowchart LR
  S[One typed source and 768 pinned cases] --> I[Shared evaluator with C1, C2 or C4 dispatch]
  I --> E[Full ordered effects and settlement]
  E --> P[Canonical publication packet and action digest]
  E --> O[Independent trace and archived digest check]
  P --> O
  P -. Existing unmeasured persistence .-> G[Git tree and SQLite decision]
```

Timing stops at the complete ordered observation or after packet encoding, respectively. The checks shown at the side run outside both measured intervals. The immutable tree write, validation of the tracked object and authority decision stay outside the experiment's cost boundary.

A round pairs each route with C2's sweep within the same boundary and permutation. Lower CPU or heap ratios are favorable. The score is the weighted negative natural logarithm of the two median paired ratios, with CPU weights 0, 0.25, 0.5, 0.75 and 1 and complementary heap weight. Scores within `ln(1.03)` of the maximum count as practically tied. This comparison also asks what an unavailable metric could change if its pairwise utility contribution were bounded by `±ln(1.25)` before assigning missing weight. That scale is a preregistered sensitivity assumption. No unavailable metric receives an estimated or observed value.

## Experiments and method

**Fixture:** The [protocol](FIXED-ORDER-PARSED-COST-01/protocol.json) pins the RT-03 source, archive, comparison routes and weights before timing. Before each replay, the runner matches every case and route to the separately written reference checker and retained full trace digest. It also decodes every emitted packet and recomputes the action hash from the expected tuple. This yields 2,304 reference-equivalent fixed-order observations and 2,304 checked packets per replay, plus 768 C3 scope-control observations. All three routes encode 905,856 bytes per sweep, with individual packets from 955 to 1,407 bytes. Distinct packet digests retain route and action identities.

**Tool versions:** CPython 3.12.14 and matplotlib 3.10.8. Measured under Linux 6.18.64 with glibc 2.41 on one pinned logical CPU, identifier 4, on a hosted Intel Xeon Platinum 8370C. The raw records retain the host's CPU quota and clock configuration. Each replay runs all six route permutations twice under the clocks and once under separate one-frame Python allocation tracing, for each boundary. A full warmup sweep runs per route and boundary. Boundary order alternates by pass and replay. Process CPU and elapsed monotonic time are recorded separately. Before each measured sweep, explicit garbage collection precedes the measurement. Heap measures peak live Python allocations above the start of the separate traced sweep. This omits native allocations, retained setup heap, total allocation traffic and process RSS.

**Expected output:** Two raw JSON results with 12 clock and six peak heap sweeps per route per boundary. The exact archived raw inputs reproduce the summary bytes and chart. Fresh measurement values need not match the archived observations. The analyzer validates whole-sweep pairing, clocks, protocol digest and scope before computing results.

```sh
study=research/research-management/planning-and-synthesis/FIXED-ORDER-PARSED-COST-01
for seed in 37 91; do
  LC_ALL=C.UTF-8 PYTHONHASHSEED="$seed" python3 -B "$study/measure.py" --cpu 4 \
    > "/tmp/llmlang-parsed-cost-$seed.json"
done
python3 -B "$study/analyze.py" /tmp/llmlang-parsed-cost-37.json /tmp/llmlang-parsed-cost-91.json
python3 -B "$study/analyze.py" "$study/raw-37.json" "$study/raw-91.json" | cmp "$study/evidence.json" -
python3 -B "$study/chart.py" "$study/evidence.json" /tmp/llmlang-parsed-ratios.svg
```

## Results and evidence classification

| Boundary | Seed | C1 process CPU ratio | C4 process CPU ratio | C1 heap ratio | C4 heap ratio |
| --- | ---: | ---: | ---: | ---: | ---: |
| Interpreter | 37 | 1.162 [1.018, 1.717] | 0.963 [0.870, 1.047] | 1.016 | 1.000 |
| Interpreter | 91 | 1.192 [1.128, 1.261] | 1.026 [0.929, 1.081] | 1.016 | 1.000 |
| Interpreter and packet | 37 | 1.149 [1.083, 1.728] | 1.016 [0.937, 1.090] | 0.997 | 1.000 |
| Interpreter and packet | 91 | 1.148 [1.076, 1.203] | 0.983 [0.922, 1.046] | 0.997 | 1.000 |

Each ratio compares a route against C2 in the same sweep block. Values are medians of paired ratios and brackets are observed extrema. C2's ratio is 1 by definition. The heap measurements were constant across the six observations per route, boundary and replay. Absolute medians, elapsed clock ranges and units are available in the [machine-readable analysis](FIXED-ORDER-PARSED-COST-01/evidence.json). The entire paired CPU range for C1 is above C2 parity in each replay. Every C4/C2 CPU range crosses parity. The wider extrema in seed 37 and the changing order of the C4 medians counsel against treating the empirical ranges as confidence intervals.

![Four panels showing paired CPU and traced peak ratios in both boundaries](FIXED-ORDER-PARSED-COST-01/ratios.svg)

The chart shows medians and observed range per route and replay, with the preregistered practical tie band around C2 parity. CPU ratios distinguish the immutable-frame implementation in this interpreter. Peak heap ratios remain inside the band for all participants.

At zero missing weight, four heap-only cells tie all routes. Fifteen of the twenty boundary, seed and CPU-weight cells put C2 and C4 together in the leading tier. One seed-37 CPU-only interpreter cell favors C4; its partner replay ties C2 and C4. Dropping clocks yields identical heap-only tiers for both boundaries and replays. Dropping heap retains the clock sensitivity. Under the stated illustrative missing-axis scale, at 50% missing weight every cell allows each route to lead. This demonstrates sensitivity to an unknown dimension. It supplies no estimate of the omitted costs.

## Decision boundary and draft impact

This result compares one implementation of each measured dispatch route through a standard experimental interpreter and encoder. It supplies bounded cost evidence for `synthesis-candidate-comparison/c2`. It provides no whole-language ranking, target selection, accepted scheduling policy or changes to draft specifications. The plotted image was inspected locally, and the diagram was checked against the implemented boundaries.

## Limitations and unresolved questions

The two replays use one host, one workload and shared infrastructure. The sweep is the observation unit, so the 768 cases do not constitute independent timing measurements. Wall-clock scheduling, allocator behavior, shared interpreter work, and persistent publication overhead can alter broader costs. Production C1, C2 and C4 remain distinct unimplemented or unmeasured candidates at this comparison boundary, and C3 requires its own complete stated workload. An integrated comparison needs equivalent maintained routes with target controls, checked source-to-artifact behavior, persistent publication or another agreed common endpoint, matched editing and workload coverage, and approved weights for the remaining criteria.
