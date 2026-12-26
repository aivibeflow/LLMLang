# Timing preferences and missing evidence for six matched backend paths

- **Registry study ID** `synthesis-candidate-comparison`, criterion c2
- **Research item** MATCHED-BACKEND-DECISION-01
- **Status** Complete for the quantitative backend slice. Criterion c2 remains open.
- **Outcome** Conditional performance tiers under a preregistered decision policy
- **Baseline** `ee8451e2919dfa917ed6f3fb5e605456544cc9e3`
- **Evidence type** Retrospective analysis of matched executable observations
- **Decision status** No architecture or production backend selected

## Problem and hypotheses

The [candidate assessment](CANDIDATE-COMPARISON-2026-11-25.md)
requires comparable observations and a stated decision policy. Two backend
paths can differ in the cost of launching a short utility and executing a
steady loop. A single arithmetic average over seconds and nanoseconds
obscures that choice. This study asks when the boundary preference changes
the leading tier among six linked checked-add paths and what can be inferred
when two paths lack matched warm measurements. The test rejects any timing
comparison with different ordered observations or incomplete paired blocks.

## Prior art and alternatives

The [fixed-order interpreted comparison](FIXED-ORDER-PARSED-ROUTE-COSTS.md)
compares a different typed-resource program through interpreter and packet
encoding boundaries. The [RT-13 completion audit](../../compiler-and-translation/RT-13/RT-13-MODE-COMPARISON-COMPLETION.md)
checks all six backend modes against one independent checked-add oracle.
The retained [short-process measurements](../../compiler-and-translation/RT-13/RT-13-MATCHED-BACKEND-MODES.md)
and [common-driver warm loop](../../compiler-and-translation/RT-13/RT-13-CRANELIFT-MATCHED-WARM-LOOP.md)
support different questions. Comparing marginal medians ignores the shared
trial conditions. Dropping a mode with missing warm data can change the
comparison population. This work uses paired medians and reports both a
complete-case view and an all-profile policy with missing terms.

## Formal model and assumptions

The workload has 4,596 ordered inputs with checked signed addition, a retained
output slot on failure and two ordered callback sites. The reference word,
status and callback sequence are part of correctness. The launch cohort has
six modes, two replays and five trials per replay. A trial times a fresh
whole process, including one input sweep and output capture. The warm cohort
has four modes, two seeds and seven batches per seed. One timed interval
contains 4,596,000 indirect entry calls and associated callbacks and
accumulation through the exact common driver. Preparation, validation and
warm-up precede the warm clock. GCC Debug and Rust Release have no matched
native warm runs in that driver.

```mermaid
flowchart LR
    O["Pinned 4,596-case oracle and ordered effects"] --> L["Six short-process modes, 10 matched trials"]
    O --> W["Four common-driver warm modes, 14 matched batches"]
    O --> G["Six guest correctness results"]
    L --> P["Paired duration ratios against LLVM Release"]
    W --> P
    P --> T["Timing-policy tiers with missing terms"]
    G --> E["Separate emulated target eligibility"]
```

The paths share the workload. Timing samples pair only inside their own
cohort. The two timing drivers measure distinct artifacts and boundaries.
Emulated AArch64 evidence supplies a correctness gate under a guest policy
and never fills a native timing cell.

For each observed boundary, a candidate's ratio is its duration divided by
the LLVM Release duration in the same trial or batch. Lower ratios favor the
candidate. The policy uses a weighted sum of the natural logarithms of
median paired ratios. Launch preference takes values 0, 25, 50, 75 and
100 percent of timing weight. The remaining timing weight goes to the warm
boundary. The leading tier includes scores whose back-transformed value is
within 2 percent of the best. This score is dimensionless. It does not
forecast a combined elapsed duration.

A missing warm ratio ranges from 0.5 to 2 in the declared sensitivity
exercise. An additional unknown product-cost term can receive 0, 25 or
50 percent of total weight and varies across the same illustrative band.
The band represents assumptions, without measured bounds or an
assignment of numeric scores to product criteria. Possible tier membership
means at least one permitted assignment puts the path in the leading
tier. Guaranteed membership means every assignment does.

