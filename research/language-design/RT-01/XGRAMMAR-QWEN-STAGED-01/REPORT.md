# RT-01 — XGrammar qualification distinguishes JSON framing from staged semantics

**Study:** `xgrammar-conformance/c3`. **Status:** strict prospective developer gate failed; no held-out cases were authored or run.  
**Baseline:** `153976c60f209f761da543f3a8b7e3e3760287f9`.

The [prior TinyStories comparison](../RT-01-XGRAMMAR-PINNED-INFERENCE.md) measured real masks but could not establish prospective collection. This attempt preregistered different public staged graph edits on the [official Qwen2.5-Coder 1.5B Q4_K_M GGUF](https://huggingface.co/Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF/tree/f86cb2c1fa58255f8052cc32aeede1b7482d4361), at `ce956d2a889625e2cd20e199ab5428a0200fb239`. Its output uses stage 1 for revision and binding, then stage 2 for addressed field, signed update and read/write order. The independent evaluator checks unchanged scope, updated values on multiple inputs, and effect order, none of which is implied by legal JSON. The four public development cases share no results with the separate Guidance experiments.

```mermaid
flowchart LR
  A["Same Qwen logits and staged edit prompt"] --> B["Native greedy: no grammar mask"]
  A --> C["Native greedy with XGrammar mask"]
  B --> D["Four fenced outputs: strict parsing refuses"]
  C --> E["Four raw JSON outputs: independently accepted"]
  D --> F["No common raw accept; stop development gate"]
  E --> F
```

The diagram reflects the original frozen strict outcome. A later framing diagnosis did not modify the scores.

## Real route and prospective controls

The exact model/tokenizer artifact, source-built llama.cpp backend and XGrammar binary are recorded in [runtime-lock.json](runtime-lock.json). No paid or simulated inference. Torch 2.7.1 CPU and XGrammar 0.2.9 run actual grammar mask fill, CPU mask application to native logits, and token consumption before emitting. The unconstrained route shares the same model, exact prompt, special-token policy, context, cap and lowest-ID greedy rule; it omits those matcher operations. The decoded XGrammar vocabulary matches all 151,936 native RAW pieces by ID. Native and secondary adapter bytes also agree on all actual emitted continuations in the report, although their conventions differ on some inventory IDs not selected here.

All four known correct controls matched the actual input tokenizer and could reach the released XGrammar terminal state. The longest prompt used 200 positions, and the longest known positive with its stop used 37 of 144, in a 1,024-position context. The matcher rejected an extra field. The independent stage oracle rejected stale revision, incoherent stage binding, wrong amount and reversed effect order even when those forms remained grammar-admitted. The effect-order mutation preserves computed output values. [The separate audit](audit.py) reconstructs the four pairs and rejects missing attempt, altered input prefix, token ledger tampering, and an invented diagnosis.

## Observations

| Metric, four developer calls per arm | Unconstrained | XGrammar |
| --- | ---: | ---: |
| Strict JSON admitted | 0/4 | 4/4 |
| Independently accepted, unchanged strict interface | 0/4 | 4/4 |
| Generated positions including stop | 280 | 264 |
| Actual mask replacements | 0 | 4 |
| Summed inference elapsed | 40.861 s | 38.607 s |
| Nested native forward time | 40.480 s | 37.860 s |
| Nested matcher time (initialize, fill, apply, consume) | 0 | 0.339 s |
| Inference elapsed per strict accepted edit | undefined | 9.652 s |

Common setup was 5.621 s, schema compilation 0.011 s, and known-answer qualification controls 0.098 s. The matcher timer is nested in the full inference timer, not an extra cost. There was no billed API use. The measured fixed dev batch does not warrant a speed recommendation. Family resampling yields [1, 1] for raw strict acceptance because each of the four selected development edits changed admission; this is a descriptive property of two fixed families, not performance uncertainty on held-out cases.

**Separate framing diagnosis, not rescoring.** The [post-hoc byte test](fence-diagnostic.py) checks that each unconstrained return is exactly a Markdown JSON fence around the same JSON bytes the paired masked route returned. In every case XGrammar changes the first chosen token only (unmasked ID 73594 to chosen ID 515), with subsequent natural detokenized formatting intact. This is evidence of presentation control, not a semantic advantage of the constrained route. Under the strict prospectively specified evaluator there were zero common accepted tasks; the joint competence gate therefore closed. Do not retroactively normalize this cohort or publish it as a held-out trial.

## Next experiment and reconstruction

If a deployment accepts a single exact JSON fence, run a different prospectively registered trial with a bounded normalizer shared by both arms. Preserve and report strict raw conformance separately from admission after that common normalizer. Keep this development result as discovery evidence and use entirely different developer and held-out cases. There is no new production admission policy here.

~~~sh
study=research/language-design/RT-01/XGRAMMAR-QWEN-STAGED-01
python3 -B "$study/audit.py" "$study/qualification-raw.json" | cmp "$study/qualification-summary.json" -
python3 -B "$study/fence-diagnostic.py"
# With the pinned CPU package environment, exact native libraries and model already verified:
python3 -B "$study/runner.py" "$QWEN_GGUF" qualification "$out" --native-site "$PINNED_LLAMA_SITE"
~~~

The compact exact [raw receipt](qualification-raw.json) has SHA-256 `6323a1610a0170d40873ecf81ae2527340aac84cca37223459d31fd657181595`. Retain fresh timing separately on replay. These scoped results are partial evidence for c3 and do not mark it complete.
