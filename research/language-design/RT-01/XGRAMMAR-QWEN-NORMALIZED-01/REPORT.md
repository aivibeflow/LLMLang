# RT-01 — Prospective held-out XGrammar comparison with a shared bounded normalizer

**Registry:** `xgrammar-conformance/c3`. Candidate completion evidence for independent review; no shared registry change.  
**Result:** raw grammar admission rose from 0/8 to 8/8 with the actual CPU mask. With an identical explicit framing normalizer, both arms independently accepted the same 2/8 edits.

This is a new ingress-policy experiment, not a rescoring of the [prior failed strict qualification](../XGRAMMAR-QWEN-STAGED-01/REPORT.md). That result remains immutable: the unmasked producer added Markdown fences around four semantically adequate interiors, so it did not meet the strict joint-positive gate. Here both arms apply exactly the same [bounded byte normalizer](normalization.py), which removes at most one entire ASCII ```json LF … LF ``` fence and at most one terminal LF. It rejects no content on its own; unmatched, multiple or externally annotated frames return unchanged. It cannot edit JSON values, bind a revision, reorder effects, or select among several blocks. The raw bytes, grammar disposition and independent verdict before normalization remain recorded.

## Prospective chronology and scoped data

| Boundary | Exact commit | Published before the next stage |
| --- | --- | --- |
| Initial registration | `4a81b874cabe963e13318bc27256ec4b6770c320` | [Protocol](protocol.json), normalizer, raw/normalized checks, same CPU/version lock, and four fresh development cases; no evaluation tasks existed. |
| Positive freeze | `9972d13c88fda833e855126a861b1d754a8efe44` | [Actual development receipt](qualification-freeze.json) with 4/4 common normalized accepts and unchanged raw 0/4 vs 4/4; separate [development audit](qualification-summary.json). |
| Held-out registration | `c664a84c943c381c56eb3e585d5ae3fec0fb433f` | [Eight new held-out cases](evaluation.json), two each in gain delta, bias delta, neutralized input dependence and cross-slot bias copy; no observations collected until publication. |

```mermaid
flowchart LR
    P["Same native Qwen prompt and logits"] --> U["Unmasked greedy"]
    P --> X["Released XGrammar mask on CPU"]
    U --> RU["Record raw parser and exact wire verdict"]
    X --> RX["Record raw parser and exact wire verdict"]
    RU --> N["Identical bounded fence normalization"]
    RX --> N
    N --> S["Independent stage, scope, value and effect check"]
```

