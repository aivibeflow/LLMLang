# RT-02 matched review with scenarios and provenance

- **Registry study** `review-scenarios-provenance`, criteria c3 and c4.
- **Experiment** CONTROLLED-REVIEW-FACTORIAL-01.
- **Baseline** `d2f666da4f4bb7cb84c3a8be6277c52367cf7df6`.
- **Evidence** Deterministic local evaluation with independent finite source oracles. Human observations: zero.

Both [PLAN §1.0 corpora](../../../PLAN.md#10-intent-requirements-and-human-validated-formalization-rt-02) already have frozen source rules, controlled prose and known exact mutations. The [earlier information analysis](RT-02-REVIEW-PACKET-AND-WITHDRAWAL-CHECKS.md) combined scenarios and references in one view. This comparison isolates their effects. For each case, the same controlled prose, policy material and observation-completeness fields go to the same evaluator in four arms. It receives neither the case identity nor the ground truth. *Provenance* here means the exact approved source fragments explaining the candidate's clauses.

## Method and controls

The [protocol](CONTROLLED-REVIEW-FACTORIAL-01/protocol.json) pins all 19 existing timed order cases and ten withdrawal cases, plus three separate reference faults and one malformed-prose control on the withdrawal baseline. This produces 132 case-method cells. The timed order arm retains the earlier packet builder's published prose, including its normalization of the whitespace control. When provided, the panels contain the same eight timed order traces or ten withdrawal observations for every interpretable candidate. Their outputs come from the earlier typed candidate evaluators. The independent source oracles evaluate the frozen policy and the evaluator checks prose against the complete declared finite domain of 484 timed order traces or 3,402 withdrawal observations. The oracle embodies these two manually pinned source interpretations.

```mermaid
flowchart LR
    A["Identical policy, prose and completeness fields"] --> D["Four matched views"]
    B["Fixed candidate scenarios"] --> D
    C["Exact clause references"] --> D
    D --> E["Deterministic judge"]
    S["Independent source oracles"] --> E
    E --> F["Match decisions, reasons and elapsed times"]
    K["Ground truth held outside the packet"] --> F
```

The optional arrows supply scenarios, references, both or neither. Scenario evaluation compares answers admitted by the typed model with the source policy and with the decoded controlled prose. Reference evaluation checks approved fragments, exact excerpts and coverage. Source or prose disagreement produces rejection. Uninterpretable or incomplete visible material produces abstention. The comparison would fail if common packet bytes differed by method, if scenarios depended on the hidden answer, or if an independent oracle rejected a classified eligible case within its declared scope.

## Results

A *false acceptance* accepts a differing or unknown case. A *missed defect* means a known semantic or rendering defect did not receive a rejection. An *abstention* is a request for clarification. Timed order has four eligible, nine differing and six unknown cases. Withdrawal has one eligible, nine differing and four unknown cases. Each timing includes packet parsing and verdict production and excludes corpus preparation and scoring. Median and p95 are pooled descriptive wall-clock statistics for 34 repeated passes per case, 17 under each of two seeds, following one untimed pass per seed. Values are in milliseconds.

| Requirement class | Visible method | False acceptances among unsafe cases | Missed defects among nine | Abstentions among cases | Eligible accepted | Median ms | p95 ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Timed order | Prose | 3/15 | 0 | 3/19 | 4/4 | 0.093 | 0.223 |
| Timed order | Prose + scenarios | 3/15 | 0 | 3/19 | 4/4 | 0.100 | 0.244 |
| Timed order | Prose + provenance | 0/15 | 0 | 6/19 | 4/4 | 0.101 | 0.226 |
| Timed order | Prose + both | 0/15 | 0 | 6/19 | 4/4 | 0.117 | 0.262 |
| Withdrawal | Prose | 3/13 | 0 | 1/14 | 1/1 | 0.547 | 1.676 |
| Withdrawal | Prose + scenarios | 3/13 | 0 | 1/14 | 1/1 | 0.547 | 1.646 |
| Withdrawal | Prose + provenance | 0/13 | 0 | 4/14 | 1/1 | 0.549 | 1.639 |
| Withdrawal | Prose + both | 0/13 | 0 | 4/14 | 1/1 | 0.558 | 1.714 |

Within each requirement class, provenance changes each of the three hidden reference faults from acceptance to clarification and leaves every eligible case accepted. Scenarios change the diagnosed mechanism in two cases, with no change in acceptance or rejection. The changed timed order prose describes a seven-second rule while its typed candidate still obeys five seconds. The changed withdrawal prose excludes an exact-balance withdrawal while its typed candidate still permits one. In each case the typed scenarios agree with the independent source oracle and disagree with the printed prose. The full finite prose check already rejects those cases. Scenarios therefore add fault attribution in this setup. They do not improve detection relative to that stronger baseline.

![Local judge wall-clock time, medians and p95](CONTROLLED-REVIEW-FACTORIAL-01/latency.svg)

The [raw case-method results](CONTROLLED-REVIEW-FACTORIAL-01/semantic.json.gz) retain the complete visible packets, binding digests and witnesses. The [seed 37 timing](CONTROLLED-REVIEW-FACTORIAL-01/timing-37.json.gz) and [seed 91 timing](CONTROLLED-REVIEW-FACTORIAL-01/timing-91.json.gz) preserve 2,244 samples each. The [independent aggregation](CONTROLLED-REVIEW-FACTORIAL-01/summary.json) counts all decisions and reason changes separately from the wall-clock summaries. These timings describe one evaluation environment. They do not estimate operator effort or a statistically general overhead. The measured policy compares the given representation to hand-specified source oracles. It does not infer user intent from prose. No live model or human reviewer participated. The [human review protocol](RT-02-CONTROLLED-REVIEW-PROTOCOL-2026-11-25.md) remains the route for measuring human benefit.

## Reproduction

Use CPython 3.12.14, Git 2.56.1 and the exact file versions in the baseline. The [runner](CONTROLLED-REVIEW-FACTORIAL-01/check.py) records pinned source identities and measures each case. The separate [scorer and chart generator](CONTROLLED-REVIEW-FACTORIAL-01/score.py) verifies matched packet bytes and fixed input cohorts and recomputes the table. Fresh wall times can vary.

```sh
study=research/language-design/RT-02/CONTROLLED-REVIEW-FACTORIAL-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" --timing "$out/timing-$seed.json"     > "$out/semantic-$seed.json" || exit 1
  gzip -dc "$study/semantic.json.gz" | cmp - "$out/semantic-$seed.json" || exit 1
done
python3 -B "$study/score.py" "$study/semantic.json.gz"   "$study/timing-37.json.gz" "$study/timing-91.json.gz" --svg "$out/latency.svg" > "$out/summary.json"
cmp "$study/summary.json" "$out/summary.json"
cmp "$study/latency.svg" "$out/latency.svg"
```

Both measured runs give byte-identical semantic observations. The raw timing sample counts, median and nearest-rank p95 are recomputed by the detached scorer. The [independent reviewer](CONTROLLED-REVIEW-FACTORIAL-01/independent_review.py) imports neither the evaluator nor its source interpretation. It recomputes 51,970 points for interpretable cases, all 132 packet cells and 4,488 recorded durations. The [review receipt](CONTROLLED-REVIEW-FACTORIAL-01/independent-review.json) records the independent result. The timing arrays follow the exact durable order of the case-method cells. The diagram and chart describe only the pinned conditions. Hosted Mermaid rendering was outside the review.
