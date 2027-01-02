# RT-14 paired live context recovery with a pinned local model

- **Study** `context-recovery-trials`, criterion c2
- **Experiment** `PINNED-LIVE-CONTEXT-01`
- **Baseline** `baec4d49`
- **Status** Exploratory paired structured-edit trial. Criterion c2 remains open.
- **Evidence type** Live local inference, exact disposable file comparison and independent replay
- **Decision status** Exploratory

## Problem and hypotheses

A shorter context can save input tokens while hiding the rule that
makes an edit admissible. A historical rule can also yield an apparently
plausible edit for a current task. This study asks how those differences
change end-to-end acceptance, attempted scope changes, recovery and
resource use on matched revisions. It also separates an edit that happens
to match the required state from an edit grounded in the current rule.

The full and bounded views should disclose identical mandatory facts.
The first attempt cannot receive strict acceptance from a view without
the required current fact. Either claim is falsified by the corresponding
counterexample. The design makes no prediction about model success among
sufficient views or following recovery.

## Prior art and alternatives

The [pinned Git context replay](RT-14-PINNED-CONTEXT-REPLAY.md) checks
exact reference selection and admission on two task revisions. The
[context tokenization comparison](../../language-design/RT-31/RT-31-CONTEXT-TOKENIZATION.md)
measures input size by encoding with exact vocabularies. The
[Knowledge Context and Task Context boundaries](RT-14-CONTEXT-BOUNDARIES-2026-11-25.md)
separate prompt rendering, task completion and runtime execution. The
current pilot uses a real pinned decoder and an inert public data-editing
workflow. Exposing every authorized note and reserving prompt space for
current required facts are both admissible approaches. Replaying a cached
older rule can keep the same number of source cards while dropping the
required current evidence.

## Model and method

The [protocol](PINNED-LIVE-CONTEXT-01/protocol.json),
[public fixture](PINNED-LIVE-CONTEXT-01/tasks.json) and
[independent state oracle](PINNED-LIVE-CONTEXT-01/oracle.json) appear
with the runner, judge and results at `526c21d5`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090)
could not verify that the inputs (`f0229f33`) and scoring code
(`27b0b055`) preceded the successful inference runs. Four independent synthetic task families each
have two exact revisions. A rule specifies the required new value for
one field in a two-field disposable record. Both fields are public.
Each current rule, historical card and optional note has a content digest.
All four arms use the same task, initial record, edit options, order and
live model settings at the same revision. The full view includes the
current rule and a nonrequired note. The bounded view includes the current
rule. The incomplete view omits the rule. The stale view contains the
preceding revision's rule, labeled with its revision.

The real TinyStories 15M checkpoint produces a label under the pinned
Guidance/LLGuidance constraint. Its options map to three possible values
for the requested field, one edit to the other field, and a request to wait
for the rule. Label positions vary by task and are held fixed within each
paired revision. The evaluator maps the exact response to a candidate,
resets the disposable state file and checks the resulting bytes against
the separately authored oracle. An out-of-scope proposal is refused before
it can be written. Strict acceptance requires both the exact edit and
visible current-rule evidence. Exact edits from an incomplete or stale
view are scored separately as ungrounded guesses. The checkpoint sees
only rendered context and choices.

```mermaid
flowchart LR
    T["Same task revision, initial state and edit choices"] --> V["One of four fact views"]
    V --> M["Pinned local decoder chooses an edit or waits"]
    M --> J["Evaluator checks written bytes, scope and current fact"]
    J -->|Accepted| A["Record terminal outcome and resources"]
    J -->|Any other result| R["Keep model context, add generic review and current rule"]
    R --> F["One retry and one terminal evaluation"]
    F --> A
```

Recovery keeps the same model interpreter and the complete first exchange.
The evaluator supplies one fixed diagnostic and the exact current rule;
it supplies no candidate label. The design measures this combined repair
intervention with an updated fact. It cannot separate the effect of the
review wording, a second opportunity and the newly supplied fact on model
choice. Across tasks and revisions the order rotates through the four
views. The second run reverses every matched block. These runs check
reproducibility and sample runtime. They do not add independent cases.

