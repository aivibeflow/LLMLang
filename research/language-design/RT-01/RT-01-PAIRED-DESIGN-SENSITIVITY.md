# RT-01 exact sensitivity of small paired trial designs

[PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption) calls for independently judged equal-budget trials and paired uncertainty. Its [proposed protocol](../../../agent-test-tasks/PROTOCOL.md#5-scoring-and-decision-rules) permits a paired exact pass/fail comparison only when the pairs are independent. The [paired analysis replay](RT-01-PAIRED-ANALYSIS-REPLAY.md) checks the roster and bootstrap calculation on an invented ledger. This follow-up asks how much an exact direction test can resolve at the two public roster sizes, before any outcome or private variant is available.

## Which observations can count independently?

The [contract-only study](../../../agent-test-tasks/CONTRACT-ONLY.md#seven-frozen-projects) defines fourteen role packets that share seven frozen projects. The checker pins every brief and project against the [public roster](RT-01-PUBLIC-CALIBRATION-ROSTER.md) and matches each author with the adjacent audit assignment by project digest. It checks all four briefs in the proposed [T01–T04 pilot](../../../agent-test-tasks/PROTOCOL.md#3-freeze-the-experiment). The protocol proposes five paired replicates per task and two trials per replicate, up to forty trials. If the four task variants are the independent units for the intended generalization, the additional replicates improve the estimate *within* the task variants and still leave four independent units.

The author and auditor receive different inputs and have different quality endpoints. Their paired project identities govern clustering and data splits. An author-versus-auditor difference has no common acceptance meaning here. Each role could support its own future same-role intervention comparison across fresh independently sampled projects. The seven public projects establish seven distinct project identities, with independence and representative sampling still assumptions about a future design. Public examples stay in development under the [variant rules](../../../agent-test-tasks/VARIANTS.md).

```mermaid
flowchart LR
    A["Author and audit packets share the frozen project"] --> C["Keep roles and repeated variants in the same project cluster"]
    B["Same-role matched intervention and baseline results"] --> C
    C --> S["Choose a preregistered cluster endpoint and record win, loss or tie"]
    S --> D["Condition on the non-tie count"]
    D --> T["Exact direction test under independent fair signs"]
```

The diagram shows a candidate use for later confirmation. It keeps project grouping independent of the role being evaluated. The proposed comparison may be done separately within each role, with a prespecified cluster endpoint, tie policy and multiple-comparison handling. The study does not choose a live endpoint.

## Discrete thresholds

Let `n` be the number of non-tied independent clusters, and let `w` be the number favoring the intervention. Conditional on this non-tie count and the fair independent sign null, the number of wins is binomial with size `n` and probability 1/2. The two-sided exact value is twice the probability of at most `min(w, n − w)` wins, capped at one. Every quantity in this section follows from that assumed design. No participant effect is estimated.

| Non-tied independent clusters | Minimum two-sided p-value | Smallest majority that meets two-sided 0.05 |
| ---: | ---: | ---: |
| 4 | 0.125 | None |
| 5 | 0.0625 | None |
| 6 | 0.03125 | 6 of 6 |
| 7 | 0.015625 | 7 of 7 |
| 8 | 0.0078125 | 8 of 8 |
| 9 | 0.00390625 | 8 of 9 |
| 10 | 0.001953125 | 9 of 10 |

With only four independent clusters, even a directionally predeclared one-sided design bottoms out at 0.0625. The four-task pilot can exercise feasibility and estimate variation and infrastructure costs. With seven projects, one tie still permits 0.03125 when all six remaining signs agree. Two ties leave at most five signs, for which even unanimous agreement gives 0.0625. A roster with no non-ties yields an undefined directional comparison.

The controls also quantify the error from duplicating signs. Six wins and one loss among seven projects give p = 0.125. Turning each project sign into two independent role observations would incorrectly give p = 53/4096 (about 0.01294). Four unanimous task signs give p = 0.125. Treating five copies of each sign as twenty independent task observations would incorrectly give p = 1/524288. These are hypothetical controls, not observed trial outcomes. The checker additionally refuses altered public rosters with a missing role, a duplicate, a changed shared project or a project crossing a split.

## Sensitivity to ties and assumed direction

The second calculation assumes that clusters are identically distributed and independent for power planning, with a fixed probability of a tie and a fixed probability that the intervention wins **conditional on a non-tie**. It averages the exact rejection probability over the binomial non-tie count. The scenario sweep searches nominal cluster counts from zero through 400 for the first count with at least 80% power at two-sided 0.05. The exact test changes in discrete steps, so a subsequent count can have lower power. The receipt preserves the rates immediately before and at each first crossing. A separate enumeration of all win, loss and tie sequences agrees with the formulas for four and seven clusters in all eight scenarios.

| Hypothetical win probability given a non-tie | Power at 7, no ties | Power at 7, 25% ties | First count at 80%, no ties | First count at 80%, 25% ties |
| ---: | ---: | ---: | ---: | ---: |
| 60% | 2.96% | 1.98% | 199 | 272 |
| 70% | 8.26% | 4.79% | 49 | 69 |
| 80% | 20.97% | 10.97% | 20 | 31 |
| 90% | 47.83% | 22.94% | 12 | 16 |

At a hypothetical 70% chance of a favorable sign and a 25% tie rate, a seven-cluster trial has only 4.79% power for this exact test. The example separates the number of runner calls from the number and expected informativeness of independent clusters. The count thresholds do not estimate an LLMLang effect or require a particular live sample size. This sign test discards magnitude and supplies no inference about mean acceptance differences, a noninferiority margin, cost per accepted change or serving performance. Those endpoints retain their separately proposed analysis and controls. If a future analysis uses within-task randomization for a narrow claim about fixed tasks, it needs to state that distinct estimand and justify the randomization or dependence model.

## Reproduction and remaining evidence

Run the [checker](PAIRED-DESIGN-SENSITIVITY-01/check.py) with Git and CPython 3.12.14. The [receipt](PAIRED-DESIGN-SENSITIVITY-01/evidence.json) pins the project and study documents, records exact rational probabilities and reports the refusal controls. The diagram was compared with the protocol and the checker. Hosted rendering was outside local validation. The tables are analytical scenarios. This study collected no empirical measures, model calls or participant outcomes.

```sh
study=research/language-design/RT-01/PAIRED-DESIGN-SENSITIVITY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/sensitivity-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/sensitivity-$seed.json" || exit 1
done
```

The readiness boundary remains the proposed protocol's authorized participant, clean isolated runner, project and role separation, frozen fresh variants and an independent evaluator. This study establishes mathematical sensitivity under stated assumptions and does not exercise those execution prerequisites.
