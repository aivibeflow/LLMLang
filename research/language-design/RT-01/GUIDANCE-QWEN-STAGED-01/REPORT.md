# RT-01 — Instruction-tuned Guidance qualification for dependent edits

**Registry:** `guidance-dependent-fields/c2`; no status change.  
**Result:** actual native live development qualification failed; no held-out fixture was authored, released or run.  
**Baseline:** `153976c60f209f761da543f3a8b7e3e3760287f9`.

The [earlier TinyStories experiment](../RT-01-GUIDANCE-PINNED-DEPENDENT.md) recorded legal dependent forms but no correct edits. We asked whether an instruction-tuned model could pass a preregistered development competence gate under two released Guidance routes. The two arms use the same tokenized ChatML prompt and the same allowed full wire records. Both can emit a syntactically legal old revision; only the independent edit oracle knows whether the selected current revision and graph change are correct.

```mermaid
flowchart LR
  A["One request and pinned Qwen tokenizer"] --> W["Guidance: select full record"]
  A --> S["Guidance: select operation, then fields"]
  W --> G["Independent revision and state check"]
  S --> G
  G --> D["Development gate requires two common accepts"]
  D -->|one common accept| H["Stop before held-out release"]
```

The diagram describes the observed control flow. Staging enforces a legal operation/key/value relationship but does not enforce the intended operation, exact value, or current revision.

## Reproducible runtime and preregistration

- The official [Qwen2.5-Coder-0.5B-Instruct Q4_K_M GGUF](https://huggingface.co/Qwen/Qwen2.5-Coder-0.5B-Instruct-GGUF/tree/ebb2015119c907b064c512bf053e945850b5875f), including its production tokenizer, was checked against the published model SHA-256. Both arms executed [Guidance](https://github.com/guidance-ai/guidance) 0.3.1 and LLGuidance 1.5.0 over actual llama.cpp CPU inference through llama-cpp-python 0.3.19. Runtime hashes, source and build flags are in [the lock](runtime-lock.json). No API tokens, paid model calls, grammar mock or substitute decoder were used.
- The verified upstream CPU wheel referenced musl, absent on the Debian glibc host. The exact released source archive was built instead with GCC/G++ 14.2. One earlier non-measurement source configure attempt failed because its inherited `CC` named unavailable clang. The final model, native libraries, matcher and complete package versions were committed to `188529e2a6fe189b66a2d98849f97d2a0d4293fa` before running any inference.
- The first qualification invocation completed the static known-positive controls but failed inside a telemetry adapter on its first `get_logits` request, before the adapter forwarded it or any proposal was observed. The [disclosed amendment](qualification-amendment.md) stays reachable at `be060a18ad0d12f50a9e5c833bc48f17ca5d285a`; it fixes a Python keyword name and reruns every control and case. Prompts, model, ranker, gate, producer and evaluator rules were not changed.

## Qualification

The four [development tasks](qualification.json) each have 24 legal terminal forms, with two revision options. All 24 tokenizations per task round-tripped with native Guidance and llama.cpp. The released tokenizer and matcher certified each known-correct full response and the operation/value/revision segment path; the largest prompt with Guidance-inserted BOS was 203 positions, and the longest legal response including the stop allowance was 11 of 32. The separate AST-free state-change oracle refused planted stale revision, wrong dependent key and coherent wrong value. The scored prompts are reconstructed from only the public developer-facing task fields. The recorded first model logits request matched the qualified tokenized prompt for all eight live arms. Both routes reopened cold native KV at arm start; each staged completion continued in the same Guidance interpreter/engine.

| Development task | Whole | Staged | Observation |
| --- | --- | --- | --- |
| Rename output | Accepted | Accepted | Both chose the exact intended name and current revision. |
| Change item maximum | Stale | Stale | Both chose the requested value but the archived revision. |
| Change output format | Wrong state change | Wrong state change | Both emitted a coherent rename at the current revision. |
| Resize the window | Stale | Stale | Both chose a rename at the archived revision; revision is checked first. |

All 8 proposals agreed across their matched counterparts, and all 8 were syntactically and dependency consistent. Neither route achieved the ≥2 common independently accepted tasks needed to open a held-out cohort; there was exactly one. The descriptive paired mean difference on these four cases is 0 and the four-family resampling range is [0, 0] because all pairs have equal outcomes, **not** evidence of population equivalence. These four development cases cannot be replaced by more convenient ones after measurement.

| Metric across four local tasks per route | Whole | Staged |
| --- | ---: | ---: |
| Accepted edits | 1 | 1 |
| Guidance completion-loop entries, including literal steps | 8 | 32 |
| Logits requests | 17 | 33 |
| Actual native decode calls | 17 | 29 |
| Native token positions, including prefills | 832 | 836 |
| Visible output positions (retokenized) | 36 | 36 |
| Full elapsed, seconds | 15.08 | 13.87 |
| Nested native elapsed, seconds | 14.37 | 13.08 |
| Process CPU, seconds across threads | 56.56 | 52.53 |

Common native initialization took 1.04 s and all qualification token/grammar controls 8.92 s, counted separately. The single-batch wall time is not a relative performance verdict; more staged calls do not imply more end-to-end elapsed on this host. Process CPU accounting sums all native threads, not billed service usage. The costs per locally accepted qualification edit are numerically the same as the route totals because each has one accept; there is no held-out estimate.

![Local cost of four development qualification attempts per arm](qualification-cost.svg)

## Repeat and next discriminator

The [raw log](qualification-raw.json) preserves serialized prefixes, model token IDs, native batch positions, emitted strings, and timings. The [independent audit](audit.py) checks the exact roster and alternation, prefix identity, decoded output cap, after-state, criterion and totals. The report and figure are based on the [audit summary](qualification-summary.json). Use the exact retained runtime environment and verified model. A clean rebuild may have different library bytes; report any divergence rather than disabling the digest gate during a comparable replay.

~~~sh
study=research/language-design/RT-01/GUIDANCE-QWEN-STAGED-01
python3 -B "$study/audit.py" "$study/qualification-raw.json" | cmp "$study/qualification-summary.json" -
python3 -B "$study/chart.py" | cmp "$study/qualification-cost.svg" -
# In the pinned virtual environment, after verifying the exact local GGUF and libraries:
python3 -B "$study/runner.py" "$QWEN_GGUF" qualification qualification-new.json
python3 -B "$study/audit.py" qualification-new.json
~~~

Do not start held-out scoring or call c2 complete. A stronger instruction-tuned checkpoint, or a separately preregistered developer test of a stronger shared revision-binding prompt, may be worth qualifying on a fresh development-only cohort. A stale revision remains legal at the grammar level in this comparison; a design that makes it structurally impossible would be a separate intervention. Keep the same independent edit check and stop rule, keep new evaluation material isolated, and retain these failed qualification results without retrospective prompt/model substitution.
