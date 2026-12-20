# RT-01 — Matched whole and staged Guidance edits after 1.5B qualification

**Registry:** `guidance-dependent-fields/c2`. This report supplies a candidate completion verdict for independent integration; no shared registry status was changed.  
**Evaluation outcome:** both routes accepted the same 4 of 8 edits. All four other proposals were rejected as stale in both routes.  
**Scope:** a pinned local model and four families of scalar state edits, not a provider billing, production publication or performance study.

## Method and prospective record

The [0.5B experiment](../GUIDANCE-QWEN-STAGED-01/REPORT.md) remains a failed positive gate (one common accepted development case; no held-out calls). The only change to the new qualification is the [official Qwen2.5-Coder 1.5B Instruct Q4_K_M GGUF at f86cb2c1](https://huggingface.co/Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF/tree/f86cb2c1fa58255f8052cc32aeede1b7482d4361), including the tokenizer it carries. The model file size is 1,117,320,768 bytes and SHA-256 is `cc324af070c2ecbfd324a30884d2f951a7ff756aba85cb811a6ec436933bb046`. The native library build, Guidance releases, context, completion budget, temperature, seed, prompts, development cases, judge and threshold are unchanged. The prior model was not rerun. This change does not isolate model size from other checkpoint differences.

```mermaid
flowchart LR
  P["Preregister matched inputs and runtime"] --> Q["1.5B: two matched development successes"]
  Q --> F["Publish full qualification freeze"]
  F --> R["Publish eight new evaluation cases"]
  R --> I["First launch interrupted; no raw ledger"]
  I --> J["Registered exact retry; 16 real calls"]
  J --> O["Separate state and receipt audit"]
```

The arrows show reachable chronological publication and execution. The hidden evaluation references do not enter the producer; only the public brief, current state and available operations and revisions are placed in the prompt. The frozen development tasks themselves are public calibration. The evaluation cases were authored only after the positive gate and are now public, not future holdouts.

| Item | Pinned commit | What was recorded |
| --- | --- | --- |
| Qualification registration | `4f9ec58c1fdda0e1559307faf7035cfe7a415e53` | [Protocol](protocol.json), exact public development fixture and [runtime lock](runtime-lock.json). |
| Positive gate freeze | `181b2f857fbc77a2fdf6d1146a96e7ff9e0c1711` | Actual [eight development arms](qualification-freeze.json), showing two common successes; [independent summary](qualification-summary.json). |
| Exact evaluation registration | `072a2a37c47d5c290b972bf52774720464efb698` | [Eight new fixtures](evaluation.json), two per family, before any evaluation call. |
| Exact retry registration | `ca65980f54d01bee9e84280a1148857720a38669` | [Disclosed interruption](evaluation-interruption.md): the first process disconnected and no proposal, per-call timing, or raw output was recovered. The unchanged complete retry is the measurement below. |

The published qualification file SHA-256 `68183d79427243ea98cd5f478d9f53f735f3ceed07b6b563cac95fcd040315d2` is bound by the evaluation command and every evaluation receipt. The evaluator was passed the immutable case record separately from the producer. No choices, thresholds, prompts or cases changed after the interruption, and interrupted calls are not reported as model successes, errors or zero-cost attempts.

## Real decoding and controls

The whole route uses a released [Guidance](https://github.com/guidance-ai/guidance) selection over complete dependent records. The staged route uses Guidance to select the operation, appends its exact key and separators, then uses Guidance to select the value and revision in the same local model engine. Terminal languages are equal: 24 forms per case. The initial ChatML text is explicitly assembled by the frozen runner; the package warns that the GGUF Jinja tool-aware template does not load directly, so no role-template rendering is relied on. All 16 first native logits requests matched the real qualified ChatML token sequence; each arm starts with cleared native KV. The same source-built llama.cpp CPU libraries are pinned by [the runtime lock](runtime-lock.json), and the emitted records come from actual Qwen generation, not a mock or offline parser replay.

For the eight held-out cases, the exact production tokenizer round-tripped all legal records. A known positive completed in the whole grammar and each staged operation/value/revision matcher. The maximum real prompt (including the inserted BOS) was 210 of 1,024 positions; the maximum legal answer including stop allowance was 12 of 32. Each case had negative semantic controls for stale revision, illegal operation/key association, and a coherent wrong edit. The [independent cross-check](crosscheck.py) reimplements edit-state and ledger classification without importing the producer or the original judge, and rejects omission, duplication, stale recorded as success, and a mismatched initial token prefix.

## Held-out results

| Metric across eight complete retry calls per arm | Whole | Staged |
| --- | ---: | ---: |
| Independently accepted | 4/8 | 4/8 |
| Stale revision | 4/8 | 4/8 |
| Inconsistent dependent fields | 0/8 | 0/8 |
| Infrastructure failures | 0 | 0 |
| Guidance completion-loop entries including literals | 16 | 64 |
| Logits requests | 35 | 67 |
| Actual native decode calls | 35 | 59 |
| Native positions including prefill | 1,707 | 1,715 |
| Retokenized visible output positions | 78 | 78 |
| Summed elapsed | 42.359 s | 43.422 s |
| Nested native decode time | 41.563 s | 42.138 s |
| Process CPU across threads | 166.187 s | 169.006 s |
| Complete-retry elapsed per accepted edit | 10.590 s | 10.856 s |

The same four cases passed in both arms: e101, e103, e104 and e108. The other four matched strings were rejected on revision first; three also selected the wrong operation. Every reply used the revision with the larger numeric suffix in this panel, regardless of which revision the brief marked current. This exact correlation is not a causal test of ordering or a general model rule. All paired outcomes tie at task level; the 256 empirical resamples of the four case-family blocks give [0, 0] for this fixed panel. It does not follow that the methods are generally equivalent.

![Complete held-out run elapsed time, with native decode nested](evaluation-cost.svg)

The [summary](evaluation-summary.json) separates 1.233 seconds of native initialization and 12.180 seconds of tokenizer/grammar qualification for the retry from its per-call elapsed totals. The separately retained development gate cost 26.728 seconds whole and 26.494 seconds staged in generation, plus 2.819 seconds setup and 7.455 seconds controls. No paid inference service was used. The unobserved interrupted run's consumed time is unknown; no throughput or price is inferred, and the chart does not include that usage. More local staged decode entries are observed, but one batch cannot establish a host-independent speed result.

## Reproduction and decision boundary

Read [the exact observations](evaluation-raw.json), [state and receipt cross-check](independent-check.json), and the [preregistered method](protocol.json). The complete captured raw transcript digest is `b7d56e22824b5e770ac8fb126a44af6fa582a732c04de1097821a390158152e4`. It is compactly serialized but retains the per-arm reply inputs, token IDs, counts, and timing records.

~~~sh
study=research/language-design/RT-01/GUIDANCE-QWEN-1P5-STAGED-01
python3 -B "$study/audit.py" "$study/qualification-freeze.json" | cmp "$study/qualification-summary.json" -
python3 -B "$study/audit.py" "$study/evaluation-raw.json" | cmp "$study/evaluation-summary.json" -
python3 -B "$study/crosscheck.py" "$study/evaluation-raw.json" "$study/qualification-freeze.json" | cmp "$study/independent-check.json" -
python3 -B "$study/cost.py" | cmp "$study/evaluation-cost.svg" -
~~~

All four comparisons succeeded. The cross-check prints whole and staged verdict totals `accepted: 4`, `stale: 4`, with 1,707/1,715 native positions and four rejected mutations. To acquire fresh observations locally, use the verified GGUF and [native package environment](environment.txt) with the exact pinned library digests. Run the [runner](runner.py) with `"$QWEN_GGUF" evaluation "$out" --qualification "$study/qualification-freeze.json" --qualification-sha 68183d79427243ea98cd5f478d9f53f735f3ceed07b6b563cac95fcd040315d2`. Fresh timing values change; do not replace captured observations or their registered chronology.

This is sufficient evidence for the scoped comparison of actual whole and staged generation, independently checked edit outcomes and complete-retry costs. It does not warrant selecting a production route or claiming equivalent behavior. A future study that makes stale revision syntactically impossible or independently varies display order and numeric suffixes is a different intervention. The original negative development gate remains unchanged.

```research-verdict
{
  "study": "guidance-dependent-fields",
  "criterion": "c2",
  "protocol": {
    "commit": "072a2a37c47d5c290b972bf52774720464efb698",
    "path": "research/language-design/RT-01/GUIDANCE-QWEN-1P5-STAGED-01/protocol.json"
  },
  "observations": [
    "research/language-design/RT-01/GUIDANCE-QWEN-1P5-STAGED-01/qualification-freeze.json",
    "research/language-design/RT-01/GUIDANCE-QWEN-1P5-STAGED-01/evaluation-raw.json",
    "research/language-design/RT-01/GUIDANCE-QWEN-1P5-STAGED-01/evaluation-summary.json",
    "research/language-design/RT-01/GUIDANCE-QWEN-1P5-STAGED-01/independent-check.json"
  ],
  "independent_check": "research/language-design/RT-01/GUIDANCE-QWEN-1P5-STAGED-01/crosscheck.py",
  "controls": "Eight held-out cases have all 24 legal terminal forms round-tripped on the exact production tokenizer; positive whole and segmented matcher witnesses fit 12 positions including stop against the limit of 32; independent negative revision, dependent-key and wrong edit controls plus four altered receipt controls.",
  "paired_analysis": "Eight matched tasks across four fixed families; 4/8 accepted in each arm and the same four rejected, with a descriptive 256 family-block resampling range [0,0].",
  "cost": "Complete exact retry: whole/staged 35/59 native calls, 1707/1715 forwarded positions, 42.359/43.422 summed seconds and 10.590/10.856 seconds per acceptance. Qualification and token controls separate. Interrupted previous attempt had unavailable telemetry; complete-retry sums are not total effort of both launches.",
  "outcome": "For the exact Qwen 1.5B profile, both routes qualify on the same two public development cases and tie on all eight prospectively released evaluation cases. There are no dependent inconsistencies; exact semantic judging rejects four stale proposals per arm.",
  "limitations": "One fixed local model and synthetic scalar-edit vocabulary, no generalized speed claim, ordinary Toolchain publication, or population equivalence. The disconnected first evaluation is disclosed and excluded because no observations are available; the preregistered complete retry preserves all costs of its own launches."
}
```
