# RT-01 — SGLang branching and schema on pinned local inference

**Registry study ID** `sglang-generation-and-branching` · c3

**Experiment** `SGLANG-PINNED-INFERENCE-01`

**Baseline** `010724e976153ef454fc5ba687a252983eac7222`

**Preregistration** `b26acdb7730d41590e38ba7d7e3534b59bbad841` and context amendment `339c9969`

**Evidence type** Local generation and independent staged-edit checks

**Decision status** Exploratory · **Updated** 2026-12-20

## Question and modes

Can schema constraints increase independently accepted staged edits
at equal attempt budgets, and does branching through the SGLang
frontend change the result independently of the grammar? These are
different factors. A schema restricts possible next tokens. A branch
issues downstream generations from a common prompt state.

The [frontend replay](RT-01-SGLANG-FRONTEND-REPLAY.md) used scripted
replies and checked scalar Toolchain publication. The
[revision handoff](RT-01-SGLANG-REVISION-HANDOFF.md) tested freshness at
ordinary application. Here the actual frontend obtains fresh model
samples, and the staged reference checks each reply. The
[engine protocol](RT-01-ENGINE-PREFIX-TRACE.md) covers a separate
production cache and scheduling question.

```mermaid
flowchart LR
    Cases["Three held-out requests with three suffixes each"] --> DSL["SGLang independent calls or fork and join"]
    DSL --> Endpoint["RuntimeEndpoint transports matched payloads"]
    Endpoint --> Native["Serial loopback uses actual llama2.c forward passes"]
    Native --> Constraint["Free logits or XGrammar next-token mask"]
    Constraint --> Output["Exact reply bytes and generated IDs"]
    Output --> Oracle["Independent binding, scope and ordered effect check"]
    Endpoint --> Timing["Full elapsed route and model intervals"]
    Oracle --> Timing
```

The serial backend holds the model execution strategy fixed. The
zero-token preload in each branch route is counted as an HTTP request.
Every actual generation computes its full prefix in both routes.

## Design and controls

For each held-out case, all four arms issue the same three prompt
variants. The suffixes vary only the output cue. A prompt supplies the
current binding, pre-edit body and two change requests. The schema fixes
the issued task and profile and requires two stages with a binding and
source string per stage. It supplies no edited body or correct binding.
The pinned decoder uses greedy selection, the same native tokenizer, one
CPU and identical context-adjusted reply caps within each paired trial.
A requested cap of 144 is reduced only when the 256-token context
requires it.

The [protocol](SGLANG-PINNED-INFERENCE-01/protocol.json) pins the input
fixtures, independent oracle and native bridge by Git object. The
[driver](SGLANG-PINNED-INFERENCE-01/run.py) matches four frontend file
digests with the archived source receipt. It reuses the
[pinned XGrammar and llama2.c decoder](RT-01-XGRAMMAR-PINNED-INFERENCE.md)
with 32,000 vocabulary tokens and TinyStories 15M. The actual SGLang
`RuntimeEndpoint` sends JSON over loopback. The service serializes
requests so that frontend branches cannot overwrite shared decoder
state.

Each arm attempts nine generations per replay, three variants for each
of three cases. The runner rotates the order of the four arms per case
and reverses it on replay 91. The replays use the same inputs and
deterministic argmax. They check reproducibility and timing sensitivity.

A setup attempt failed the prefill length check with an original suffix
on the longest prompt. It produced no receipt, and earlier unarchived
replies from that launch were not inspected. The amendment shortened two
suffixes and applied the length check to all slots before serving any
generation. The issued edits, oracle and arm budgets carried forward.

A separate strict reader and AST-based oracle check each issue scope and
both stages' binding, source and ordered effects over the finite
integer/Boolean grid. Every case includes an accepted control, a
different issue scope, a wrong binding and a wrong effect order. The
changed controls retain their JSON envelope. The separate
[aggregator](SGLANG-PINNED-INFERENCE-01/analyze.py) recomputes outcome and
cost summaries without importing the generator.

## Measurements

The [live receipt](SGLANG-PINNED-INFERENCE-01/evidence.json) preserves
every request, chosen token and reply byte, and the
[summary](SGLANG-PINNED-INFERENCE-01/summary.json) recomputes the paired
outcomes from it. Each arm issued nine actual requests.

| Arm | Preloads | Sampled positions | EOS / budget stops | Distinct raw replies | Accepted edits |
| --- | ---: | ---: | ---: | ---: | ---: |
| Independent, free | 0 | 774 | 7 / 2 | 8 | 0/9 |
| Fork, free | 3 | 774 | 7 / 2 | 8 | 0/9 |
| Independent, schema | 0 | 1,065 | 0 / 9 | 8 | 0/9 |
| Fork, schema | 3 | 1,065 | 0 / 9 | 8 | 0/9 |

