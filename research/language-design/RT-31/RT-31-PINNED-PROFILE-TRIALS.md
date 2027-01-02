# Three syntax profiles under pinned local constrained inference

- **Registry study ID** `syntax-profile-trials`, criterion c2
- **Experiment** PINNED-PROFILE-TRIALS-01
- **Status** Exploratory matched local pilot. Criterion c2 remains open.
- **Baseline** `4139b8bb9990b3cca1e070e4db15549f38045236`
- **Evidence type** Actual local model generation, exact profile elaboration, independent paired semantic and timing checks
- **Decision status** Exploratory

## Problem and hypotheses

Preserving the same typed program across different surface
syntaxes does not establish that a model will choose the same
edit from each surface. This study asks whether changing the
syntax spelling changes first and repaired acceptance, refusal
behavior, and local inference cost when the candidate graphs,
provider binding, instruction, model and decoder are fixed.

## Prior art and alternatives

The [three-profile SPG study](RT-31-CROSS-PROFILE-SPG-2026-11-24.md)
compares deterministic compilation for infix, JSON-tree and
S-expression inputs. The [inherited syntax pilot](RT-31-INHERITED-SYNTAX-PROFILES.md)
provides unrestricted isolated-assistant outputs for three
different edits, with one opaque model call per profile. The
present experiment uses new synthetic edits, a pinned local
model and finite profile-specific completion choices. This
measures the model and surfaces under a constrained workflow.
It leaves arbitrary-source authoring and production frontend
comparisons as distinct research questions.

## Formal model and assumptions

The decoder can produce four candidate expressions or
`UNSUPPORTED` on each task. The expression list is derived
from the same canonical alternatives for every profile.
All alternatives are available except for differences in
their syntax encoding. The prompt supplies the original
expression and requested edit. The oracle target is never
labelled or otherwise distinguished in the message or
candidate domain.

```mermaid
flowchart LR
    A["Same request, base graph and option graphs"] --> S["Spell expressions in three profiles"]
    S --> M["Same pinned model, native tokenizer, Guidance policy"]
    M --> R["Exact candidate or unsupported result"]
    R --> G["Parse and elaborate through its pinned frontend"]
    G --> C["Independent exact graph, value and ordered effect checks"]
    C --> F["Record first pass and optional diagnostic repair"]
```

The independent checker compares every complete expression for
14 input observations and its exact canonical graph. Provider
pinning, selected binding and argument evaluation order are
distinct observations. Unsupported async cancellation is a
separate disposition outside the supported-edit denominator.

## Completion criteria and evidence

| Criterion and observable test | Falsifier | Result | Remaining scope |
| --- | --- | --- | --- |
| c2 · Match three runtime profiles with the same semantic checks, held-out regressions, unsupported attribution and paired uncertainty | Candidates or instructions differ outside syntax, an equal-value wrong trace passes, or unsupported outcomes enter the successful-edit count | The captured first and repaired choices use the exact pinned model. Graph, value and order checks, model requests and cost are recorded for all profiles. | Publish the full protocol and diagnostic rules before rerunning all three profiles, with an independent semantic check and paired uncertainty by task family. |

## Experiments and method

The [protocol](PINNED-PROFILE-TRIALS-01/protocol.json) and
[public fixtures](PINNED-PROFILE-TRIALS-01/tasks.json) appear with
the results at `af25f0f7`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) found no reachable
`efef04f8` to establish the timing of the primary protocol. Six supported edits form binding, value and trace
families, with two cases per family. The seventh task asks for
an unavailable async behavior. The same task and finite candidate
graph roster reach the three adapters. The exact pinned model is
TinyStories 15M, using its matching official llama2.c tokenizer and
native forward loop. Actual Guidance/LLGuidance select tokens.
The runner logs every sampled token ID, whether a mask was present,
native prefix tokens and how many positions were forwarded.

Every refused first choice receives one fixed reason-specific
diagnostic and one continuation of the same producer context.
Successful and correctly unsupported choices stop. The measurement
includes prompt and grammar processing and real native forward
work. It excludes startup compilation and post-response semantic
checks. Exact reason labels and token traces are retained in the
machine receipt. Repeated greedy runs establish deterministic
outcomes and sample timing. The task families are the units for
paired outcome sensitivity.

## Results and evidence classification

Both executions produced byte-identical responses and model token
traces. All six supported edits per profile returned `UNSUPPORTED`
on the first attempt and again after diagnostic repair. The true
unsupported task was refused correctly on the first attempt in all
three profiles. The [categorical evidence](PINNED-PROFILE-TRIALS-01/evidence.json)
includes each exact prompt, option, reply, token ID and disposition.

| Profile | Supported first / final | Repairs / recovered | True unsupported | Masked selections | Native forwards | Workflows, each timing run | Run 37 (s) | Run 91 (s) |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| Infix | 0/6 · 0/6 | 6 · 0 | 1/1 | 24 | 676 | 12 | 72.666 | 46.397 |
| JSON tree | 0/6 · 0/6 | 6 · 0 | 1/1 | 24 | 806 | 12 | 90.283 | 56.609 |
| S-expression | 0/6 · 0/6 | 6 · 0 | 1/1 | 24 | 791 | 12 | 76.124 | 55.200 |

Masked selections and native forwards count one complete pass over
six supported tasks including repairs. A masked selection is a token
chosen from model scores under a Guidance constraint. Native forwards
count real model positions, including prompt ingestion and generated
prefix work. The timing totals cover two passes over these six tasks,
with reversed profile order in the second pass within each task. They
exclude the unsupported case. Cost per accepted edit is undefined
for every arm because all supported edits failed independently.

