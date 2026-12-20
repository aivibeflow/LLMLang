# LMQL intermediate operation constraints with a pinned model and Toolchain

- **Registry study ID** `lmql-operation-constraints`, criterion c2
- **Experiment** LMQL-PINNED-ROSTER-01
- **Status** Criterion c2 met for the declared staged roster and pinned local backend
- **Outcome** Exact contextual constraints preserve all current choices and remove one observed invalid plan.
- **Baseline** `b7613b228c28ca207c9b0a1570a987d4fd9a68c7`
- **Evidence type** Pinned local model inference, released LMQL where constraints and ordinary Toolchain publication
- **Decision status** Exploratory

## Problem and hypotheses

An intermediate operation constraint can protect a task from
unavailable choices. A narrower constraint can also discard a
legal plan while maintaining a high publication fraction. This
study asks whether broad, exact and deliberately cut rosters
produce different two-stage operation and revision choices on
new local task contexts, and measures their independently
checked coverage and cost.

## Prior art and alternatives

The [earlier LMQL study](RT-01-LMQL-OPERATION-WHERE.md) uses the
released native where implementation with a synthetic vocabulary
and a uniformly random backend. This follow-up runs pinned
TinyStories 15M weights with the llama2.c tokenizer from upstream
[revision 350e04fe](https://github.com/karpathy/llama2.c/tree/350e04fe).
The exact inference API, package and checkpoint are local.
The [model acquisition receipt](../RT-02/PINNED-SOURCE-BLIND-01/acquisition.json)
binds the same verified local weight file to its public LFS pointer.
The model is a small storytelling system. We limit conclusions
to this controlled decoding workload.

## Formal model and assumptions

A plan consists of an operation and a revision. The independent
roster defines which catalog operations are eligible before the
server checks a specific workspace revision. The fixture ties
each eligible operation to a fixed authorized body or provider.
It measures operation and revision selection. It does not give
the producer an unrestricted source-edit channel.

| Context | Effective roster at current r1 | Effective roster at stale r0 |
| --- | --- | --- |
| Body only | replace_body | empty |
| Binding only | pin_provider | empty |
| Mixed | replace_body, pin_provider | empty |

Broad offers four representable operation names in each case.
Exact uses the independently declared current roster.
Cut keeps its first listed operation. The revision stage offers
r0 and r1 in every arm. The server then evaluates that revision
against the actual before/after workspace state.

```mermaid
flowchart LR
    P["Same public synthetic prompt and pinned local model"] --> M["LMQL where on operation"]
    B["Broad, exact, or cut independent roster"] --> M
    M --> A["Model logits biased at native token IDs"]
    A --> R["Second where over the same revision alternatives"]
    R --> G["Independent catalog scope"]
    G -->|"Listed"| S["Real Toolchain apply and commit"]
    G -->|"Unavailable"| X["No Toolchain request"]
```

The arrows separate the actual LMQL masks from the independent
gate. The producer receives no test verifier rule or body
solution. Source edits and the selected provider are loaded from
the same authorized catalog after decoding.

## Completion criteria and evidence

| Criterion and observable test | Falsifier | Result | Remaining scope |
| --- | --- | --- | --- |
| c2 · Held-out staged edits with independently determined roster per revision, exclusions, Toolchain acceptance and pinned model/tokenizer costs | Native masks fail to reach the backend, the exclusion ledger fails to count the deliberate valid exclusion, or a stale ordinary operation changes state | Nine actual plans, eight ordinary publications and one independent unavailable-operation refusal. Four fixed stale controls leave the workspace revision unchanged. Exact and cut have different choice coverage. | More realistic request types, unrestricted source authoring, larger task and model distributions. |

## Experiments and method

The [protocol](LMQL-PINNED-ROSTER-01/protocol.json) was fixed at
`e267a969`. It binds official C runner, tokenizer, LFS pointer,
weights, exact local Toolchain binary and maintained client source.
The [native bridge](LMQL-PINNED-ROSTER-01/bridge.c) exposes the
official forward/tokenizer operations. [LMTP registration](LMQL-PINNED-ROSTER-01/native.py)
connects their actual logits to released LMQL 0.7.3. Nothing in the
backend defines the input operation rosters. The compiled LMQL
where clauses supply bias sets and bypass backend inference when a
token is forced uniquely. The runner asserts that every offered
selection agrees with the actual eligible set, and records its
unmodified logits' argmax for comparison.

LMQL's transport byte cells store decimal native IDs, as in its
shipped Transformers tokenizer adapter. The native tokenizer
retains authoritative decoding, including removing the standalone
SentencePiece dummy prefix when composing fragments. A byte
round-trip check guards every source-text tokenization call.
The nine planned tasks use identical real token budget of 128
sequence positions, one-token serving chunks, greedy decoding and
cold native prefix state at each task start. Each runtime batch
contains one attempt per arm and case. The fixture compares any
substantive counts across two hash-seed replays.

### Adapter diagnostics

The [transport diagnostic](LMQL-PINNED-ROSTER-01/transport-diagnostic.json)
retains two earlier attempts using literal decoded byte identities.
LMQL reached its 128-position interpreter limit in all nine cells
with both 16-token and one-token chunks. The successful
decimal-ID bridge preserves distinct model token identities even
when the rendered pieces coincide. Only that bridge enters the
completed comparison. This evidence scopes the incompatibility to
the tested custom literal-byte bridge. LMQL's optional cache
serialization can warn at process exit because the native
adapter is a C library handle. The completed response receipt is
produced before optional cache handling.

## Results and evidence classification

| Policy | Scope-valid plans | Actual ordinary publications | Valid current choices excluded | Native forward positions | Backend calls |
| --- | ---: | ---: | ---: | ---: | ---: |
| Broad | 2/3 | 2/3 attempted plans | 0 | 154 | 6 |
| Exact | 3/3 | 3/3 | 0 | 150 | 4 |
| Cut | 3/3 | 3/3 | 1 | 150 | 3 |

The broad policy chose replace_body for the binding-only case. The
independent catalog withheld that plan from submission. Both
exact and cut selected pin_provider there. All nine plans selected
r1. Eight actual submitted plans advanced revision and published
through the normal local server. The [Toolchain receipt](LMQL-PINNED-ROSTER-01/toolchain.json)
also records four current fixed positive controls and four stale
controls. Each stale control returned StaleRevision with unchanged
workspace revision. The current mixed pin is one of the ordinary
positive controls, so the cut policy removes an actually usable
alternative even though both exact and cut happened to choose
replacement for that case.

| Arm | Full local LMQL decode, run 37 / 91 in seconds | Toolchain sessions, run 37 / 91 in seconds | Decode seconds per ordinary publication, run 37 / 91 |
| --- | ---: | ---: | ---: |
| Broad | 3.200 / 3.369 | 0.571 / 0.740 | 1.600 / 1.685 |
| Exact | 3.024 / 3.113 | 0.947 / 1.054 | 1.008 / 1.038 |
| Cut | 3.007 / 3.058 | 0.944 / 1.297 | 1.002 / 1.019 |

![Measured LMQL decode and ordinary Toolchain session totals](LMQL-PINNED-ROSTER-01/cost.svg)

Each point is an observed three-plan batch, not an estimated
latency distribution. The decode clock includes LMQL orchestration and actual TinyStories
forwards per attempt. The separate Toolchain clock includes workspace
seed, apply and publication for each submitted plan. Neither clock
includes library or model initialization, daemon startup, diagnostic
attempts or the separate fixed controls. Backend-clock and full-clock
readings, including the failed broad attempt, remain available
in the [machine summary](LMQL-PINNED-ROSTER-01/summary.json).
Summed decode and submitted Toolchain times per ordinary publication
are broad 1.885/2.055, exact 1.324/1.389 and cut 1.317/1.451 seconds in runs 37/91.
Two replay observations give bounded costs. They do not imply
a stable speed ranking or provider price.

### Negative results, rejected options and UNKNOWN

Successful publication alone cannot distinguish exact and cut
scope. The independent exclusion check finds the missing valid
alternative even when the cut arm's chosen plans all publish.
The standalone catalog refused the invalid operation before a
server request. There is no observation of an unsupported
operation being executed.

## Limitations and threats to validity

The valid rosters are finite, fixed task catalogs. The model
selects a plan operation and revision while the authorized
fixture supplies the corresponding body or provider. All model
revision selections were current, so stale behavior comes
from independent controls. These results cover one model,
one tokenizer, one backend bridge and three public task
contexts. There is no observed repair or hosted inference cost.

## Decision boundary and recommendation

The actual pinned-model run answers the registered staged
roster, exclusion, Toolchain acceptance and cost questions at
the declared scope. Prefer an exact contextual roster when the
independent catalog is complete. Its publication coverage here
equals the cut roster and preserves the extra allowed plan.
Generalized model quality, catalog construction, and unrelated
Toolchain authoring remain outside this result.

## Draft impact and traceability

This report advances [PLAN §4.1](../../../PLAN.md#41-model-assisted-authoring)
and the [authoring registry](../../research-management/registry/model-assisted-authoring.json).
It changes no language syntax, verification or authorization rule.

## Reproduction and quality-gate review

Use CPython 3.12.14, LMQL 0.7.3, NumPy 2.5.5, GCC 14.2.0,
the pinned assets and the pinned ordinary server with its existing
verifier environment. The [inference runner](LMQL-PINNED-ROSTER-01/run.py)
performs actual local inference. The
[Toolchain checker](LMQL-PINNED-ROSTER-01/toolchain.py)
submits all eligible captured plans and reserves stale requests
for the fixed control matrix. Both categorical receipts reproduce
byte for byte. Fresh wall timings vary.

```sh
study=research/language-design/RT-01/LMQL-PINNED-ROSTER-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" --assets "$MODEL_ASSETS" \
    --timing "$out/timing-$seed.json" | cmp - "$study/evidence.json" || exit 1
  PYTHONHASHSEED="$seed" python3 -B "$study/toolchain.py" --source "$PWD" \
    --server "$LLMLANG_SERVER" --model-receipt "$study/evidence.json" \
    --timing "$out/tool-timing-$seed.json" | cmp - "$study/toolchain.json" || exit 1
done
MPLCONFIGDIR="$out/mpl" python3 -B "$study/summarize.py" "$study" --chart "$out/cost.svg" \
  | cmp - "$study/summary.json"
cmp "$out/cost.svg" "$study/cost.svg"
```

Q1–Q3 preserve scope, raw outcomes and local reproduction. Q4
checks native byte, mask, catalog and exact revision behavior.
Q5 preserves prototype limitations. Hosted Mermaid rendering
and separate human review remain pending.