For each combination of schema and slot, both routes sent identical
generation requests and returned identical token IDs and bytes across
all nine pairs. Free versus schema changed all nine outputs in each
route. Every constrained reply opened the object and its first key,
then emitted only whitespace until the common context-adjusted cap.
All free replies also failed the strict reader. All three independently
constructed valid controls passed. All nine binding, scope and
order mutations were rejected.

The 1,248 prompt IDs per arm account for all nine input sequences,
including their first and last positions. Counting the decoder's actual
loop bounds gives 2,013 forward positions per free arm and 2,304 per
schema arm. The paired difference of 291 positions is 14.5% of the free
forward count. The branch preload accounted for no decoder positions.

Elapsed costs sum three synchronous case routes through independent
validation. These include HTTP and all model request work, with
parallel frontend requests serialized by the endpoint. The two replay
archives record timing and attempt order separately.
[Timing 37](SGLANG-PINNED-INFERENCE-01/timing-37.json) ·
[Timing 91](SGLANG-PINNED-INFERENCE-01/timing-91.json)

| Arm | Replay 37 total | Replay 91 total | Cost per accepted edit |
| --- | ---: | ---: | --- |
| Independent, free | 53.78 s | 83.93 s | Undefined |
| Fork, free | 42.53 s | 77.69 s | Undefined |
| Independent, schema | 71.69 s | 92.87 s | Undefined |
| Fork, schema | 50.27 s | 107.14 s | Undefined |

![Bars show total seconds per nine attempts in the four arms for both replays.](SGLANG-PINNED-INFERENCE-01/timing.svg)

All arms had zero accepted edits, so there is no elapsed-seconds
denominator for an accepted edit. Schema increased elapsed time with
both orchestration routes on both replays. The branch-versus-independent
difference reversed for the schema arm. Native forward time accounts
for at least 97% of the recorded total in every arm. The wall times show
a sizeable host load sensitivity at the same decoded work and cannot
isolate a frontend speed effect. Mask construction and application
inside those totals range from 0.40 to 1.00 seconds across the four
schema arm observations.

The common setup was 0.74 and 2.53 seconds in the two replays. A
[separate setup diagnostic](SGLANG-PINNED-INFERENCE-01/setup-cost.json)
on another CPU in the same executor measured 26.41 milliseconds total
for the three schema compilations. The diagnostic
[script](SGLANG-PINNED-INFERENCE-01/setup_cost.py) uses the same compiler,
schema bytes and cache setting and performs no generation. That
diagnostic and common initialization are tracked outside the per-arm
route totals. They are not estimates of cached server setup.

## Decision and limits

A verified edit here means acceptance by the pinned independent staged
reference. The corpus is a finite held-out slice. The small base
checkpoint and serial decoder limit conclusions about instruction
models, ordinary Toolchain publication, GPU scheduling, and cache-enabled
SGLang. Earlier scalar publication and freshness checks provide separate
evidence. Serving throughput and KV telemetry stay open. No default
authoring, grammar or verification policy changes.

## Reproduction

Use CPython 3.12.14, GCC 14.2.0, the pinned SGLang source
`40fa10022ceab0c782dd59ce956b70551fbb5c1c`, XGrammar 0.2.9 and CPU Torch
2.7.1. Include the frontend and its Python dependencies on the import
path. Use the exact model and tokenizer identified by the
[prior decoder report](RT-01-XGRAMMAR-PINNED-INFERENCE.md). Reproduce
categorical evidence against the named Git inputs. Host timings vary. For the
setup diagnostic, run `setup_cost.py --assets "$MODEL_ASSETS"` with the
same dependencies. Compare emitted schema hashes against the exact
request strings before comparing elapsed time.

```sh
study=research/language-design/RT-01/SGLANG-PINNED-INFERENCE-01
out=$(mktemp -d)
for seed in 37 91; do
  TVM_FFI_DISABLE_TORCH_C_DLPACK=1 PYTHONHASHSEED="$seed" \
    taskset -c "$RESEARCH_CPU" python3 -B "$study/run.py" --seed "$seed" \
    --assets "$MODEL_ASSETS" --timing "$out/timing-$seed.json" \
    | cmp - "$study/evidence.json" || exit 1
done
MPLCONFIGDIR="$out/mpl" python3 -B "$study/analyze.py" "$study/evidence.json" \
  "$study/timing-37.json" "$study/timing-91.json" --chart "$out/timing.svg" \
  | cmp - "$study/summary.json"
cmp "$out/timing.svg" "$study/timing.svg"
```

See [PLAN §4.1](../../../PLAN.md#41-model-assisted-authoring) and the
[authoring registry](../../research-management/registry/model-assisted-authoring.json)
for the relationship to the original criterion.
