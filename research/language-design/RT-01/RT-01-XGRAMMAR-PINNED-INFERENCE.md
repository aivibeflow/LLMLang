# Pinned local model inference with and without XGrammar

- **Registry study ID** `xgrammar-conformance`, criterion c3
- **Experiment** XGRAMMAR-PINNED-INFERENCE-01
- **Status** Criterion c3 met for the declared held-out tokenizer and local-model scope
- **Baseline** `a24fdf26c692a16b28a4fa6db61fbf90ddb3a4e7`
- **Evidence type** Pinned model inference, exact grammar masking, independent staged checks and paired elapsed-time samples
- **Decision status** Exploratory

## Problem and hypotheses

A token mask can change next-token selection while it narrows
reply syntax. Its isolated execution cost and the cost of the
full constrained model session answer distinct questions. This
experiment measures both on the same held-out staged edits and
tests whether any proposed edit passes an independent source,
revision-scope and ordered-effects gate.

## Prior art and alternatives

The [staged XGrammar mask replay](RT-01-XGRAMMAR-STAGED-MASK.md)
uses actual mask computation at exact prefixes with a production
tokenizer on already generated outputs. Both grammar configurations
in that replay admitted seven format-valid semantic controls, all
refused by the independent gate. The [live BAML comparison](RT-01-BAML-INHERITED-LIVE.md)
preserves real assistant outputs on three held-out tasks, without
controlling the producer's model build. Here the pinned TinyStories 15M
checkpoint generates every measured token locally through the tokenizer
and forward implementation at upstream
[llama2.c revision 350e04fe](https://github.com/karpathy/llama2.c/tree/350e04fe).
TinyStories is a storytelling base model. Its behavior is evidence
for this exact diagnostic comparison and cannot stand for an
instruction-tuned client.

## Formal model and assumptions

The two routes share the model, native 32,000-token vocabulary,
greedy argmax, exact user message, CPU and effective output cap.
The experimental route applies the released XGrammar token mask
in place to actual model logits before choosing the next token.
Every selected token must also transition the exact grammar state.
Both routes use the same two native reserved stop IDs and retain
raw bytes up to the terminator or the bounded context limit.

The JSON grammar fixes the already issued task and profile and
requires two closed stage records. It does not encode either
source solution. Only the original state and requested edits
reach model generation. The independent gate checks exact
staged scope, value and ordered effects using the pinned gold
conditions outside the producer input.

```mermaid
flowchart LR
    T["Exact held-out prompt and native tokenizer"] --> F["Pinned llama2.c forward logits"]
    F --> U["Unconstrained greedy token"]
    F --> M["XGrammar mask then greedy token"]
    U --> A["Exact response bytes and stop condition"]
    M --> A
    A --> C["Independent parse and staged checks"]
    H["Separate evaluator data"] --> C
```

Inference timing encloses prompt encoding, prefill, model forward,
token selection, token decoding and response chunk collection. The
measurement stops before joining response bytes, UTF-8 conversion,
receipt encoding and the independent gate. Checkpoint and grammar
preparation are reported separately. Nested measured forward and
mask intervals remain parts of the whole inference time.

## Completion criteria and evidence

| Criterion and observable test | Falsifier | Result | Remaining scope |
| --- | --- | --- | --- |
| c3 · Compare held-out staged conformance, effect on independently accepted edits and total inference separately from matcher time | The routes receive different prompts, the grammar receives evaluator gold, a selected token fails the exact matcher, or mask-only timing is reported as total inference | See exact model outputs, finite independent verdicts and paired clock results below. | Broader models, stochastic policies and ordinary end-to-end publication remain unmeasured. |

## Experiments and method

The [protocol](XGRAMMAR-PINNED-INFERENCE-01/protocol.json) was frozen
at `fcfe2613`. It pins the model, tokenizer and upstream C runner,
and the published held-out task data and independent oracle. The
checksum-verified model bytes came through Git LFS from the
[public pointer at `86717a2`](https://github.com/JLucGauvrit/Inference-HW/blob/86717a2ce87aacdaff365418dff45bad4f968c17/model/stories15M.bin).
The [separate acquisition receipt](../RT-02/PINNED-SOURCE-BLIND-01/acquisition.json)
records the exact same object and pointer identity.
The producer receives a short rendering of the three original
pre-edit inputs. The runner verifies that changed answers do not
occur in the producer text. The [native bridge](XGRAMMAR-PINNED-INFERENCE-01/bridge.c)
exposes forward and decode from the exact upstream runner without
rewriting their implementations. The [experiment runner](XGRAMMAR-PINNED-INFERENCE-01/run.py)
checks the native assets, calls the actual CPU operations and
retains complete generated IDs and raw reply bytes.

The reply ceiling is 144 generated token positions per call,
further bounded by the fixed 256-position context. Each matched
condition receives a one-call warmup, followed by three paired
timing blocks per case and archive run, pinned to logical CPU 0.
Order alternates inside
each case. The next-token clock covers forward and mask work in
both routes at their actual lengths, including early EOS when
observed. Timings therefore compare whole routes, while forward
and mask components remain inspectable.

## Results and evidence classification

| Held-out task | Prompt tokens | Effective cap | Unconstrained tokens and stop | Constrained tokens and stop | Independently accepted |
| --- | ---: | ---: | --- | --- | ---: |
| Rebind | 125 | 132 | 104, reserved stop | 132, context cap | 0/2 |
| Pin | 133 | 124 | 92, reserved stop | 124, context cap | 0/2 |
| Order | 150 | 107 | 47, reserved stop | 107, context cap | 0/2 |

The unconstrained route emits prose and then stops. All constrained
responses are valid continuable JSON prefixes that repeat whitespace
immediately after the task key. None is a complete JSON proposal
or reaches a grammar stop. Both seeds produce identical prompt
tokens, output tokens and response bytes. Zero of three unique
edits are independently accepted on each route. The model repeats
do not increase the success denominator. Per-accepted-edit cost
is undefined for both routes.

| Run | Unconstrained whole inference seconds | Constrained whole inference seconds | Nested mask build and apply seconds | Shared setup seconds |
| --- | ---: | ---: | ---: | ---: |
| 37 | 37.35 | 44.12 | 0.36 | 0.58 |
| 91 | 37.54 | 45.11 | 0.42 | 0.84 |

Each run contributes nine timed calls per route and excludes warmup.
The three unique prompt cases consume 243 generated token positions
unconstrained and 363 constrained, including any stop token.
The masked route took longer mainly because it kept generating
after the unconstrained stop. Inner mask construction and application
used less than one percent of whole constrained inference in both runs.
That inner clock excludes the matcher transition after token selection.
The paired median constrained/unconstrained total-time
ratio ranges from 1.11 to 1.36 across task and run. The
[raw summary](XGRAMMAR-PINNED-INFERENCE-01/summary.json) retains
minima, medians and maxima for each timing component.

![Paired whole inference time by task and run](XGRAMMAR-PINNED-INFERENCE-01/timing.svg)

The figure shows medians and observed ranges for three pairs per
task and run. The two routes generate different numbers of tokens,
so it compares actual complete attempts at their observed lengths
without estimating equal-length per-token overhead.

### Negative results, rejected options and UNKNOWN

The constrained grammar cannot establish edit equivalence or
authorize publication. Strictly reading the original emitted bytes
avoids awarding any unissued repair or extra inferred model step.
A separate post-run [calibration](XGRAMMAR-PINNED-INFERENCE-01/calibration.json)
constructs three correct proposals outside model generation,
tokenizes them with the native tokenizer, and confirms byte
reconstruction, grammar EOS and independent acceptance.
The shortest tested paths for rebind, pin and order take 108,
107 and 105 tokens including EOS, below their respective caps.
The continuation check handles the standalone SentencePiece
dummy space explicitly. These positives establish that the
measured caps and matcher permit correct replies. The gold
strings were never passed to the producer.

## Limitations and threats to validity

One small base model, one CPU host and one greedy policy limit
external validity. The three tasks share the same typed expression
family. Timing repetitions can reveal host variation for these
bytes but cannot estimate a population success rate. This study
does not expose an external origin, private data, billed service
or corpus outside the synthetic fixtures. Source-independent
checks are finite and do not represent a production verifier.

## Decision boundary and recommendation

For this exact model and input roster, treat observable formatting,
staged acceptance and measured inference resource use as separate
results. The prior production-tokenizer prefix comparison and this actual
pinned-model contrast meet the registered comparison within their
stated scopes. Wider instruction, backend and corpus selection require
matched measurements. A later trial can compare another pinned
model against these same controls without discarding failed calls.

## Draft impact and traceability

The result contributes to [PLAN §4.1](../../../PLAN.md#41-model-assisted-authoring)
through the [authoring register](../../research-management/registry/model-assisted-authoring.json).
No production serving, grammar or verification policy is changed.

## Reproduction and quality-gate review

Use CPython 3.12.14, GCC 14.2.0, the pinned llama2.c files, XGrammar
0.2.9, and CPU Torch 2.7.1. No model conversion or external inference
is involved. The [analyzer](XGRAMMAR-PINNED-INFERENCE-01/analyze.py)
recomputes paired timing and the figure from archived data. Regenerated
timings vary with the host.

```sh
study=research/language-design/RT-01/XGRAMMAR-PINNED-INFERENCE-01
out=$(mktemp -d)
for seed in 37 91; do
  TVM_FFI_DISABLE_TORCH_C_DLPACK=1 PYTHONHASHSEED="$seed" \
    taskset -c "$RESEARCH_CPU" python3 -B "$study/run.py" --assets "$MODEL_ASSETS" \
    --timing "$out/timing-$seed.json" | cmp - "$study/evidence.json" || exit 1
done
MPLCONFIGDIR="$out/mpl" python3 -B "$study/analyze.py" "$study/evidence.json" \
  "$study/timing-37.json" "$study/timing-91.json" --chart "$out/timing.svg" \
  | cmp - "$study/summary.json"
cmp "$out/timing.svg" "$study/timing.svg"
TVM_FFI_DISABLE_TORCH_C_DLPACK=1 python3 -B "$study/calibration.py" \
  --assets "$MODEL_ASSETS" | cmp - "$study/calibration.json"
```

Q1–Q3 bind exact inputs, output capture and timing boundaries.
Q4 checks simultaneous mask/parser transition, exact output replay
and independent source scope. Q5 records the model and host limits.
Hosted rendering and separate human review remain pending.
