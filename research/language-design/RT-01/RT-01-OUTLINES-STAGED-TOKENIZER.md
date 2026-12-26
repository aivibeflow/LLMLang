# Outlines staged edit constraints on a production tokenizer

- **Registry study ID** `outlines-typed-schemas`, criterion c2
- **Experiment** OUTLINES-STAGED-TOKENIZER-01
- **Status** Retrospective offline comparison, prospective c2 confirmation pending
- **Outcome** Equal schema-origin behavior and scoped grammar/reader disagreements
- **Baseline** `8b162e7541b5c85ab3c05909d80cb536e8c660c5`
- **Evidence type** Package-backed token constraint executions over archived live replies and controlled changes
- **Decision status** Exploratory

## Problem and hypotheses

Equivalent type definitions and handwritten schemas can compile to
the same generation constraint. That agreement does not imply that
every legal JSON serialization is reachable, or that its content
implements the issued edit. This experiment compares both origins
using a full released tokenizer and a separate staged edit reader.

## Prior art and alternatives

The [scalar Outlines study](RT-01-OUTLINES-SCALAR-REPLAY.md)
compares the package on a byte alphabet and scalar edits.
The [inherited BAML comparison](RT-01-BAML-INHERITED-LIVE.md)
supplies exact public held-out staged replies from actual assistant
calls. The present replay feeds those response bytes to two actual
Outlines Core indexes. It also compares the tokenizer's ordinary
segmentation with a path that uses the real vocabulary's single-byte
ranks. Neither route repairs an archived reply or makes a fresh
inference call.

## Formal model and assumptions

The two schemas require task and profile, a list of two ordered
stages, and exactly a string source and enumerated binding per
stage. A constraint accepts only if the full token sequence reaches
a final state where EOS is allowed. A separate JSON reader rejects
duplicates, extra keys and the wrong arity. The independent edit
reader checks the issued task, interprets allowed source
constructors against a separately derived arithmetic and ordered
event oracle, and checks the exact expected staged selection and
source shape. Each reached stage evaluates five signed inputs with
both branch choices.

```mermaid
flowchart LR
    A["Exact held-out replies and controlled changes"] --> O["Official o200k_base tokenization"]
    O --> H["Handwritten-schema Outlines index"]
    O --> P["Typed-schema Outlines index"]
    A --> J["Independent JSON and staged source reader"]
    H --> M["Compare grammar acceptance and transition work"]
    P --> M
    J --> C["Keep binding, scope and outcome checks separate"]
    M --> C
```

The figure separates token reachability, JSON admission and
semantic scope. A grammar admission is never a Toolchain verification
or permission decision.

## Completion criteria and evidence

| Criterion and observable test | Falsifier | Observed result | Remaining scope |
| --- | --- | --- | --- |
| c2 · Compare both schema sources over held-out staged edits using a real tokenizer, independent reader and cost per acceptance | An unroundtrippable token path or wrong staged edit is counted as jointly accepted, or either schema silently receives different text | Both indexes use actual o200k_base ranks and agree on 28 exact rows in both path representations. The independent reader distinguishes scope, binding and an equal-value effect-order fault. The receipt records exact offline resource cost per joint acceptance. | Wider grammars, model-integrated constraints and inference costs remain separate. |

## Experiments and method

The [protocol](OUTLINES-STAGED-TOKENIZER-01/protocol.json) and results first
appear together in `7e6b6ab9`. The local reference `0ba9919b` cannot
verify their ordering. It binds the original task/reply archive and
the installed package artifacts. The runner compares relevant installed
files against the retained npm archives and Python wheels. The
[tokenizer bridge](OUTLINES-STAGED-TOKENIZER-01/tokenizer.cjs)
loads all 199,998 mergeable o200k_base ranks and the published
end-of-text token. The runner checks the exact byte round trip for
every tokenized reply and uses a separate real-token path for each
byte of the same message.

The archived responses comprise six initial requests and three
replies to a format retry. The 19 additional controls do not count
as producer outputs. The typed and handwritten schemas both
compile with the installed Outlines 1.3.3 and Outlines Core 0.2.14
and generate byte-identical regexes. The checker retains every
candidate's canonical token IDs, both transition receipts, and the
independent result.

## Results and evidence classification

