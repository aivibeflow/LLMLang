# Development-only instruction selection and live held-out edits

- **Registry study ID** `dspy-instruction-optimization`, criterion c2
- **Experiment** DSPY-INHERITED-LIVE-01
- **Status** Partial evidence for c2. The selection chronology remains unverified.
- **Outcome** The development selector retained the original instruction.
- **Baseline** `023b7f5d98db3771dc1b29123c0821b8d3703c42`
- **Evidence type** Live proposal, development and editing calls with an independent reader and actual offline COPRO scoring
- **Decision status** Exploratory

## Problem and hypotheses

Instruction optimization can consume extra calls and select an
instruction that fails to improve unseen edits. A comparison must
hold out the evaluation inputs before selecting the instruction,
separate first replies from repairs, and check actual semantic and
revision scope separately. This pilot tests whether a live-proposed
instruction improves the selected workflow on two synthetic scalar
edit families.

## Prior art and alternatives

The [scripted DSPy comparison](RT-01-DSPY-INSTRUCTION-REPLAY.md)
used actual COPRO wiring and a real Toolchain gate with DummyLM
outputs. Here the archived assistant transcripts supply an instruction
and proposals. Independent host logic selects the candidate under
the frozen metric. The released COPRO implementation separately
replays those captured responses through its DummyLM adapter to
check scoring and selection. COPRO did not contact the inherited
assistant service directly.

## Formal model and assumptions

An edit is accepted only if the reply uses the closed JSON shape,
preserves the exact current revision, satisfies an independently
expressed arithmetic oracle at every integer from −12 to 12,
and changes only the permitted parsed source subtree. A
value-equivalent rewrite can fail the last check. The experiment
requires a negative offset to remain an addition where the task
explicitly preserves addition and multiplication structure.

```mermaid
flowchart LR
    D["Development packet only"] --> P["Fresh child proposes one instruction"]
    P --> S["Two live development evaluations"]
    S --> F["Freeze winner by acceptance and reply bytes"]
    S --> C["Offline actual DSPy COPRO replay"]
    H["Separate held-out precedence and branch packets"] --> V["Balanced fresh baseline and exploratory alternative calls"]
    F --> V
    V --> G["Independent revision, value and exact edit scope checks"]
    G --> R["One same-child repair for refused cases"]
```

The same instruction-independent task packet reaches both evaluation
arms within each family. Byte counts are visible UTF-8 message
sizes, without hidden system text or context-window expansion.

## Completion criteria and evidence

| Criterion and test | Falsifier | Result | Remaining work |
| --- | --- | --- | --- |
| c2 · Develop without held-out data and compare original and frozen prompts, including repairs, regression, uncertainty and optimization cost | The proposer sees an evaluation task, substantive wrong edit is accepted, or an optimization or retry call is excluded | Development selected the original in a byte-count tie-break. The archive contains both distinct instructions, with no verifiable timestamp for selection. The alternative comparison is exploratory because it lost selection. | Repeat with a verifiable protocol and selection history, pinned producer, independent verification and measured inference costs. |

## Experiments and method

The original report cited `3a776ffe` for the [protocol](DSPY-INHERITED-LIVE-01/protocol.json)
and [fixture](DSPY-INHERITED-LIVE-01/fixtures.json), and `89eaa8dc` for the
[development decision](DSPY-INHERITED-LIVE-01/freeze.json). Neither revision
resolves in the branch history reviewed at `880badf2`. The first reachable
commit containing these records, `b4e986e7e8e70698edc0621506a633986cccb67a`,
also contains the [development capture](DSPY-INHERITED-LIVE-01/development-replies.json)
and [held-out capture](DSPY-INHERITED-LIVE-01/heldout-replies.json).
The recorded winner can be recomputed. The history cannot establish
that selection preceded the evaluation calls.

The [audit](DSPY-INHERITED-LIVE-01/check.py) reconstructs the development
decision from the proposer and two development replies and checks every
field of the saved decision. The visible development prompts contain
only the development examples. The seven distinct agent labels cover
these three roles and four held-out conversations. The precedence family
uses original first and the branch family uses alternative first. The
audit checks every logged attempt against the graded calls, including
the single repair under the same label with feedback for the refused
case. Labels and visible text alone cannot establish session isolation,
hidden context, or the absence of calls outside the archive.