The diagram separates wire-format acceptance from source-intent acceptance. Both arms read the same ChatML prompt, use the same common special/empty-token rules and cold native state, and receive no gold answers. Stage 1 chooses a revision and slot; stage 2 names the slot, edited field, signed new value and ordered read/write events. The grammar receives only the public revision options and legal field vocabularies, never the current choice, requested slot, computed value or required effect sequence. Model weights, embedded tokenizer and the exact native runtime proven deployable during qualification are pinned in [the lock](runtime-lock.json) and [common identity](common.json): [official Qwen2.5-Coder 1.5B Instruct Q4_K_M GGUF](https://huggingface.co/Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF/tree/f86cb2c1fa58255f8052cc32aeede1b7482d4361), XGrammar 0.2.9, CPU Torch 2.7.1, llama.cpp via the exact source-built 0.3.19 library. XGrammar fills the bitmask and applies its CPU function to actual native logits before greedy selection. There is no paid service, sampled participant or offline substitute.

The exact native GGUF inventory of 151,936 vocabulary pieces is checked against the XGrammar RAW representation, and native/secondary prefix tokenization and all issued output bytes agree on this cohort. The longest prompt was 203 tokens; the longest known positive including a stop was 38 of 144 available generation positions. All eight known positives match in the actual matcher. Bare and exactly framed control packets preserve the same JSON bytes. The matcher refuses an extra field, while the independent judge refuses grammar-legal stale revision, incoherent staged binding, wrong value and reversed effects. In the last control, values stay identical while only effects change. The separate [audit](audit.py) reconstructs the raw and normalized data and refuses six receipt changes (missing call, altered prefix, changed selected token, invented explanation, false normalization flag and changed normalized bytes).

## Matched outcomes

| Eight held-out calls per arm | Unmasked | XGrammar CPU mask |
| --- | ---: | ---: |
| Raw grammar admission | 0/8 | 8/8 |
| Raw strict independently accepted | 0/8 | 2/8 |
| Bounded fence removal applied | 8/8 | 0/8 |
| Accepted after identical normalizer | 2/8 | 2/8 |
| Semantic refusal after normalizer | 5/8 | 6/8 |
| Shape refusal after normalizer | 1/8 | 0/8 |
| Generated positions including stop | 568 | 536 |
| Actual selected-token changes from mask | 0 | 9 |
| Full inference elapsed | 64.112 s | 56.817 s |
| Nested native forward elapsed | 63.393 s | 55.518 s |
| Nested matcher elapsed | 0 | 0.626 s |
| Inference elapsed per normalized accepted edit | 32.056 s | 28.409 s |

The equal accepts are `he_c` and `he_d`. Seven of eight paired normalized payloads are byte-identical. The eight leading mask substitutions remove the fence emission. The remaining substitution is `he_f`: subtracting 8 from bias 6 requires final bias −2. Unmasked proposes −8, outside this wire value vocabulary; the mask rules out that token and the decoder chooses legal −4, which still fails the independent semantic check. Consistent JSON and a permitted atom do not establish the requested stage behavior. All task-level normalized acceptance differences are zero. The four-family descriptive resampling range of 256 samples is [0, 0] on this fixed cohort, not a statement of population equivalence.

![Observed local end-to-end inference and nested matcher cost](evaluation-cost.svg)

The [summary](evaluation-summary.json) preserves each denominator and timing definition. Setup took 5.559 s, schema compilation 0.015 s, tokenizer/positive controls 0.131 s, separate from inference. Normalizer costs were 0.058 ms unmasked and 0.020 ms masked; combined original+normalized semantic grading took 2.086 and 1.816 ms, outside inference. Process CPU totals were 249.362 and 218.868 seconds summed across threads. Both arms include all malformed or incorrect observations. Development inference adds 35.663 and 34.302 seconds, respectively, and is not included in the held-out per-accept ratio. There is no billed-token or external-latency claim. The matcher interval is nested, not additive on top of end-to-end inference. This single ordered batch does not establish a speedup.

## Reproduction and verdict boundary

[Raw observations](evaluation-raw.json), exact SHA-256 `e29b8592569b41255727347ed1f184e66f0855f1c78e43c23a41b008ae46fa8a`, retain holds, current revisions, input token IDs, selected and unmasked argmax IDs, raw and normalized payload bytes and separate timers. The evaluator checks finite affine state observations at −3, 0 and 7 plus the change location and exact effect order. It is not ordinary LLMLang publication or a universal arithmetic proof.

~~~sh
study=research/language-design/RT-01/XGRAMMAR-QWEN-NORMALIZED-01
python3 -B "$study/audit.py" "$study/qualification-freeze.json" | cmp "$study/qualification-summary.json" -
python3 -B "$study/audit.py" "$study/evaluation-raw.json" --freeze "$study/qualification-freeze.json" | cmp "$study/evaluation-summary.json" -
python3 -B "$study/cost.py" | cmp "$study/evaluation-cost.svg" -
# Fresh observational replay, using the pinned XGrammar CPU environment and native backend:
pin=$(sha256sum "$study/qualification-freeze.json" | cut -d' ' -f1)
python3 -B "$study/runner.py" "$QWEN_GGUF" evaluation "$out" --native-site "$PINNED_LLAMA_SITE" --freeze "$study/qualification-freeze.json" --freeze-sha "$pin"
~~~

The archived audit and figure comparisons regenerate byte-for-byte; new host timings may vary. This study supports completing the scoped c3 comparison only. It does not establish a semantic benefit, identify a generally faster backend, or adopt a normalizer policy.

```research-verdict
{
  "study": "xgrammar-conformance",
  "criterion": "c3",
  "protocol": {
    "commit": "c664a84c943c381c56eb3e585d5ae3fec0fb433f",
    "path": "research/language-design/RT-01/XGRAMMAR-QWEN-NORMALIZED-01/protocol.json"
  },
  "observations": [
    "research/language-design/RT-01/XGRAMMAR-QWEN-NORMALIZED-01/evaluation-raw.json",
    "research/language-design/RT-01/XGRAMMAR-QWEN-NORMALIZED-01/evaluation-summary.json"
  ],
  "independent_check": "research/language-design/RT-01/XGRAMMAR-QWEN-NORMALIZED-01/audit.py",
  "controls": "For all eight cases, the actual production GGUF tokenizer and native XGrammar matcher admit a known correct EOS-terminated completion in at most 38 of 144 positions; preserved framing controls, stale/binding/value/reversed-effect semantic negatives, and six altered-ledger refusals. Actual XGrammar masks drive selection against the 151936-ID native vocabulary.",
  "paired_analysis": "Eight matches in four fixed task families, 0/8 vs 8/8 raw grammar admission, 0/8 vs 2/8 raw strict edit acceptance, and the same 2/8 independently accepted after explicit bounded normalization; task deltas after normalization are all zero. Seven normalized outputs are byte-identical.",
  "cost": "Actual full inference elapsed 64.112 / 56.817 seconds unmasked / masked including failures; nested forward 63.393 / 55.518 seconds, nested matcher 0 / 0.626 seconds, 568 / 536 generated positions including stop; normalizer and semantic check timed separately. No billed inference.",
  "outcome": "With this exact local held-out cohort, the real XGrammar mask improves raw grammar admission but not independently accepted edits after the shared bounded normalizer. It repairs one out-of-domain token into a legal but wrong value, still refused semantically.",
  "limitations": "One pinned quantized instruction model, nonrepresentative four-family paired panel and same-host timing only; no general performance effect, normalization policy adoption, production Toolchain publication, or equivalent stage effects outside the fixture."
}
```