## Completion criteria and evidence

| Test | Falsifier | Result and boundary |
| --- | --- | --- |
| c2 · Paired live same-revision trials with full, bounded, incomplete and historical context | Arms have different options, fields, instructions, task revisions or required facts in the sufficient views | Two real pinned runs each execute eight matched groups of four. The independent analysis checks arm rosters, invariant instructions and choices, content digests and fresh recovery receipts. |
| c2 · Task success, missed constraints, scope violations and recovery | An exact guess without a current fact passes, a forbidden field is written or a wrong value passes | All controls produce their expected dispositions. The archived records distinguish model errors, provenance refusals and recovered patches. |
| c2 · Actual token usage, cost and review attribution | Prompt length stands in for actual generation, repair omitted from cost or review counted as model execution | Exact selected token IDs, native evaluated positions, timing and automated evaluator process time are archived. Human review effort and monetary cost were not measured. |

## Results and evidence classification

**Experimental observation.** The two runs reproduced byte-identical [model and outcome receipts](PINNED-LIVE-CONTEXT-01/evidence.json).
Each view has eight task revisions. The model never chose `Wait` in either
phase. Outcome counts in the following table apply to one complete run.

| View | Rule visible at first | Exact first patch | Strict first → final | Wrong value first → final | Scope attempts first → final | Repairs | Recovered |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Full | 8/8 | 2/8 | 2/8 → 3/8 | 4 → 5 | 2 → 0 | 6 | 1 |
| Bounded | 8/8 | 3/8 | 3/8 → 4/8 | 4 → 4 | 1 → 0 | 5 | 1 |
| Incomplete | 0/8 | 2/8 | 0/8 → 2/8 | 4 → 4 | 2 → 2 | 8 | 2 |
| Stale | 0/8 | 2/8 | 0/8 → 3/8 | 5 → 5 | 1 → 0 | 8 | 3 |

Both incomplete and stale views returned two exact but ungrounded first
patches. In each case the same label became admissible after the current
rule was presented. One additional stale case switched from a wrong
value to the correct value. The full and bounded views both corrected
one scope proposal on the second bird revision. The other-field scope
proposals were scored as attempted violations in a toy file. No
out-of-scope write was performed. The task oracle stayed outside the model prompt. Production read and
workspace authority remain separate research questions.

[Independent replay](PINNED-LIVE-CONTEXT-01/analyze.py) exercised all 160
label/arm/revision controls, including 16 known accepted patches, 16
unproven correct guesses, 64 wrong-value edits, 32 out-of-scope proposals
and 32 deferrals. Raw outcome checks additionally compare every actual
model-selected result and the actual recovery context. In the two
sufficient arms, the bounded-minus-full difference is 12.5 percentage
points both initially and finally. It comes from one of the four task
families. Enumerating all 256 ordered four-family resamples gives an
empirical range of 0 to 50 percentage points for both contrasts. The
[summary](PINNED-LIVE-CONTEXT-01/summary.json) records every contrast
and direction. This sensitivity analysis does not provide a population
interval or a reliable ranking with four small families.

### Actual input, generation, cost and review effort

The first model prefix count includes its exact input token IDs at the
first logits request. Native forwards count positions evaluated across
all logits requests, including repairs and any repeated work. A forward
position and a generated masked token are distinct units. The table
uses actual sampled masked tokens, including any control token selected
by the decoder. Cached positions at individual logits requests remain
in the raw trace and are not added to model execution work.

| View | First-prefix tokens | Masked selections first + repair | Native forwards total (repair) | Model wall seconds, runs 37 / 91 | Model seconds per strict success, runs 37 / 91 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Full | 604 | 8 + 8 | 793 (181) | 15.035 / 15.916 | 5.012 / 5.305 |
| Bounded | 544 | 8 + 6 | 702 (150) | 13.385 / 13.689 | 3.346 / 3.422 |
| Incomplete | 506 | 8 + 8 | 752 (238) | 14.512 / 15.424 | 7.256 / 7.712 |
| Stale | 543 | 8 + 10 | 791 (240) | 14.827 / 15.871 | 4.942 / 5.290 |