## Results and evidence classification

Both development replies accepted 3/3 edits. The original's
162 response bytes beat the alternative's 198 under the
recorded tie-break. The [COPRO replay](DSPY-INHERITED-LIVE-01/copro-evidence.json)
agrees using the same acceptance-then-bytes ordering. These
two bounded offline candidate calls and the replayed proposal
are excluded from the actual model-call count.

| Evaluation instruction | First acceptance | After at most one repair | Model calls | Visible prompt bytes | Visible reply bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original and frozen winner | 5/6 | 6/6 | 3 | 1,826 | 402 |
| Exploratory alternative | 6/6 | 6/6 | 2 | 1,809 | 438 |
| Live optimization overhead | — | — | 3 | 2,045 | 521 |

The frozen workflow takes six actual calls, 3,871 visible prompt
bytes and 923 response bytes including optimization. That is one
call, 645.17 prompt bytes and 153.83 response bytes per independent
acceptance. Comparing both held-out arms and carrying out the
selection required eight actual calls. These accounting units are
not tokenizer, compute or billed costs.

The alternative's first-pass paired difference is zero in the
branch family and +1/3 in the precedence family. Enumerating the
four ordered resamples of two family blocks yields first-pass
differences of 0, 1/6, 1/6 and 1/3. All repaired differences are
zero. These are descriptive empirical resamples. Two observed
family blocks are insufficient for an inferential confidence interval.

### Negative results, rejected options and UNKNOWN

The only initial discordance is precedence h1. The original
returned `2 * (x - 4)`, which agrees in value at every checked
input and loses the requested addition node. The same recorded conversation
then returned `2 * (x + -4)`, admitted by the prespecified
scope check. The alternative already preserved the addition.
There are zero opposite-direction regressions and zero residual
failures after repair. Under a post hoc value-only interpretation
both instructions agree at first pass. Offline controls separately
falsify stale revision, arithmetic and exact scope.

## Limitations and threats to validity

The held-out edits are public synthetic expressions, not ordinary
verified Toolchain publications. There is one live generation
per family and instruction before any repair. The model build,
sampler state, provider usage, hidden context and latency are
unavailable. The byte tie-break favors the response presentation
observed in each development batch. Compact formatting is not
evidence of a more general semantic instruction. The COPRO
adapter replay checks the optimizer but cannot authenticate
what a live serving stack did internally.

## Decision boundary and recommendation

The scoped optimizer retained the original. The exploratory gain
of one exact-scoped first-pass edit disappeared after one repair
and is sensitive to the declared source policy. This pilot gives
no basis to adopt either instruction as a production default.
For c2, publish the protocol and development inputs before the next
trial. Archive the selected instruction and development ledger in a
separate durable commit before releasing fresh held-out tasks. Preserve
the commit chain and bind every request and response to its phase,
session and selection revision. Repeat with a pinned model and sampler,
separate family blocks, ordinary Toolchain verification and measured
inference resources. Account for selection and evaluation separately.

## Draft impact and traceability

The experiment advances [PLAN §4.1](../../../PLAN.md#41-model-assisted-authoring)
and the [authoring registry](../../research-management/registry/model-assisted-authoring.json).
It leaves existing checks and authoring decisions in force.

## Reproduction and quality-gate review

CPython 3.12.14 reproduces the [main receipt](DSPY-INHERITED-LIVE-01/evidence.json).
DSPy 3.5.1 reproduces the offline optimizer receipt, without
submitting any model requests. Use the retained released package
environment and local cost map. Both have been verified at Python
hash seeds 37 and 91.

```sh
study=research/language-design/RT-01/DSPY-INHERITED-LIVE-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --freeze \
    | cmp - "$study/freeze.json" || exit 1
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    | cmp - "$study/evidence.json" || exit 1
  LITELLM_LOCAL_MODEL_COST_MAP=true PYTHONPATH="$DSPY_DEPS" PYTHONHASHSEED="$seed" \
    python3 -B "$study/copro.py" | cmp - "$study/copro-evidence.json" || exit 1
done
```

Q1–Q3 trace the development freeze, exact captured packets and
separate evidence classes. Q4 preserves independent arithmetic,
scope controls and paired outcomes. Q5 keeps integration and
inference costs visible. Hosted diagram rendering and independent
human review remain pending.
