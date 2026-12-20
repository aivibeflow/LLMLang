# RT-01 BAML and strict JSON on live staged replies

- **Registry study** `baml-client-parsing`, criterion c2.
- **Experiment** BAML-INHERITED-LIVE-01.
- **Baseline** `0bbb18f085bb698f70aa097c48a192b5d7f0ee54`.
- **Evidence** Live inherited Codex assistant replies, two parser executions and independent finite staged acceptance.

The [fixed-reply comparison](RT-01-BAML-STAGED-PARSER.md) shows how the generated BAML client normalizes presentation, including inputs refused by strict JSON. This follow-up checks whether that difference changes acceptance or retry demand on live staged edits. Three disjoint variants of the public staged corpus preserve the same semantic profile while changing their parameters, exact binding decisions and effect-order requirements. The [registered design](BAML-INHERITED-LIVE-01/protocol.json) and [exact prompts](BAML-INHERITED-LIVE-01/prompts.json) were recorded before sending them to any producer.

Six initial requests went to fresh isolated collaboration children under the inherited model and reasoning settings, with prior conversation context omitted and no tool use requested. Each task has a bare-JSON request and a request for one JSON fence. The developer-facing tool does not expose the deployed model fingerprint, tokenizer, billing or inference duration. Delivered answer text is preserved as observed. Backend transport envelopes and undisplayed final whitespace are outside the capture. A first order task was sent without its exact prespecified formatting instruction and with equivalent rewording. It is recorded as a protocol deviation, excluded from both paired results and included in the total count of generation calls. A fresh child received the exact prompt for the counted task.

```mermaid
flowchart LR
    A["Frozen held-out staged edits"] --> B["Live isolated assistant"]
    B --> C["Same preserved reply text"]
    C --> D["Generated BAML parser"]
    C --> E["Strict JSON reader"]
    D --> F["Independent finite staged check"]
    E --> F
    F --> G["Matched acceptance and retry accounting"]
```

BAML uses its generated local parse route. Neither parser invokes a model. The independent evaluator checks the issued task and profile, both stages, exact selected binding, permitted graph changes, values and ordered effects over ten input pairs per stage. Before grading live replies, the evaluator registered references and disproved two altered candidates. The wrong binding under a pinned call retains the tested values but changes an extra selection. The wrong order with equal values changes the trace.

## Results

| Route | First attempts accepted | Accepted after the shared retry rule | Replies consumed under stop-on-accept | UTF-8 reply bytes consumed |
| --- | ---: | ---: | ---: | ---: |
| Generated BAML 0.226.3 | 6/6 | 6/6 | 6 | 2,408 |
| Strict JSON | 3/6 | 6/6 | 9 | 3,628 |

The shared experiment issued nine counted live replies, plus one excluded deviation. The ten displayed answers total 4,033 UTF-8 bytes. A three-call retry followed the fixed common rule whenever either client failed the gate. All three first refusals were strict JSON parsing of the requested fence. Every subsequent bare reply passed both routes. All six replies accepted by both clients have identical parsed projections. The three initially fenced replies accepted by BAML also pass the same binding, scope, value and ordered-effect checks. No semantic repair was needed in this cohort.

Under per-route stopping in the observed shared pool, the generated parser would use one reply per accepted edit and strict JSON would use 1.5. These are consumption counts from identical replies. They are not separate live budget runs. Exact token amounts, inference and review durations, deployment identity and monetary cost remain unavailable. The six controlled formatting cases carry no general claim about a model's propensity to emit Markdown. Earlier synthetic duplicate and normalization conflicts still apply to any production gate.

## Reproduction and remaining scope

The archived [live replies](BAML-INHERITED-LIVE-01/live-replies.json) retain the delivered text, retry ownership and excluded attempt. The [runner](BAML-INHERITED-LIVE-01/check.py) checks exact parser, schema and candidate frontend identities, regenerates BAML 0.226.3 and emits the [paired receipt](BAML-INHERITED-LIVE-01/evidence.json). The two deterministic comparison seeds reproduce identical data. Live generation itself is stochastic and replaying the stored text does not reproduce the service run.

```sh
study=research/language-design/RT-01/BAML-INHERITED-LIVE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```

Use CPython 3.12.14 with the pinned BAML and Pydantic packages recorded in the receipt. A separate reviewer recomputed the paired acceptance, stop-on-accept costs and initial prompt hashes. The platform transcript records were transcribed, including the issued retry text and excluded prompt, without independent authentication of their transport envelope. The registered comparison satisfies c2 for the defined operational metrics and finite staged gate. Inference costs, a fully identified model deployment and production publication remain outside the verified claim.
