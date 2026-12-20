# XGrammar staged edit masks on a production vocabulary

- **Registry study ID** `xgrammar-conformance`, criterion c3
- **Experiment** XGRAMMAR-STAGED-MASK-01
- **Status** Complete for isolated real-tokenizer conformance and timing. Criterion c3 remains open.
- **Outcome** Whitespace policy changes attainable replies on one frozen staged workload.
- **Baseline** `51c6cc70fc15581d8652d68a9459fd76190bd47a`
- **Evidence type** Released matcher and token-mask execution, paired CPU timing and fixed candidate selection
- **Decision status** Exploratory

## Problem and hypotheses

A production vocabulary changes how many tokens can complete a
grammar prefix. Generating the next-token mask may consume more
work than checking one proposed token. Neither operation verifies
the intended edit. This study checks both mask and matcher on exact
held-out response bytes, isolates the grammar whitespace option, and
measures the paired cost of adding the mask at the same token steps.

## Prior art and alternatives

The [scalar XGrammar study](RT-01-XGRAMMAR-SCALAR-REPLAY.md)
compares the same released package using byte tokens. The
[inherited BAML trial](RT-01-BAML-INHERITED-LIVE.md) supplies staged
live replies with bare, fenced and repaired formatting. This
comparison uses actual o200k_base vocabulary ranks and the same
nested schema on both routes. It contrasts exact compact separators
with optional whitespace. The archived producers used neither
route, so their replies remain inputs to a retrospective replay.

## Formal model and assumptions

The closed schema requires an issued task label from an enumerated
set, one profile name and two stage records each containing a
binding and a source. Choosing the exact issued label, expected
binding and source effect is the independent reader's work.
The grammar uses the stock RAW tokenizer interface with the
199,998 mergeable o200k_base ranks and an explicit end-of-text ID.
Reserved slots are represented by empty placeholders and are never
offered by the tokenizer. The checker obtains the mask before each
reached token prefix and checks the selected token bit against
the subsequent matcher transition, including an explicit EOS.

```mermaid
flowchart LR
    R["Pinned archived response bytes"] --> T["Exact o200k_base ordinary token IDs"]
    T --> C["Closed grammar, compact whitespace"]
    T --> W["Same grammar, optional whitespace"]
    C --> M["Check actual mask bit and parser transition"]
    W --> M
    R --> I["Independent closed reader and staged oracle"]
    M --> O["Cross-check grammar and independent results"]
    I --> O
```

The grammar changes whitespace allowance only. Field order stays
fixed in both routes. The independent reader permits JSON key
reordering and rejects duplicates. It separately checks binding,
scope, value and ordered effects over five signed inputs and both
branch states for each reached stage.

## Completion criteria and evidence

| Criterion and observable test | Falsifier | Result and evidence | Remaining work |
| --- | --- | --- | --- |
| c3 · Repeat conformance and timing on held-out staged edits with a production tokenizer, then measure accepted edits and total inference separately | Mask admits a refused next step, reported workload counts omit EOS or change on pairing, or proposed edits bypass the independent gate | Two exact package routes, 28 captured/control cases, per-prefix mask verification, isolated timings and a fixed alternative selection comparison. | A pinned model run with and without actual online masks to measure model-dependent independent acceptance, end-to-end inference time and token resources. |

## Experiments and method

The [protocol](XGRAMMAR-STAGED-MASK-01/protocol.json) and receipt first appear
together at `023b7f5d` in published history. The local reference
`347fa37c` is unavailable to verify preregistration. The protocol defines the two schema conditions,
fixed alternatives and measured boundaries. Inputs comprise all
nine archived live response texts and nineteen synthetic controls.
The [runner](XGRAMMAR-STAGED-MASK-01/check.py) checks exact Git input
blobs, retained npm archive bytes and the published XGrammar and
CPU Torch wheel digests. The original environment had a partial
Torch installation. The exact large native library was restored
from that wheel into an in-memory file before importing CPU Torch.
A regular full installation from the same wheel can reproduce the
same matcher and conformance tests.

Timing uses one logical CPU, a single compiler and Torch thread,
and the host raw monotonic clock. Each archived run has seven
paired samples per condition. Each sample processes the same
three compact positive sequences, 310 token steps including EOS.
Matcher construction and tokenization happen before the clock.
Uncached compiler preparation is measured separately.
A diagnostic run exposed a loop alternation error in the initial
timing code. The archived timing runs use explicit per-policy
within-batch route alternation, independently checked during
aggregation. The diagnostic timing had no effect on the
deterministic conformance results.

## Results and evidence classification

| Input and outcome | Compact grammar | Optional whitespace |
| --- | ---: | ---: |
| Archived live responses | 9 | 9 |
| Independently accepted live | 6 | 6 |
| Joint live acceptance | 1 | 6 |
| Reached live token decisions including EOS | 112 | 763 |
| Derived controls | 19 | 19 |
| Grammar admits on controls | 10 | 10 |
| Joint control acceptance | 3 | 3 |
| Reached control token decisions including EOS | 1,252 | 1,252 |

Every checked mask bit agrees with the matcher transition. The
optional policy admits five more correct unchanged JSON texts.
Both policies reject the three fenced live texts and the valid
reordered-property controls. Both grammar routes accept seven
semantic negatives: wrong issued tasks, wrong binding and one
equal-value wrong-order case. The independent gate rejects all
seven.

