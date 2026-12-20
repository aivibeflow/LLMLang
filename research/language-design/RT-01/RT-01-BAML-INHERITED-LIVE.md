# RT-01 BAML and strict JSON on live staged replies

- **Registry study** `baml-client-parsing`, criterion c2.
- **Experiment** BAML-INHERITED-LIVE-01.
- **Baseline** `0bbb18f085bb698f70aa097c48a192b5d7f0ee54`.
- **Evidence** Live inherited Codex assistant replies, two parser executions and independent finite staged acceptance.

The [fixed-reply comparison](RT-01-BAML-STAGED-PARSER.md) shows how the generated BAML client normalizes presentation, including inputs refused by strict JSON. This follow-up checks whether that difference changes acceptance or retry demand on live staged edits. Three disjoint variants of the public staged corpus preserve the same semantic profile while changing their parameters, exact binding decisions and effect-order requirements. The [recorded design](BAML-INHERITED-LIVE-01/protocol.json) and [exact prompts](BAML-INHERITED-LIVE-01/prompts.json) first appear together with the receipts at `ad8b3581`. Published history cannot verify whether the design preceded generation.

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

BAML uses its generated local parse route. Neither parser invokes a model. The independent evaluator checks the issued task and profile, both stages, exact selected binding, permitted graph changes, values and ordered effects over ten input pairs per stage. The evaluator checked references and rejected two altered candidates. The wrong binding under a pinned call retains the tested values but changes an extra selection. The wrong order with equal values changes the trace.

## Results

| Route | First attempts accepted | Accepted after the shared retry rule | Replies consumed under stop-on-accept | UTF-8 reply bytes consumed |
| --- | ---: | ---: | ---: | ---: |
| Generated BAML 0.226.3 | 6/6 | 6/6 | 6 | 2,408 |
| Strict JSON | 3/6 | 6/6 | 9 | 3,628 |

The shared experiment issued nine counted live replies, plus one excluded deviation. The ten displayed answers total 4,033 UTF-8 bytes. A three-call retry followed the fixed common rule whenever either client failed the gate. All three first refusals were strict JSON parsing of the requested fence. Every subsequent bare reply passed both routes. All six replies accepted by both clients have identical parsed projections. The three initially fenced replies accepted by BAML also pass the same binding, scope, value and ordered-effect checks. No semantic repair was needed in this cohort.

Under per-route stopping in the observed shared pool, the generated parser would use one reply per accepted edit and strict JSON would use 1.5. These are consumption counts from identical replies. They are not separate live budget runs. Exact token amounts, inference and review durations, deployment identity and monetary cost remain unavailable. The six controlled formatting cases carry no general claim about a model's propensity to emit Markdown. Earlier synthetic duplicate and normalization conflicts still apply to any production gate.

## Post hoc paired sensitivity and cost

The [audit](SGLANG-PINNED-INFERENCE-01/audit_staged.py) pairs both presentation forms and the shared retry within each task. Across all 27 ordered resamples of three tasks with replacement, the first-pass difference was +50 percentage points for generated minus strict and the final difference was zero. This range describes sensitivity to the three observed tasks, with no population precision guarantee. The [recomputed ledger](SGLANG-PINNED-INFERENCE-01/archived-comparison.json) gives 2,408/6 = 401.33 and 3,628/6 = 604.67 UTF-8 reply bytes per accepted edit under route-specific stopping. These alternatives draw from one shared pool. Its actual total includes 405 bytes from the excluded attempt.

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

Use CPython 3.12.14 with the pinned BAML and Pydantic packages recorded in the receipt. A separate reviewer recomputed the paired acceptance, stop-on-accept costs and initial prompt hashes. The platform transcript records were transcribed, including the issued retry text and excluded prompt, without independent authentication of their transport envelope. Criterion c2 remains open. For a new run, publish the protocol first, pin the producer revision and retain model usage, retry timing, billing and independent verification for every call, including deviations. Inference costs, a fully identified model deployment and production publication remain outside the verified claim.
