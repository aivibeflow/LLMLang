# RT-01 — Development-only instruction selection with a pinned local model

- **Registry study** `dspy-instruction-optimization/c2`
- **Experiment** `DSPY-PINNED-LOCAL-01`
- **Baseline** `b7613b228c28ca207c9b0a1570a987d4fd9a68c7`
- **Evidence** Actual local inference, released DSPy COPRO replay, independent arithmetic and source scope evaluation
- **Status** Partial evidence for c2. Development-only chronology remains open.
- **Decision status** Exploratory

The [earlier live comparison](RT-01-DSPY-INHERITED-LIVE.md) chose the original instruction from development responses, then observed a bounded initial advantage for the exploratory alternative. Its serving deployment was opaque. This experiment measures an actual local selection workflow and its end-to-end model cost with fixed weights and decoding. It tests whether development-only selection changes success, regressions or the delivered cost of the selected workflow on the two held-out families.

The [protocol](DSPY-PINNED-LOCAL-01/protocol.json) defines two stages. The two candidates are the original instruction and the alternative proposed using development examples in the earlier experiment. Both run on three development tasks with the [same exact local TinyStories checkpoint and tokenizer](../RT-02/RT-02-PINNED-SOURCE-BLIND.md#exact-inputs-and-reproduction). All measured calls use greedy decoding and a 64-position cap. Each isolated prompt carries the original case ID, pre-edit expression, current and previous revisions, and requested edit. The evaluator gets the expected expression and checks JSON shape, exact revision, arithmetic over 25 inputs, and the requested AST scope.

The selection rule maximizes independently accepted development edits, then minimizes sampled token positions. The final deterministic tie-break selects the original. The [freeze](DSPY-PINNED-LOCAL-01/freeze-37.json) records the resulting scores and winner. A separate released DSPy 3.5.1 [COPRO replay](DSPY-PINNED-LOCAL-01/copro-evidence.json) confirms equal candidate scores from the actual captured development replies. Stock COPRO orders the alternative first on the equal scores. The preregistered workflow uses its stated tie-break. The local held-out comparison therefore runs the same instruction in two independently invoked arms.

### Registration and remaining test

The original account cited `90ebe0fa` for the protocol and `e4fae045` for the selection. Neither object was available in the [reviewed history](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) at `880badf2`. The first reachable commit for this directory, `010724e9`, includes the protocol, frozen choice and evaluation together. Recomputing the choice confirms internal consistency. It cannot establish when the evaluation tasks were first available. The diagram shows the intended order.

For c2, publish the protocol and development tasks first. Commit the scored development calls and freeze separately, then release fresh evaluation tasks to the frozen runner. Retain all three reachable revisions and bind each evaluation record to the selection digest. Repeat the paired measurements, retain every task in the denominator and include unsuccessful calls and repairs in workflow costs. Reusing the public tasks here is a replay only.

~~~mermaid
flowchart LR
    D["Three development cases, two candidate instructions"] --> L["Actual pinned local continuations"]
    L --> S["Independent scores and exact model-token tie-break"]
    S --> F["Freeze before held-out inference"]
    F --> H["Six held-out cases, baseline and frozen arms"]
    H --> R["One diagnostic retry after each refusal"]
    R --> J["Independent shape, revision, values and edit scope"]
    L --> C["Account for development and held-out inference separately"]
    J --> C
~~~

## Results

Both candidates accepted 0/3 on development and consumed 192 sampled positions each. The original wins the final tie-break. The held-out branch and precedence families each contain three tasks. Each actual first attempt refused outer JSON shape and each fixed diagnostic retry also refused outer shape. No wrong arithmetic result was classified from an unreadable draft. The original run reported byte-identical categorical results. The archive retains a single copy and separate timings for both runs.

| Workflow per repeat | First acceptance | After retry | Actual model calls | Sampled token positions |
| --- | ---: | ---: | ---: | ---: |
| Original held-out baseline | 0/6 | 0/6 | 12 | 768 |
| Frozen held-out selection | 0/6 | 0/6 | 12 | 768 |
| Development selection itself | 0/3 per candidate | Not applicable | 6 | 384 |
| Frozen selection including development | 0/6 | 0/6 | 18 | 1,152 |

There are no paired regressions or improvements. Each family's initial and repaired difference is zero. The four empirical resamples from the two observed family blocks also give zero. They describe this fixed matched comparison and do not estimate variability from another model, prompt family or stochastic policy. The two arms ran with identical instructions, so the zero difference does not measure the effect of the alternative. Its contrasting earlier inherited response stays exploratory.

Across the two repeats the sum of measured baseline child wall time is 35.74 and 35.46 seconds. The selected workflow including selection spent 53.58 and 52.23 seconds of child wall time and 53.21 and 51.99 seconds of child CPU time. The [summary](DSPY-PINNED-LOCAL-01/summary.json) retains prompt tokens, every sampled position, measured time and separate setup. Local process load and inference are included in the recorded child times. Python scoring, package replay and preexisting generation of the alternative instruction are outside those clocks. The actual current development search is included. Neither a cost per accepted edit nor a comparative success ratio can be estimated with zero successes.

## Criterion and reproduction

| Criterion | Result and boundary |
| --- | --- |
| c2 · Optimize on development only, compare original and frozen instruction on held-out tasks, and report first and repaired acceptance, regressions, paired uncertainty and cost | Partial. The retained captures support the counts and ranking. The history cannot establish a development-only choice before evaluation. It retained the original instruction after a tie. The same pinned model, tokenizer and greedy policy produced observed failures on all six held-out cases in both arms. Wider models, genuinely distinct frozen instructions, inferential uncertainty and ordinary publication remain separate. |

The [runner](DSPY-PINNED-LOCAL-01/run.py) reuses the checkpoint and source-pinned token receipt implementation from RT-02. The released package replay scores exact captured data and supplies no additional live model calls. A fresh local replay can test the equality of both captures. The original ordering remains unverified. Use CPython 3.12.14, GCC 14.2.0, the [RT-02 exact native assets](../RT-02/RT-02-PINNED-SOURCE-BLIND.md#exact-inputs-and-reproduction), and DSPy 3.5.1 for the separately executed package check.

~~~sh
study=research/language-design/RT-01/DSPY-PINNED-LOCAL-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" development "$PWD" "$MODEL_ASSETS" \
    "$(command -v cc)" "$out/freeze-$seed.json" "$out/dev-time-$seed.json" > "$out/dev-$seed.json"
  cmp "$study/freeze-37.json" "$out/freeze-$seed.json"
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" heldout "$PWD" "$MODEL_ASSETS" \
    "$(command -v cc)" "$out/freeze-$seed.json" "$out/held-time-$seed.json" > "$out/held-$seed.json"
  cmp "$study/heldout-37.json" "$out/held-$seed.json"
done
python3 -B "$study/audit.py" "$PWD" \
  "$out/dev-37.json" "$out/held-37.json" "$out/dev-time-37.json" "$out/held-time-37.json" \
  "$out/dev-91.json" "$out/held-91.json" "$out/dev-time-91.json" "$out/held-time-91.json"
python3 -B "$study/copro.py" "$PWD" "$study/freeze-37.json" | cmp "$study/copro-evidence.json" -
~~~

The archived [development](DSPY-PINNED-LOCAL-01/development-37.json) and [held-out](DSPY-PINNED-LOCAL-01/heldout-37.json) captures retain all prompts, decisions and token pieces. Four distinct timing files contain actual run data for both repeats. The [audit](DSPY-PINNED-LOCAL-01/audit.py) reconstructs raw and visible replies from the recorded pieces, regenerates prompts and diagnostics, grades each reply with the pinned arithmetic oracle and recomputes the ranking, selection digest, paired outcomes and cost sums. The held-out runner checks the development ranking before loading evaluation tasks. The audit shares the prompt builder and oracle with the runner. It cannot authenticate process execution, retokenize with only the retained pieces, or recover missing history.

Run `python3 -B tools/test_research_model_receipts.py` from the repository root for the offline recount and negative checks against changed winners, replies, retry populations and timing keys. These checks use file digests and a single checkout. The live replay above also needs the original Git baseline and model assets.
