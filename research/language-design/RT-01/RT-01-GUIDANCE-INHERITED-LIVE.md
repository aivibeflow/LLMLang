# Whole and operation-first prompts for live dependent edits

- **Registry study ID** `guidance-dependent-fields`, criterion c2
- **Experiment** GUIDANCE-INHERITED-LIVE-01
- **Status** Complete for the live orchestration pilot
- **Baseline** `0bbb18f085bb698f70aa097c48a192b5d7f0ee54`
- **Evidence type** Live inherited assistant calls with an independent finite edit reader
- **Decision status** Exploratory. Criterion c2 remains open for live Guidance decoding.

## Problem and hypotheses

The [Guidance Mock comparison](RT-01-GUIDANCE-DEPENDENT-EDITS.md)
uses two operations with distinct legal field domains. Both whole
dependent and staged dependent grammars preserve compatible replies. The
live question is whether asking for the operation first prevents errors
on held-out tasks, and which observable resources the extra stage costs.

## Prior art and alternatives

The published experiment applies actual Guidance constraints to a
deterministic local Mock. Here a live inherited assistant receives those
same kinds of dependent rules as prompt instructions, with new literals
and current revisions. Whole prompting gives the complete rule once.
Operation-first prompting freezes the first reply's choices before a
second request. The ordinary Python interpreter did not have Guidance
installed, and the inherited assistant interface exposes no constrained
decoder or logits adapter. The experiment covers prompt orchestration.
A package-backed live model with a supported grammar interface remains
the direct comparison for Guidance.

## Formal model and assumptions

Each tested catalog row has a requested operation, allowed field and
value domain, and one current revision. A proposed row passes only if
it is structurally closed, has a compatible operation and field, names
the current revision, and exactly implements the requested selection.
The reader neither repairs responses nor infers omitted fields.
A separate comparison composes the staged operation and fields only
after their exact case keys and order agree.

```mermaid
flowchart LR
    C["Same four public tasks and operation domains"] --> W["Whole proposal"]
    C --> S["Select operations"]
    S --> F["Carry exact selections into dependent field call"]
    W --> R["Independent closed reply and requested edit checks"]
    F --> R
```

Both routes share a two-call cap for the batch. Whole starts with one
call and uses the second only for a semantic or structural refusal.
The staged path budgets one call per stage. Calls are counted across
the batch. The four case rows do not provide four independent
generations for each route.

## Completion criteria and evidence

| Criterion and observable test | Falsifier | Result | Remaining work |
| --- | --- | --- | --- |
| c2 · Compare held-out edits, actual calls, inconsistent fields, independent acceptance and cost under matched live settings | Different requests or hidden correction change the comparison, or the reader admits the wrong dependent edit | Both routes accept all four rows. Whole needs one call, staged needs two. The machine receipt validates exact prompts and responses and independently refuses three changed controls. | Run both package-backed dependent grammars through the same pinned comparable live decoder, check broader held-out batches and obtain inference cost at the instrumented boundary. |

## Experiments and method

The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) found the protocol and results together at `8b162e75`.
The reported registration `09b16809` is unavailable, so its timing
relative to the producer calls is unverified. The published
[protocol](GUIDANCE-INHERITED-LIVE-01/protocol.json) specifies the [tasks](GUIDANCE-INHERITED-LIVE-01/tasks.json),
[prompts](GUIDANCE-INHERITED-LIVE-01/prompts.json), two-call cap and
outcome policy. Whole and staged operation selection used distinct
isolated collaboration children started without conversation history
and with the inherited model and reasoning defaults. The staged second
request used the original staged child and named its exact selection
in compact JSON. The [delivery record](GUIDANCE-INHERITED-LIVE-01/live-replies.json)
retains every issued prompt and visible final reply. No deviation was
recorded. The deployment identity, timing and token accounting are
unavailable through this capture.

## Results and evidence classification

| Route | Independent acceptances | Inconsistent fields | Actual calls per batch | Reply bytes per batch | Calls and reply bytes per accepted edit |
| --- | ---: | ---: | ---: | ---: | --- |
| Whole | 4/4 | 0 | 1 | 368 | 0.25 calls, 92 bytes |
| Operation first | 4/4 | 0 | 2 | 447 | 0.50 calls, 111.75 bytes |

Both routes produce equal closed output rows. The difference of 79
visible UTF-8 bytes counts the separate operation reply and field
reply. The successful whole reply needed no correction, so only
three calls were actually issued. The table summarizes categorical
acceptance and small exact resource counts without a chart.

### Negative results, rejected options and UNKNOWN

The reader independently refuses a mismatched field, a stale revision
and a legal but wrong value. These are offline controls over captured
data. Neither live route produced those failures. The staged route
showed no observed acceptance advantage here. The output bytes and
call counts do not establish compute, token, pricing or latency.

## Limitations and threats to validity

There is one batch per arm. The fixed roster includes body and provider
operations, ordinary decoys and different revisions. It supplies no
format robustness sample, task-scale trend or measured external
dependency lookup. The two stage calls occur in one child with
the first context retained. The independent reader checks the exact
synthetic edit contract. No Toolchain authoring, proof admission or
publication occurs.

## Decision boundary and recommendation

Use this result as an observable live cost and acceptance slice.
It does not distinguish whole and staged acceptance on harder edits
or measure Guidance decoding. The next matched comparison can use
the exact whole dependent grammar and an actual operation-first
Guidance constraint over the same frozen hosted or local model
identity, with cases whose permissible fields depend on an actual
selected catalog state. Record invalid proposals, accepted edits,
inference calls and measured resources. Keep c2 open.

## Draft impact and traceability

This report extends [PLAN §4.1](../../../PLAN.md) and
the [authoring study registry](../../research-management/registry/model-assisted-authoring.json).
It changes no authoring rule.

## Reproduction and quality-gate review

The [reader](GUIDANCE-INHERITED-LIVE-01/check.py) uses CPython 3.12.14.
The [receipt](GUIDANCE-INHERITED-LIVE-01/evidence.json) records exact
prompt and response hashes and independently recomputed outcomes.
Replay does not make new live calls.

```sh
study=research/language-design/RT-01/GUIDANCE-INHERITED-LIVE-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" | cmp - "$study/evidence.json" || exit 1
done
```

Q1–Q3 cover the exact protocol, capture and scope. Q4 covers the
independent reader and refusal controls. Q5 preserves the distinction
from actual Guidance decoding. Hosted diagram rendering and separate
human review remain pending.
