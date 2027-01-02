# RT-01 paired trial accounting and uncertainty replay

[PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption) requires a frozen trial roster, matched replicates and paired uncertainty for live coding-agent comparisons. The [A–F accounting rehearsal](RT-01-CONTRACT-STUDY-HARNESS.md) exercises single-trial assessment bindings and grouped resources. The existing [trace reducer](../../../agent-test-tasks/TRACE.md) validates individual trials and summarizes comparable groups. A valid individual trace does not show that the matched trial was included or that it ran under the frozen conditions. This research replay checks that boundary and computes the proposed [paired cluster bootstrap](../../../agent-test-tasks/PROTOCOL.md#5-scoring-and-decision-rules) without running a participant.

## Inputs and comparison

The checker verifies the exact T01–T04 public brief bytes against the [public evidence roster](RT-01-PUBLIC-CALIBRATION-ROSTER.md). The small accounting fixture assigns one public variant per task, with two replicates in each of two arms. A cluster is one task variant and holds both arms and both replicates. The arm label represents a change in instructions only. Model, tools, environment, pricing, judge, task, prompt, initial snapshot and trial budgets are identical across the matched arm slots. The card assigns an alternating arm order as a fixture control. A scored trial requires the randomized block design in the proposed protocol.

The [raw accounting inputs](PAIRED-ANALYSIS-REPLAY-01/controls.json) contain invented terminal labels and prices. The runner generates schema-1 trace records and calls the pinned trace validator. No reference outcome from a public task is relabeled as a participant outcome. Before aggregation it requires exactly one record per expected slot and checks its complete start envelope, including task digest, seed, budgets and arm-specific instruction identity. An accepted or rejected invented submission has an invented independent judgment with candidate and assessment pins. The accounting fixture uses a single common endpoint. A live study that measures a distinct stronger assurance endpoint needs to freeze and evaluate that endpoint separately.

```mermaid
flowchart LR
    R["Pinned public briefs and frozen trial slots"] --> J["Reconcile exact starts and complete pairs"]
    F["Invented outcomes and costs"] --> V["Existing schema-1 trace validator"]
    V --> J
    J --> C["Group both arms and replicates into task-variant clusters"]
    C --> P["Pool counts and costs"]
    C --> B["Resample whole clusters together"]
    F --> E["Independent exhaustive four-cluster tally"]
    B --> A["Compare estimands and retain undefined resamples"]
    E --> A
```

The diagram distinguishes record validity, exact roster membership and the paired sampling unit. Grouped totals can hide a missing arm and unpaired sampling can break the dependence within a variant. The bootstrap draws four whole clusters with replacement. Equal cluster size makes the pooled trial counts equivalent to equal cluster weighting on this fixture. A live analysis with different weights or replicate counts requires an explicitly frozen estimand. The cost per accepted change divides all charges in an arm by accepted changes. An unknown charge makes the arm's cost undefined. A zero acceptance count makes cost per accepted change undefined even when all charges are known. A positive intervention cost divided by a legitimate zero baseline cost is also undefined.

## Accounting and refusal results

| Invented accounting outcome | Baseline | Intervention |
| --- | ---: | ---: |
| Assigned trials | 8 | 8 |
| Accepted | 3 | 3 |
| All charges, synthetic USD microdollars | 830 | 810 |
| Cost per accepted change, synthetic USD microdollars | 830/3 | 270 |

The overall acceptance difference is zero. The intervention-to-baseline cost ratio is exactly 81/83. Failed trials contribute to the cost totals. A complete enumeration of all 256 ordered resamples evaluates each acceptance difference and cost ratio twice, using the admitted trace projection and a separate arithmetic tally of the raw fixture. Both agree on every draw. Thirty-one resamples have an undefined ratio because at least one arm has no acceptance. All acceptance differences remain defined.

The pinned seed produces 10,000 bootstrap draws and the receipt stores their complete count by ordered cluster selection. Of those draws, 1,179 have undefined cost ratios. The 95% nearest-rank acceptance interval is [−1/2, 5/8] in absolute probability units. The 95% conditional cost-ratio percentiles among the 8,821 defined draws are [79/304, 280/87]. These are exact outputs of an invented arithmetic fixture. An actual cost comparison with undefined resamples would preserve their frequency and be inconclusive under the frozen protocol rather than report the conditional percentiles as an unconditional result.

Eight altered controls are refused. They omit one matched arm, duplicate a trial, modify a task pin, modify a judge pin, swap an instruction identity, change a budget, change an arm label or omit the terminal event. Reversing record arrival order preserves aggregate results. The missing-price control retains the acceptance difference and makes the corresponding cost projection unavailable. The zero-cost control retains a valid zero baseline cost per change and leaves the ratio undefined.

## Application and limits

The same admission boundary applies to workflow comparisons in [§7.5](../../../PLAN.md#75-developer-experience-and-adoption), matched context in [§7.8](../../../PLAN.md#joint-integration-and-exit-criteria), syntax profiles in [§7.9](../../../PLAN.md#79-ai-oriented-syntax-experimentation-and-mcp-session-observability-rt-31), and [model-assisted authoring](../../../PLAN.md#41-model-assisted-authoring). A live SGLang arm still needs permitted inference and actual independently judged changes. A DSPy comparison still needs a frozen development split, original and optimized instructions and held-out runs. A serving comparison for vLLM still needs matched model, hardware and observed cold/warm telemetry. The [serving trace protocol](RT-01-ENGINE-PREFIX-TRACE.md) supplies a separate measurement path for those timing and cache outcomes. This accounting fixture neither time-tests an engine nor scores first-pass, repaired, formal or role-specific quality separately.

The runner consumes no private variants, model output or inference credentials. No provider, billing record, evaluator isolation or runtime enforcement was exercised. The public roster proves task identity for the example only. Authenticated judge results, sealed variants and real independent participants remain required for live promotion. The code and results are specific to this research fixture and introduce no change to the project trace schema or trial acceptance gate.

## Reproduce

Use Git and CPython 3.12.14. The [runner](PAIRED-ANALYSIS-REPLAY-01/check.py) pins the external script inputs and public briefs to `c85c8a892d035670601ee456259013083dc5a555`. The [receipt](PAIRED-ANALYSIS-REPLAY-01/evidence.json) retains the card, raw schema-1 events, SHA-256 identities, denominator controls and resampling histogram. The Mermaid flow was checked against the runner. Hosted rendering was outside local validation. No timing measurements or empirical performance chart are included because all outcomes here are arithmetic controls.

```sh
study=research/language-design/RT-01/PAIRED-ANALYSIS-REPLAY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/paired-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/paired-$seed.json" || exit 1
done
```