| Cohort | Replies | Independent acceptances | Grammar admissions per schema | Joint acceptances per schema |
| --- | ---: | ---: | ---: | ---: |
| Archived live text | 9 | 6 | 1 | 1 |
| Derived controls | 19 | 6 | 10 | 3 |
| Total | 28 | 12 | 11 | 4 |

Both schemas admit all three compact held-out controls. They reject
all three root-property reorderings despite the independent reader
accepting those corresponding edits. Five archived responses are
valid, independently accepted JSON but contain formatting the
default grammar does not admit. Each is refused on its first
canonical token. The other three independently refused archived
texts carry a Markdown fence and are also refused. Both segmentation
paths have identical terminal agreement across all rows.

| Actual offline resource metric | Archived live replies | Derived controls |
| --- | ---: | ---: |
| Offered ordinary tokens | 1,157 | 1,834 |
| Examined ordinary tokens, including the first failing transition when present | 111 | 1,521 |
| Offered response bytes | 3,628 | 6,046 |
| Examined ordinary tokens per joint acceptance | 111 | 507 |
| Offered response bytes per joint acceptance | 3,628 | 2,015.33 |

These are deterministic work and input-size counts. EOS is checked
separately from the examined ordinary-token count. An early refusal
shrinks examined work without saving already generated tokens. The
table conveys the complete aggregate without suggesting a timing or
cost distribution.

The post hoc [paired audit](SGLANG-PINNED-INFERENCE-01/archived-comparison.json)
retains the three responses per task and enumerates 27 ordered draws
of three tasks with replacement. Both schema sources jointly accepted
1/9 archived replies. Their paired difference was zero in every draw.
These observations provide no population precision bound. Each arm
examined 111 ordinary tokens per joint acceptance. Collection of
billed inference cost still requires a live producer. Publish the
protocol and accounting boundary before the next capture. The revised
reader rejects non-string bindings without throwing on arrays or
objects. For the original runner use `880badf2bbc31db96039658d7b6e9729ae80011e`.

### Negative results, rejected options and UNKNOWN

Both grammars admit all seven controls with semantic defects: three
valid but wrong task labels, three changed bindings, and one reversed
effect trace with equal values. The independent gate refuses all
seven. A wrong binding in the explicit-pin scenario can preserve
observations while violating the required selected-binding edit.
The missing-stage and extra-key controls are refused by both
indexes and the independent reader.

## Limitations and threats to validity

The input and accepted stages are a small bounded synthetic edit
cohort. Archived generation did not use either Outlines schema.
The comparison cannot estimate the frequency of correct edits under
constrained decoding, engine inference latency, or monetary cost.
The exact regex equivalence reduces the scope of the schema-origin
question to the observed compiler output for these schema forms.
Other schemas, formatting policies and tokenizers require separate
checks. Nothing here widens production authoring admission.

## Decision boundary and recommendation

The offline c2 comparison records a finite answer for two schema
sources and one full tokenizer. Treat grammar reachability and staged
semantic correctness as separate criteria. A compact canonical
output policy recovers this sample's valid shape, while an
order-insensitive or broader whitespace grammar needs a new
conformance check. A package-backed live decoding trial still needs
a matched instrumented producer and its raw inference accounting.

## Draft impact and traceability

The report extends [PLAN §4.1](../../../PLAN.md) and
the [authoring registry](../../research-management/registry/model-assisted-authoring.json).
The tested shape and ASCII source subset do not select any authoring
mechanism or change a language decision.

## Reproduction and quality-gate review

Use CPython 3.12.14, Node.js 24.22.3, the exact wheels and npm archives
listed in the protocol, and their matching installed files. The
[runner](OUTLINES-STAGED-TOKENIZER-01/check.py) reads the pinned
source archive from Git. Its [raw receipt](OUTLINES-STAGED-TOKENIZER-01/evidence.json)
includes the input, exact token IDs and row outcome for each path.

```sh
study=research/language-design/RT-01/OUTLINES-STAGED-TOKENIZER-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" PYTHONPATH="$OUTLINES_DEPS" python3 -B "$study/check.py" \
    --tokenizer-tools "$TOKENIZER_TOOLS" --outlines-wheels "$OUTLINES_WHEELS" \
    | cmp - "$study/evidence.json" || exit 1
done
```

Q1–Q3 preserve exact input provenance, deterministic reproduction
and source-independent checking. Q4 covers the negative scope
controls and alternate legal token IDs. Q5 retains unmeasured
prediction and integration limits. Hosted diagram rendering and
independent human review remain pending.