| Fixed selection policy | Independently accepted cases | Candidate paths considered across three tasks | Ordinary tokens offered across considered paths |
| --- | ---: | ---: | ---: |
| First candidate, no constraint | 0/3 | 3 | 403 |
| First compact-grammar admissible | 3/3 | 9 | 1,101 |
| First whitespace-grammar admissible | 3/3 | 6 | 794 |

The declared ranked pool orders fenced reply, archived bare retry
and compact control. Compact chooses the third candidate.
Optional whitespace chooses the second. This is an exact
comparison for that fixed pool. It supplies no learned model
sampling effects or estimated inference latency. Offered tokens
describe whole candidates. They differ from examined prefix steps
in the mask replay.

| Seed and grammar | Compiler preparation median, ms | Matcher median, μs/token step | Matcher and mask median, μs/token step | Paired mask/match ratio, median [observed range] |
| --- | ---: | ---: | ---: | ---: |
| 37 compact | 35.12 | 1.336 | 22.302 | 19.68 [12.26, 22.99] |
| 37 whitespace | 38.27 | 1.259 | 24.080 | 18.53 [15.97, 23.23] |
| 91 compact | 35.89 | 1.072 | 21.489 | 19.00 [14.21, 20.12] |
| 91 whitespace | 36.63 | 1.171 | 25.425 | 20.81 [18.53, 23.83] |

![Paired XGrammar elapsed time medians and ranges on a logarithmic scale](XGRAMMAR-STAGED-MASK-01/timing.svg)

The chart marks medians and observed extrema on a logarithmic axis.
Each displayed ratio is the median of the seven within-batch ratios.
The archived [first timing run](XGRAMMAR-STAGED-MASK-01/timing-37.json)
and [second timing run](XGRAMMAR-STAGED-MASK-01/timing-91.json) preserve
the denominator, affinity, order and raw durations. These elapsed
times measure the matched CPU loops plus their Python call overhead.
They cannot be weighed as a fraction of end-to-end inference.

### Negative results, rejected options and UNKNOWN

The mask is a syntax permission, not approval for a source edit.
Both policies admit the equal-value reversed-effect defect.
Optional whitespace does not admit arbitrary field permutations.
The compiled shape and independent closed reader remain separate.

## Limitations and threats to validity

The vocabulary, schema and candidate paths are bounded. Timing
ends before any model execution, device data transfer or logit
sampling. Compilation does not include initial tokenizer setup.
The two runs share one host, and their different timing ranges
show the scope of host variation. The archive gives no statistical
estimate for other workloads or model-serving throughput.

## Decision boundary and recommendation

Keep the whitespace policy explicit when bridging an ordinary
JSON reader to the XGrammar backend. The exact optional policy
covers five additional correct archived replies, with matching
semantic controls still required. The next c3 discriminator is
an ordinary reproducible local or authorized pinned model run
on the same held-out tasks, with fixed model weights, sampler,
output budget and decoding policy. Compare unmasked proposals,
masked proposals and any retries under the same independent
gate. Record total inference and matcher work separately.

## Draft impact and traceability

This audit contributes to [PLAN §4.1](../../../PLAN.md) and its
[authoring register](../../research-management/registry/model-assisted-authoring.json).
It sets no schema default or verification policy.

The [pinned-model comparison](RT-01-XGRAMMAR-PINNED-INFERENCE.md)
reports separate timings and a prospective per-slot gate. The current
strict reader rejects arrays and objects in either binding field. For
the byte-exact historical runner use `880badf2bbc31db96039658d7b6e9729ae80011e`.
A new run needs a published protocol before capture.

## Reproduction and quality-gate review

Use CPython 3.12.14, Node 24.22.3, XGrammar 0.2.9,
Apache TVM FFI 0.1.11, CPU Torch 2.7.1 and matplotlib 3.10.8.
The [conformance receipt](XGRAMMAR-STAGED-MASK-01/evidence.json)
reproduces byte for byte. New timing varies. The figure regenerates
from the two archived timing ledgers.

```sh
study=research/language-design/RT-01/XGRAMMAR-STAGED-MASK-01
out=$(mktemp -d)
for seed in 37 91; do
  TVM_FFI_DISABLE_TORCH_C_DLPACK=1 PYTHONHASHSEED="$seed" \
    taskset -c "$RESEARCH_CPU" python3 -B "$study/check.py" \
    --tokenizer-tools "$TOKENIZER_TOOLS" --wheels "$XGRAMMAR_WHEELS" \
    --timing "$out/timing-$seed.json" | cmp - "$study/evidence.json" || exit 1
done
MPLCONFIGDIR="$out/mpl" python3 -B "$study/chart.py" \
   "$study/timing-37.json" "$study/timing-91.json" --svg "$out/timing.svg" \
   | cmp - "$study/timing-summary.json"
cmp "$out/timing.svg" "$study/timing.svg"
```

Q1–Q3 preserve the exact artifact/workload identities and
conformance replay. Q4 checks mask versus actual transition, EOS,
proof-independent edit acceptance and timing pair rosters. Q5
keeps learned and total inference costs open. Hosted rendering
and separate human review remain pending.