## Completion criteria and evidence

| Criterion and observable test | Expected outcome or falsifier | Observed result | Remaining work |
| --- | --- | --- | --- |
| c2 · Pin workloads and weights, compare integrated implementations independently and expose rank sensitivity | Exact matched oracle and unit-appropriate denominators. A missing mode or cross-boundary timing is never silently incorporated into a determinate score. | All six linked backend paths meet the workload gate, paired medians and signs agree with independent calculations, and the resulting tiers depend on boundary weights and missing terms. | Whole-candidate C1–C4 implementation and workload comparisons, approved product weights, missing warm runs and physical target evidence. |

## Experiments and method

The [policy](MATCHED-BACKEND-DECISION-01/protocol.json) appears with
the analysis at `0bbb18f0`. The [revision audit](../RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not verify the earlier
`f217395264090cf1cd3453487876152f60804df2`.
The historical reports were available when it was written. Every evidence
input is pinned to a Git object. The checker uses separate rational
calculations for median paired ratios and direct integer comparison for
strict wins and losses. It checks durations and sample counts against the
independent RT-13 completion receipts, checks every paired roster and
reconciles warm objective checksums. All accepted short samples match the
exact reference trace. Every archived reversal control changes 3,661
ordered observations. The archive compares durations generated on Linux
x86-64 6.18.64, pinned logical CPU 4, LLVM 19.1.7, GCC 14.2.0, Rust 1.85.1
and Cranelift 0.116.1. This study replays evidence, with no fresh timings.

In the robustness exercise, each of the 10 short trials or 14 warm batches
is removed once from its respective pooled cohort, leaving the other
cohort intact. The 24 resulting tiers show dependence on a single block.
The two replays remain separate in the [machine receipt](MATCHED-BACKEND-DECISION-01/evidence.json).
Trials and batches are the timing units. The checked cases and repeated
calls contribute to the workload volume without increasing the sample
size. Rank bounds follow both independent endpoint enumeration and closed
interval tests.

## Results and evidence classification

| Profile | Short process ratio · median [range] | Faster blocks | Warm ratio · median [range] | Faster blocks |
| --- | ---: | ---: | ---: | ---: |
| GCC Debug | 1.046 [0.723, 2.351] | 4/10 | unavailable | — |
| LLVM Debug | 1.076 [0.803, 3.390] | 4/10 | 1.076 [1.001, 1.277] | 0/14 |
| LLVM Release | 1.000 [1.000, 1.000] | 0/10 | 1.000 [1.000, 1.000] | 0/14 |
| Rust Release | 1.129 [0.664, 1.307] | 3/10 | unavailable | — |
| LLVM ORC | 6.612 [4.482, 18.650] | 0/10 | 1.103 [1.016, 1.138] | 0/14 |
| Cranelift | 1.986 [1.444, 3.394] | 0/10 | 0.978 [0.902, 1.144] | 10/14 |

![Paired duration ratio medians and observed extrema in both timing scopes](MATCHED-BACKEND-DECISION-01/ratios.svg)

The figure shows observations, with a dashed parity line and distinct
horizontal ranges. Brackets are observed extrema. LLVM Release ties
itself in every block. The 60 short-process and 56 warm samples contribute
275,760 checked short calls and 257,376,000 timed warm calls. Absolute
short-process medians make Rust Release appear faster than LLVM Release
(5.049 versus 5.156 ms). In the matched blocks Rust Release is faster only
3 times in 10 and has a median paired ratio above parity. This difference
demonstrates why the matched comparison uses paired ratios. The pooled
leader also depends on the replays. Short-process-only favors LLVM Debug
in the first replay (0.889) and ties GCC Debug (0.990) with LLVM Release
in the second. Cranelift's warm ratio of 0.9805 in seed 37 ties LLVM
Release under the 2 percent rule, while 0.9754 in seed 91 puts it alone.

| Launch share within timing | Four measured modes, no missing product weight | All six, no missing product weight, possible tier | All six, no missing product weight, guaranteed tier |
| ---: | --- | --- | --- |
| 0% | Cranelift | Cranelift, GCC Debug, Rust Release | none |
| 25%, 50%, 75% | LLVM Release | GCC Debug, LLVM Release, Rust Release | none |
| 100% | LLVM Release | LLVM Release | LLVM Release |

These are policy results rather than executable measurements. In the
four-mode view, Cranelift leads at the warm-only point in 17 of 24
leave-one-block analyses. It shares the tier with LLVM Release in the
other seven. LLVM Release is the sole member in all 24 analyses at each
positive launch weight in the protocol. With 25 or 50 percent missing
product weight all five scenarios lose a guaranteed leader among all six.
At 50 percent missing product weight and 0, 25 or 50 percent launch share,
all six modes can appear in the leading tier under some assumption.

### Negative results, rejected options and UNKNOWN

The matched raw data cannot rank the six paths on warm execution alone.
Absolute and paired statistics can disagree. The exposed executable
comparisons supply no numerical estimates for maintenance labor,
interactive source debugging, agent usability, security, or architecture
evolution. A required unbounded missing term prevents a guaranteed tier.

A policy requiring correct execution on the pinned emulated AArch64
workload finds guest evidence for all six. That observation is inherited
from the separately pinned RT-13 completion audit. A policy requiring
physical AArch64 correctness or timings remains unresolved for all six.
Timing from a single native x86-64 host or QEMU guest cannot answer it.

## Limitations and threats to validity

The corpus is one arithmetic fragment with a simple ordered effect. It
supplies runtime evidence and scoped correctness checks for linked
backends. The ten dimensions of the
[common evaluation policy](../RESEARCH-OPTION-MATRIX-01.md#6-shared-evaluation-criteria)
require wider evidence than these clocks. The same-driver denominator
reduces one source of measurement variation. Shared roots, tools and host
leave environmental uncertainty. The reported ranges and block omissions
describe this archive, without statistical generalization. The profiles
represent distinct optimization and debug intents. The timing comparison
cannot waive a requirement for interactive debugging or a toolchain
constraint.

## Decision boundary and recommendation

For this workload, choosing only against the measured runtime objectives
favors LLVM Release if short-process cost has any of the tested positive
shares. Cranelift is competitive under a warm-only objective and its
margin is sensitive to single batches. There is no stable all-profile
warm recommendation with the two missing native timing paths. The
smallest next test adds GCC Debug and Rust Release to exactly the same
native warm driver, includes all six in balanced batches, and repeats
the full oracle and callback-order reversal before computing any timing
tier. A product comparison needs equally complete integrated C1–C4
workloads, measurements, and agreed criteria. This result leaves c2 open.

## Draft impact and traceability

This audit contributes a runtime-feasibility slice to
[PLAN §6.5](../../../PLAN.md) and the candidate comparison registry.
The separate [backend-mode criterion](../registry/stage-6.json)
answers a bounded implementation question. The ranking policy does not
change [ADR-016](../../../draft/adr/016-compiler-bootstrap.md)
or any verification or target rule.

## Reproduction and quality-gate review

Use CPython 3.12.14, Git 2.56.1 and matplotlib 3.10.8. The
[runner](MATCHED-BACKEND-DECISION-01/check.py) reads the exact five archived
inputs with no compiler, simulator or new benchmark run. The figure script
renders the timing ranges from the regenerated machine receipt.

```sh
study=research/research-management/planning-and-synthesis/MATCHED-BACKEND-DECISION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/$seed.json" || exit 1
  cmp "$out/$seed.json" "$study/evidence.json" || exit 1
done
MPLCONFIGDIR="$out/mpl" python3 -B "$study/chart.py" "$out/37.json" "$out/ratios.svg"
cmp "$out/ratios.svg" "$study/ratios.svg"
```

Q1–Q3 are checked by the pinned policy, roster checks and deterministic
replays. Q4 includes rational and integer arithmetic checks and
independent comparison of interval bounds. Q5 records the missing
criterion measurements and separates guest target eligibility. SVG
structure and report links were checked locally. Hosted Mermaid rendering
and independent human review remain pending.