The [recomputed counts](PINNED-PROFILE-TRIALS-01/summary.json) show no
held-out acceptance regressions between profiles. Every right-minus-left
paired acceptance difference is zero at first and final disposition.
Resampling the three family blocks with replacement yields 27 ordered
resamples. The minimum and maximum are both zero percentage points
for each contrast. This describes the degenerate cohort, where every
profile refused, and has no interpretation as a population interval.

![Per-task interval and midpoint for two raw timing samples per profile](PINNED-PROFILE-TRIALS-01/timing.svg)

Each marker gives the median elapsed milliseconds per complete task
workflow. Its bar spans the two raw samples. [Run 37](PINNED-PROFILE-TRIALS-01/timing-37.json)
used CPU 0 with a concurrently active research job. [Run 91](PINNED-PROFILE-TRIALS-01/timing-91.json)
used CPU 2. Host contention was uncontrolled. Retain separate runs and
avoid attributing between-run timing differences to profile syntax.

### Post hoc refusal diagnostic

The [diagnostic protocol](PINNED-PROFILE-TRIALS-01/diagnostic-protocol.json)
is exploratory. The reported local revision `4709efe4` is unavailable,
so its placement between the primary and diagnostic runs is unverified. It used the first existing task in each family, only the initial
attempt, and CPU 4. It removed the `UNSUPPORTED` option from the allowed
choices and preserved the exact prompts and four source options.
The source options are mandatory in this diagnostic. Keep its results
separate from the primary acceptance and repair counts.

| Task | Infix | JSON tree | S-expression |
| --- | --- | --- | --- |
| Pin provider | Accepted | Accepted | Wrong value |
| Change false arm value | Wrong value | Wrong value | Wrong value |
| Reverse effect order | Wrong value | Equal value with wrong trace | Wrong value |

The [diagnostic receipts](PINNED-PROFILE-TRIALS-01/diagnostic.json) record
nine outputs. Five used one masked token and four used two. The paired
result for provider pinning and the JSON trace result show differing
choices once the common refusal is unavailable. With one task from
each family, these data establish neither a stable rank among profiles
nor an explanation for the model's preference for the refusal spelling.
The independent [positive and negative controls](PINNED-PROFILE-TRIALS-01/controls.json)
verified equal canonical option graphs in every profile, a reachable
accepted option for each supported task, and rejection of a malformed
expression and the two distinct equal-value wrong-order traces.


### Negative results, rejected options and UNKNOWN

Wrong value and wrong ordered effects have distinct dispositions.
The candidate domains contain equal-value wrong-order controls;
therefore agreement on scalar values alone cannot satisfy the
trace family. The decoder's finite options also avoid some
unstructured lexical errors by construction. Failure rates in
this bounded domain cannot estimate those of freely generated
source.

## Limitations and threats to validity

The trial uses a small non-instruction-tuned checkpoint and finite
explicit choices. It observes a genuine constrained model and
exact research parser, with no inference price or human difficulty
estimate. The budget and corpus omit declarations and the
production module and resource surface. There are only three
supported task families. Their empirical reweighting cannot
establish population confidence intervals.

## Decision boundary and recommendation

Take the measured differences as evidence about the recorded
candidate-selection workflow and syntax cards. The pinned model,
native tokenizer, independent graph and repair results address
the earlier pilot's missing reproducible settings and cost
boundary. The ordering of the primary and diagnostic protocols is
unverified. A fresh comparison must separate those analyses in advance.
A recommendation about a general user-facing profile
requires a broader matched task corpus and actual ordinary
Toolchain gates.

## Draft impact and traceability

The result contributes to [PLAN §7.9](../../../PLAN.md#79-ai-oriented-syntax-experimentation-and-mcp-session-observability-rt-31)
and the [Stage 7 registry](../../research-management/registry/stage-7.json).
It changes no [ADR-022](../../../draft/adr/022-syntax-dialects-and-shared-semantics.md) rule.

## Reproduction and quality-gate review

Use CPython 3.12.14, pinned TinyStories assets, GCC 14.2.0,
Guidance 0.3.1 and LLGuidance 1.5.0. The
[runner](PINNED-PROFILE-TRIALS-01/run.py) verifies exact Git and
weight identities. Install the documented dependencies in the running
Python environment or set `PYTHONPATH` to the directory holding them.
The [analyzer](PINNED-PROFILE-TRIALS-01/analyze.py)
recomputes paired evidence and regenerates the chart from
retained timings. Fresh elapsed values depend on host load. In addition to the primary
receipts, the analyzer verifies [diagnostic timing](PINNED-PROFILE-TRIALS-01/diagnostic-timing.json)
and exact primary-to-diagnostic prompt and option correspondence.

```sh
study=research/language-design/RT-31/PINNED-PROFILE-TRIALS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" taskset -c "$RESEARCH_CPU" python3 -B "$study/run.py" \
    --assets "$MODEL_ASSETS" --timing "$out/timing-$seed.json" \
    | cmp - "$study/evidence.json" || exit 1
done
python3 -B "$study/controls.py" \
  | cmp - "$study/controls.json"
PYTHONHASHSEED=37 taskset -c "$RESEARCH_CPU" python3 -B "$study/run.py" \
  --diagnostic --assets "$MODEL_ASSETS" --timing "$out/diagnostic-timing.json" \
  | cmp - "$study/diagnostic.json"
MPLCONFIGDIR="$out/mpl" python3 -B "$study/analyze.py" "$study" --chart "$out/timing.svg" \
  | cmp - "$study/summary.json"
cmp "$out/timing.svg" "$study/timing.svg"
```

Q1–Q3 preserve exact input identity, matched acquisition and
scope. Q4 covers independent graph, effect, refusal and cost
checks. Q5 preserves the model and production boundaries.
Hosted rendering and separate human review remain pending.