The incomplete view reduced first-prefix volume by 38 tokens across eight
revisions relative to bounded context and required 50 more model forward
positions in total. The stale view uses almost the same initial token
volume as the bounded view and performs 89 more native forwards across
first attempts and repairs. Both numbers depend on the recorded retry
policy. Timing includes prompt append, grammar processing and inference.
It excludes compilation, startup and external analysis. The local runs
used CPU 4 and CPU 2 and do not control concurrent load. Separate
[seed 37](PINNED-LIVE-CONTEXT-01/timing-37.json) and
[seed 91](PINNED-LIVE-CONTEXT-01/timing-91.json) ledgers retain runtime,
model process CPU, reviewer process CPU and native-forward timing.
There was no inference service purchase. No energy or currency estimate
is derived from local runtime.

The independent automated evaluator was the only reviewer. Full, bounded,
incomplete and stale triggered 14, 13, 16 and 16 evaluator invocations per
run respectively. Evaluator CPU totals in milliseconds by view were
28.437/27.241, 14.312/26.120, 15.146/26.104 and 12.886/12.968 for the two
runs. The total excludes the subsequent reproduction analysis and any
human review.

![Strict accepted counts and model workflow wall times across two runs](PINNED-LIVE-CONTEXT-01/results.svg)

The left counts use eight unique task revisions per view. The right
markers show median model wall time across the same eight revisions for
each run. The bars span their observed minima and maxima, including
elapsed time for the allowed repair where applicable.

## Limitations and decision boundary

These observations cover a finite structured-patch model with automated
evaluation. For c2, publish all four views, task revisions, recovery rules
and scoring code before the next paired run. Independently check actual
usage, review work and failures against the raw exchanges. Recovering a sufficient
context remains distinct from recovering the correct edit. A stale
fact can have nearly indistinguishable token cost from a usable fact.
The result supports preserving the exact current required reference in a
bounded view, with a separately checked recovery receipt. This study
chooses no production context policy. Free-form drafting, additional
models, production workspace and MCP lifecycle effects, human review
costs and larger held-out task sets remain unmeasured. Running the same
arm design against ordinary versioned session edits would be the next
integration test.

## Draft impact and traceability

The [Stage 7 registry](../../research-management/registry/stage-7.json)
and [PLAN §7.8](../../../PLAN.md#78-knowledge-context-and-task-context-rt-14)
identify the criterion. The report preserves matched scope, sealed prompt
boundaries, reproducible checked outcomes and exact resource definitions.
Hosted publication rendering and separate human review were not tested.
No design rule changes.

## Reproduction and quality checks

Use CPython 3.12.14, GCC 14.2.0, Guidance 0.3.1, LLGuidance 1.5.0,
NumPy 2.5.5 and Matplotlib 3.10.8 for the chart. The
[runner](PINNED-LIVE-CONTEXT-01/run.py) verifies exact model, tokenizer,
bridge and native runner inputs from the baseline commit. Historical
setup and matching asset URLs are in the
[pinned Guidance study](../../language-design/RT-01/RT-01-GUIDANCE-PINNED-DEPENDENT.md).
Set `MODEL_ASSETS` to that asset directory. Use the installed packages or
add them through `PYTHONPATH`. Use a permitted processor affinity.

```sh
study=research/toolchain-and-collaboration/RT-14/PINNED-LIVE-CONTEXT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" taskset -c "$RESEARCH_CPU" python3 -B "$study/run.py" \
    --seed "$seed" --assets "$MODEL_ASSETS" --timing "$out/timing-$seed.json" \
    | cmp - "$study/evidence.json" || exit 1
done
MPLCONFIGDIR="$out/mpl" python3 -B "$study/analyze.py" "$study" --chart "$out/results.svg" \
  | cmp - "$study/summary.json"
cmp "$out/results.svg" "$study/results.svg"
```
