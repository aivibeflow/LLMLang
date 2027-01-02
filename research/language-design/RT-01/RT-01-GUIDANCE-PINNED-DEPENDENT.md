# Whole and staged Guidance decoding on a pinned local model

- **Registry study ID** `guidance-dependent-fields`, criterion c2
- **Experiment** GUIDANCE-PINNED-DEPENDENT-01
- **Status** Exploratory comparison of the declared edits. Criterion c2 remains open.
- **Outcome** Consistent dependent fields in both routes, with zero independently accepted requested edits
- **Baseline** `b7613b228c28ca207c9b0a1570a987d4fd9a68c7`
- **Evidence type** Released Guidance grammars, real local model logits, independent acceptance and paired wall timing
- **Decision status** Exploratory

## Problem and hypotheses

Generating an operation before its fields may reduce invalid
dependent choices. It may also add decoding work. A legal dependent
shape can still select the wrong operation, value or revision for
a task. This experiment compares whole and operation-first
generation with the same released constraint engine and exact
local model. It asks whether staged generation changes independent
edit acceptance or local resource use on the same held-out tasks.

## Prior art and alternatives

The [Guidance Mock comparison](RT-01-GUIDANCE-DEPENDENT-EDITS.md)
checks native constraint plumbing against scripted preferences.
The [inherited-assistant pilot](RT-01-GUIDANCE-INHERITED-LIVE.md)
compares whole and staged prompts without an actual text grammar.
The current experiment applies released Guidance and LLGuidance
constraints to TinyStories 15M native logits. It uses the official
[llama2.c revision 350e04fe](https://github.com/karpathy/llama2.c/tree/350e04fe),
its tokenizer and its official checkpoint.

## Formal model and assumptions

The input contains one public request, the current revision and a
catalog of possible operations and values. A reply has four fields:
operation, key, value and revision. The whole route emits one
dependent grammar alternative. The staged route selects the
operation, appends its required key, chooses a value from the
selected operation's domain and then chooses a revision. The
dependent legality relation and revision vocabulary are the same
in both routes.

```mermaid
flowchart LR
    I["Matched task, catalog and pinned model prefix"] --> W["Whole dependent regex"]
    I --> S["Choose operation"]
    S --> D["Force key, choose value and revision"]
    W --> E["Actual Guidance and local model logits"]
    D --> E
    E --> C["Independent operation, value and current revision check"]
```

The producer sees its task and permitted choices. The answer
record remains evaluator-side. The staged engine keeps the
same model and key/value cache across grammar segments, and
only a token sequence with an exact cached prefix can reuse
those native positions.

## Completion criteria and evidence

| Criterion and observable test | Falsifier | Result | Remaining scope |
| --- | --- | --- | --- |
| c2 · Compare matched held-out whole and staged generation, real calls, independently accepted edits, inconsistent fields and cost | Input prompt or model differs across arms, staged prefix is discarded, or a consistent but wrong proposal is counted as accepted | Both routes completed all four proposals, with no dependent inconsistency and zero accepted requested edits. Decode calls, actual native forward positions and separate elapsed costs are retained. | Publish both routes, task roster, controls and budgets before repeating the comparison. Verify the edits and per-task costs independently. |

## Experiments and method

The [protocol](GUIDANCE-PINNED-DEPENDENT-01/protocol.json)
appears with the results at `4139b8bb`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not
verify that the reported `4e63f4b9` preceded inference. The protocol
pins the official source runner,
tokenizer and LFS model bytes, and the released Guidance wheels.
The four task records are the exact prior inherited pilot
holdouts, distinct from the earlier Mock‑only literals. The
[runner](GUIDANCE-PINNED-DEPENDENT-01/run.py) applies new actual
generation to those cases. It presents each arm the same prompt,
checks the identical initial native token prefix and preserves
the source for independent lexical and edit checks.

The native tokenizer adapts SentencePiece continuation
encoding by removing its dummy byte and preserving any real
input whitespace. An initial diagnostic with Guidance's generic
recode lost the explicit BOS at that boundary. The native
adapter now retains BOS separately from exact continuation bytes.
Both measured arms use this same adapter. Released Guidance
chooses the next allowed token, without custom score boosts.

Each paired block begins with a cold model state for the arm.
The staged continuation stays in the same EngineInterpreter.
A new stage never starts a new native context. Both arms run
greedy. The whole grammar has a 32-token generation cap and the
staged selections are bounded by their finite option domains.
None reaches the cap. Each of two archived runs has one warmup
per task and arm, then three timed paired attempts on logical CPU 0 with reversed
condition order every other block. Common compilation, model
and tokenizer setup is measured separately. Whole decode
wall time starts with the exact prompt and ends on the structured
response, including grammar and native forwards. Native forward
time is a nested component.

## Results and evidence classification

Every live reply is `replace_body|body|53|r4` in both arms.
The independent gate refuses three tasks for an incorrect revision
and one for an incorrect operation/value despite the correct
revision. All outputs are dependent-field consistent. The
model never reaches a correct independently accepted edit under
either prompt/grammar mechanism, and there are no extra repair
calls.

| Metric per four-task matched batch | Whole | Operation first |
| --- | ---: | ---: |
| Completed proposals | 4 | 4 |
| Inconsistent dependent fields | 0 | 0 |
| Independently accepted edits | 0 | 0 |
| Explicit generation segments | 4 | 12 |
| Guidance completion-loop entries, including literal additions | 8 | 24 |
| Actual get_logits calls | 20 | 28 |
| Native forward positions, including prefill | 457 | 437 |
| Staged value/revision boundaries with verified prior KV prefix | — | 8/8 |

The staged path makes more local calls and forwards fewer model
positions. Guidance's parser fast-forwards and retokenizes
different portions of the finite completion as exact bytes.
The actual trace makes the number of engine calls and native token
forwards independently inspectable.

| Run | Whole / staged elapsed seconds | Whole / staged nested native forward seconds | Common setup seconds |
| --- | ---: | ---: | ---: |
| 37 | 26.07 / 28.13 | 25.49 / 26.18 | 0.86 |
| 91 | 28.23 / 27.05 | 27.55 / 25.26 | 0.99 |

Each total includes 12 timed attempts per arm, excluding warmups.
The direction of the aggregate wall-clock difference reverses
between the two runs. The paired-median staged/whole whole-decode
ratios range from 0.90 to 1.16 across case and run. We report the
observed paired ranges in the [summary receipt](GUIDANCE-PINNED-DEPENDENT-01/summary.json)
without treating them as a confidence interval or a speed claim.

![Whole and staged local decode wall times by task and run](GUIDANCE-PINNED-DEPENDENT-01/timing.svg)

The chart shows medians and observed extrema from three paired
blocks per case per run. It uses millisecond units for individual
attempts. The table sums whole route seconds at the batch level.
Nested native time does not add to the full decode interval.

### Negative results, rejected options and UNKNOWN

A coherent operation-field pair gave no accepted edit in this
controlled model. The effect of the compared staged grammar on
accepted edits is an observed tie at zero. Cost per independently
accepted edit is undefined, so the results retain actual measured
spend and the zero denominator. No provider tokens, prices or
latency claims are inferred.

## Limitations and threats to validity

The model is a small storytelling checkpoint with one greedy
policy, and the four tasks reuse one scalar proposal grammar.
The measured repeated replies are deterministic for that setup.
They give local resource observations and do not estimate a
population acceptance rate. The independent reader checks a
synthetic edit request and revision policy. A normal Toolchain
authoring or verified publication route requires separate evidence.

## Decision boundary and recommendation

The original registered c2 asks for whole versus staged live
generation, inconsistency, independent acceptance and costs.
The archive records those observations. The old pilot tasks are already
public and the protocol history cannot establish when they were chosen.
For c2, select fresh held-out cases and verify that each arm can generate
a valid edit within budget. Count all calls and report paired uncertainty
by task. The comparison does not select either grammar for deployment. A broader decision needs
more varied held-out families, at least one representative
instruction-following checkpoint and exact ordinary admission
before generalizing acceptance.

## Draft impact and traceability

This result extends [PLAN §4.1](../../../PLAN.md#41-model-assisted-authoring)
and the [authoring registry](../../research-management/registry/model-assisted-authoring.json).
No default authoring or verification behavior is changed.

## Reproduction and quality-gate review

Use CPython 3.12.14, GCC 14.2.0, Guidance 0.3.1, LLGuidance 1.5.0
and the exact official assets named in the protocol. The
[conformance receipt](GUIDANCE-PINNED-DEPENDENT-01/evidence.json)
retains all prefixes and reply fields. The two timing archives
and [analyzer](GUIDANCE-PINNED-DEPENDENT-01/analyze.py) regenerate
the categorical counts and timing figure. Fresh wall timing
varies with the host.

```sh
study=research/language-design/RT-01/GUIDANCE-PINNED-DEPENDENT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" taskset -c "$RESEARCH_CPU" python3 -B "$study/run.py" \
    --assets "$MODEL_ASSETS" --wheels "$GUIDANCE_WHEELS" \
    --timing "$out/timing-$seed.json" | cmp - "$study/evidence.json" || exit 1
done
MPLCONFIGDIR="$out/mpl" python3 -B "$study/analyze.py" "$study" --chart "$out/timing.svg" \
  | cmp - "$study/summary.json"
cmp "$out/timing.svg" "$study/timing.svg"
```

Q1–Q3 preserve exact model, tokenizer, workload and outcome
boundaries. Q4 reconstructs prefix reuse, first-prompt equality,
counts and paired costs. Q5 records model coverage and unavailable
production inference. Hosted rendering and separate human review
remain pending.
