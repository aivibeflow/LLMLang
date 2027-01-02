# RT-01 — Live native Outlines comparison of typed and handwritten staged schemas

**Registry:** `outlines-typed-schemas/c2`. Candidate completion evidence for independent integration review.

This is an actual constrained-decoding comparison, not a replay of text produced elsewhere. Four new development pairs and eight fresh held-out pairs use the same [official Qwen2.5-Coder-1.5B-Instruct Q4_K_M GGUF](https://huggingface.co/Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF/tree/f86cb2c1fa58255f8052cc32aeede1b7482d4361), native CPU llama.cpp through the exact 0.3.19 library and [released Outlines](https://github.com/dottxt-ai/outlines-core) 1.3.3 / Rust core 0.2.14. Two [schema sources](schemas.py) give the same requested fields: Pydantic declarations through actual Outlines `JsonSchema` vs separately handwritten JSON Schema through the same released interface. Each source builds its own real format regex and actual Rust Index independently. The selected token comes from the maximum actual native logit among the Index's allowed ID set. Both arms preserve actual selected and unrestricted argmax IDs and the index transition at every position. This is not a virtual or post-hoc match. There is one actual call per case per arm, no retries and no post-generation repairs.

The original [unquoted-ID development qualification](../OUTLINES-QWEN-LIVE-STAGED-01/REPORT.md) failed honestly: both arms returned the same grammar-valid responses, but Qwen added an unissued prefix to a requested edge in three of four pairs. This separate preregistration changes only edge-ID presentation to quote the exact canonical string and requires fresh cases for both phases. The judge, two exact schema sources, mask/sampler, budgets and threshold are unchanged. Neither aliasing, trimming nor substituting a returned token is permitted. The trial does not identify a causal effect of the presentation correction because the case cohorts differ.

```mermaid
flowchart LR
    P["Pydantic declaration"] --> B["Actual Outlines Index A"]
    H["Handwritten JSON Schema"] --> C["Actual Outlines Index B"]
    Q["Same native Qwen model and paired prompt"] --> L["Native token logits"]
    B --> T["Actual allowed-ID selection A"]
    C --> U["Actual allowed-ID selection B"]
    L --> T
    L --> U
    T --> J["Independent reader and staged graph checker"]
    U --> J
```

Each case is a two-stage graph edit: independently check the current binding of the selected edge, then the new endpoint, exact changed edge set, and event order. Rejecting an altered edge or reordered effects does not depend on an Outlines index or a model judge. There are four fixed operational strata, each containing two structurally similar cases; they are not a representative sample of LLMLang programs. The vocabulary locks every native decoded piece and native special-token handling, and both indexes use exact ordinary pieces together with the pinned native `<|im_end|>` EOS. The schema vocabulary exposes no task gold binding, target edge, endpoint or effect order. The brace/string shape checks alone do not establish semantic applicability.

## Preregistration and held-out boundaries

| Stage | Reachable immutable commit |
| --- | --- |
| Prospective exact-ID design and development inputs | `cbe46258c4208d005e57ed67d89a6398902459ac`, [protocol](protocol.json) |
| Positive development freeze, 4/4 joint independent accepts | `074e65df7eceabe50237fb46903cf3e050945897`, [native raw](qualification-raw.json) and [audit](qualification-summary.json) |
| Eight held-out cases authored after the freeze, then published before observations | `7a7dcd1f37dfbf59f16ccd6813b627adcd6f55e6`, [roster](evaluation.json) and [lock](heldout-lock.json) |
| Actual local model observations and reproducible outputs | `152bb3d578298ac505dcdd77ccbedffff715c727`, [raw receipt](evaluation-raw.json) and [audit results](evaluation-summary.json) |

Each pair has the same ChatML prompt, two separately initialized schema indexes and a cold native KV state; the arm starts first on alternate successive cases. The GGUF inventory has 151,936 IDs. The actual Outlines vocabulary carries 151,404 ordinary token IDs, with native control/empty/other EOS IDs excluded on both paths and identical native IM-end treatment. Every known correct completion, including EOS, fits in at most 38 of 144 generated positions on the tokenizer used for the real requests. All sixteen actual observations complete with that stop. No out-of-scope syntax or unsupported instruction is counted as passing.

## Matched held-out results

| Eight actual calls per schema source | Typed | Handwritten |
| --- | ---: | ---: |
| Reaches final Outlines state and native stop | 8/8 | 8/8 |
| Accepted by independent JSON reader | 8/8 | 8/8 |
| Independently accepted staged edit | 8/8 | 8/8 |
| Actual selected IDs different from unrestricted native argmax | 8 | 8 |
| Input positions | 1,522 | 1,522 |
| Emitted positions including stop | 293 | 293 |
| Full model inference elapsed | 48.917 s | 53.094 s |
| Nested native forward elapsed | 43.241 s | 46.407 s |
| Nested Outlines lookup/restricted argmax elapsed | 5.573 s | 6.568 s |
| Full model inference elapsed per independently accepted edit | 6.115 s | 6.637 s |

Both independently compiled regexes have the exact same bytes. All eight paired raw model replies and their generated EOS-complete token paths are identical. Their selected prior binding, exact changed edge, requested endpoint, and two-event trace all agree. Each of the four fixed strata has a paired acceptance difference of zero. The same-byte paired result is a finite comparison, not a population equivalence proof. The independent controls show why the arm equality does not substitute for an admission check: both grammars refuse a structural extra key, but admit an incorrect prior binding, an off-scope updated edge and events in reverse order. The independently interpreted graph judge rejects the latter three. The reordered event case preserves final graph values.

![Observed full inference and nested constrained selection costs](evaluation-cost.svg)

The [audit](evaluation-summary.json) records all per-route denominators. The single cold runtime/tokenizer set-up took 3.512 s and individual core index builds took 1.133 s and 1.199 s, separately from the model wall shown above. CPU times summed across host threads were 176.030 and 189.635 seconds; the independent post-generation judge took 1.217 and 0.756 ms. Nested matcher costs include retrieving actual allowed IDs, sorting and doing the restricted argmax, not only Rust transition work. Neither route's timings warrant a speed advantage from the schema source. The two development experiments together used 16 actual model calls, 2,826 input and 592 emitted-with-stop positions, and 89.299 s combined inference; these counts include the first failed gate and are not added to the held-out per-accept ratio. No paid API, billed usage, model-level retries or participants were involved.

## Replay and limitations

The [live receipt](evaluation-raw.json) with exact SHA-256 `c4a9bea09057349d755686d5a2d29a860d2c500e01759d65c4cff9108335c8f6` contains the raw UTF-8 bytes encoded as hex, actual prompt and output token IDs, both stop checks, token choices and per-arm durations. The [audit code](audit.py) freshly constructs the actual exact-token indexes and reconstructs all allowed paths and stage verdicts without making new inference requests. It refuses six ledger alterations including an altered allowed-set count, forged output or judge result, omitted pair and implausible time. The summary and figure were reproduced exactly. Run from this study directory with the recorded packages and official checkpoint:

~~~sh
PYTHONHASHSEED=37 python -B audit.py "$QWEN_GGUF" evaluation-raw.json --native-site "$PINNED_LLAMA_SITE" | cmp evaluation-summary.json -
PYTHONHASHSEED=91 python -B audit.py "$QWEN_GGUF" evaluation-raw.json --native-site "$PINNED_LLAMA_SITE" | cmp evaluation-summary.json -
python -B cost.py | cmp evaluation-cost.svg -
~~~

All commands exited successfully with no differences. Fresh runs can have different elapsed time even if outputs stay identical. The scoped criterion is answered without adopting either schema source, expanding admitted grammar forms, or asserting full LLMLang/Toolchain publication.

```research-verdict
{
  "study": "outlines-typed-schemas",
  "criterion": "c2",
  "protocol": {
    "commit": "7a7dcd1f37dfbf59f16ccd6813b627adcd6f55e6",
    "path": "research/language-design/RT-01/OUTLINES-QWEN-LIVE-EDGEID-02/heldout-lock.json"
  },
  "observations": [
    "research/language-design/RT-01/OUTLINES-QWEN-LIVE-EDGEID-02/evaluation-raw.json",
    "research/language-design/RT-01/OUTLINES-QWEN-LIVE-EDGEID-02/evaluation-summary.json"
  ],
  "independent_check": "research/language-design/RT-01/OUTLINES-QWEN-LIVE-EDGEID-02/audit.py",
  "controls": "All eight exact native GGUF task prompts fit a canonical valid answer within 38 of 144 generated positions including native EOS. Both released indexes refuse extra key and admit malformed semantics (wrong prior binding, wrong update edge, reversed effects with unchanged final values), all refused by independent graph checking. Real selected transition path independently reconstructed and six altered ledger controls refused.",
  "paired_analysis": "Eight task pairs in four fixed named strata; both schema sources produce identical compiled regex, terminal token paths and exact bytes 8/8. Both parse and independently accept 8/8; no binding, scope, effect-order or task-level acceptance difference.",
  "cost": "Typed versus handwritten across eight actual calls each: 1522/1522 input positions, 293/293 emitted positions including stop, 48.917/53.094 s full elapsed, nested index/restricted argmax 5.573/6.568 s and 6.115/6.637 s full per accepted edit. Initialization and compilation separately measured; previous development calls accounted. No billed usage.",
  "outcome": "The two actual Outlines schema-source pipelines agree for these exact native held-out staged edits. Both indexes actually change native greedy choices (eight times per arm). Valid grammar alone still admits deliberately wrong semantic controls.",
  "limitations": "One pair of equivalent schema definitions, one pinned quantized instruction producer and a finite graph interpreter; no support/coverage claim for other schemas, format policies or production LLMLang publication, and no conclusion that one source is faster."
}
```
