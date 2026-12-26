# RT-01 — Actual DSPy COPRO instruction optimization on native held-out staged edits

**Registry:** `dspy-instruction-optimization/c2`. Candidate completion evidence for independent integration review.

The [earlier preregistered TinyStories comparison](../DSPY-PROSPECTIVE-FREEZE-01/REPORT.md) did not identify two useful distinct instructions or establish a live optimizer search. This study runs released [DSPy COPRO 3.5.1](https://github.com/stanfordnlp/dspy/blob/3.5.1/dspy/teleprompt/copro_optimizer.py) with an actual native candidate-proposal call and actual downstream candidate-scoring calls. No DummyLM, replay cache, manually supplied alternate or external endpoint is used. Public weights are [official Qwen2.5-Coder-1.5B-Instruct Q4_K_M](https://huggingface.co/Qwen/Qwen2.5-Coder-1.5B-Instruct-GGUF/tree/f86cb2c1fa58255f8052cc32aeede1b7482d4361). The GGUF, its native tokenizer inventory, native llama.cpp 0.3.19, DSPy and Outlines Rust format bridge are exactly pinned. The [own local adapter](runner.py) supplies only raw produced text and local call metadata to COPRO; its LM interface disables any direct network/provider generation. The optimizer's field prefix is fixed to `Edit:` in its signature and never prepended to raw JSON. Both task arms use the same grammar, native argmax restriction, brief, caps and generic repair wording. The only experimental program change is the optimizer-selected instruction supplied to the producer.

```mermaid
flowchart LR
    D["Fresh development-only brief states"] --> C["Released COPRO ranking"]
    P["Actual local Qwen instruction proposal"] --> C
    C --> F["Immutable distinct instruction freeze"]
    F --> E["Independent fresh held-out roster"]
    E --> O["Original ordered task adapter"]
    E --> S["Selected ordered task adapter"]
    O --> J["Independent stage, scope, amount and effects judge"]
    S --> J
    J --> R["One local repair if that route fails"]
```

The original instruction is “Produce the requested two-stage quota change.” The actual proposal selected by COPRO is “Given a task brief, select the current revision and target pool, then compute and apply the final quota to that pool with the requested ordered effects.” On development it wins 93.92 versus 73.36 under the preregistered semantic-first and generation-position-second score, independently accepting 4/4 versus 3/4. No tie is invoked. COPRO's selection is frozen before any held-out roster exists.

The [independent judge](judge.py) expects the issued ticket, exact current revision, selected pool, same pool in stage 2, exact final amount, no other state changes and ordered effects. Its arithmetic and effect checks are not delegated to the model. The four held-out task families add operations not present in development: summing two pools, a capped increase, a sequential net update, and a branch dependent on another pool's quota. [Independent arithmetic derivation](check-heldout.py) computes all eight gold amounts without using model outputs. Gold amounts and derivation metadata never reach the producer; the brief exposes only visible state and user request. Every actual prompt has a verified known valid native completion including EOS, and separate same-shape wrong binding/scope/value/order controls fail independent admission.

## Prospective chronology

| Stage | Exact immutable revision |
| --- | --- |
| Initial protocol and development-only cases, before model calls | `358506455caee9c3e77a1785e3d1bc50a004b897`, [preregistration](protocol.json) |
| Actual proposal, all development evaluations and distinct selected instruction, before held-out authoring | `edda274139cb263d92d76c7f219847ec8e3de463`, [selection freeze](development-freeze.json) and [independent ranking](development-summary.json) |
| Eight fresh held-out prompts and independent target derivation, before model calls | `dc3617ff8d0ed2dfc24a95dbc8455ab0d03d973f`, [held-out lock](heldout-lock.json) and [roster](evaluation.json) |
| Archived new first-pass and repair observations | `de05629f795fa6f3855b56969516f8a47566b347`, [raw](evaluation-raw.json) and [audit summary](evaluation-summary.json) |

The released optimizer saw only the four development tasks. The proposal generator gets the initial instruction and general task description but no actual case or answers. The selected branch is frozen with exact SHA-256 `d91252a1d7c23d230e73a560be94baff5e011a284c5e991cf03aac9f076416fd`. No post-hoc optimization, held-out tuning or silent retry occurs: only an original first call and, if it fails, one generic repair to that same arm using its previous response quoted as data.

## Matched held-out result

| Eight edits per program | Original | COPRO-selected |
| --- | ---: | ---: |
| First-pass independent accepts | 1/8 | 1/8 |
| Further accepts from actual repairs | 3 | 2 |
| Final accepts after at most one repair | 4/8 | 3/8 |
| Actual held-out model calls | 15 | 15 |
| Included repair calls | 7 | 7 |

The development gain did not transfer. The selected instruction gets the capped case `hold_tin` right immediately (9 rather than the original's 12; original repairs to 9), but it changes `hold_copper` to 9 rather than 7, a persistent regression even after repair. The selected first-pass differences cancel within the capped family. The other three arithmetic families have no paired acceptance difference. Both programs repair `hold_peppermint` and `hold_indigo`, and both fail `hold_walnut`, `hold_ruby`, `hold_orchid` and `hold_larch`. The unchanged acceptance on `hold_ruby` conceals a different error: selected initially computes the intended value but binds stage 1 to the condition pool while the apply stage edits another pool; the original instead emits an incorrect quota and effect names. Independent stage checks refuse both. All thirty actual calls reached the exact native stop; malformed graph semantics did not count as successes.

The selected-minus-original first-pass difference is 0/8, and final is −1/8. Enumerating all 256 ordered resamples of four family clusters gives descriptive intervals [0, 0] first and [−0.375, 0] final. Both first-pass discordances occur in one cluster and cancel. These coarse fixed-cohort summaries are not population confidence intervals for general DSPy optimization.

## Measured inference and optimization cost

| Resource | Held-out original | Held-out selected | Selected, optimization included |
| --- | ---: | ---: | ---: |
| Actual native calls | 15 | 15 | 24 |
| Input positions | 3,128 | 3,424 | 4,981 |
| Generated positions including native stop | 609 | 605 | 981 |
| Model wall elapsed (summed) | 129.339 s | 123.088 s | 197.726 s |
| Process CPU (summed across threads) | 461.958 s | 441.313 s | 706.020 s |
| Model wall per accepted final edit | 32.335 s | 41.029 s | 65.909 s |

![Observed local inference and actual optimization cost](evaluation-cost.svg)

All optimization inference is charged to the selected program: one actual proposal (10.443 s; 193 input and 50 emitted positions) plus eight actual development scoring calls (64.195 s). Total actual optimization is 74.638 s, 1,557 input and 376 emitted positions, including both development candidate routes. The entire study issued 39 actual model calls including 14 repairs and used 8,109 input and 1,590 emitted positions including native stops. Matcher and restricted selection are nested in full inference: 16.232 s original and 14.615 s selected on the held-out pool; an additional 9.782 s matcher portion is nested inside optimization spend. Cold runtime setup (6.788 s development, 5.354 s held-out) and two index builds per phase are separate from model wall. These are traced local times, not timing significance, external usage or billed cost. A lower aggregate selected held-out wall does not improve cost per acceptable edit.

## Reproduction and boundary

The [raw receipt](evaluation-raw.json) SHA-256 `d7b2fafd40e09d6f50b2be3af37d26bf4bdeb32221879677291395d33b0b01d3` contains byte-exact produced JSON, actual input and selected/unchosen token evidence, stage faults and every repair. The [audit](audit.py) uses the exact production tokenizer and real Rust index without invoking native model forward to reconstruct prompts/allowed paths, candidate ranks, fail/repair rules, independent binding/scope/effect status, costs and family sensitivity. It refuses five altered ledgers. All actual held-out known positives fit within 42 of 128 generated positions including stop. Development references and the one actual proposal call's positive witness fit in their exact separately fixed cap. Same-wire negative controls change current revision, edited pool, final quota and ordered effects, and remain ineligible despite a complete grammar path.

Reproduce in this study with the pinned Python packages and native runtime:

~~~sh
python -B check-heldout.py
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python -B audit.py "$QWEN_GGUF" development-freeze.json --native-site "$PINNED_LLAMA_SITE" | cmp development-summary.json - || exit 1
  PYTHONHASHSEED="$seed" python -B audit.py "$QWEN_GGUF" evaluation-raw.json --native-site "$PINNED_LLAMA_SITE" | cmp evaluation-summary.json - || exit 1
done
python -B cost.py | cmp evaluation-cost.svg -
~~~

The arithmetic checker prints “Verified eight independently derived held-out target amounts in four distinct arithmetic families.” The audited receipts and figure compare byte-for-byte. This criterion measures whether actual development-only optimization improved untouched edits; an unfavorable result answers it. It does not establish that COPRO never helps, prove production publishing correctness, or select an adoption policy.

```research-verdict
{
  "study": "dspy-instruction-optimization",
  "criterion": "c2",
  "protocol": {
    "commit": "358506455caee9c3e77a1785e3d1bc50a004b897",
    "path": "research/language-design/RT-01/DSPY-COPRO-NATIVE-QWEN-01/protocol.json"
  },
  "selection": {
    "commit": "edda274139cb263d92d76c7f219847ec8e3de463",
    "path": "research/language-design/RT-01/DSPY-COPRO-NATIVE-QWEN-01/development-freeze.json"
  },
  "observations": [
    "research/language-design/RT-01/DSPY-COPRO-NATIVE-QWEN-01/evaluation-raw.json",
    "research/language-design/RT-01/DSPY-COPRO-NATIVE-QWEN-01/evaluation-summary.json"
  ],
  "independent_check": "research/language-design/RT-01/DSPY-COPRO-NATIVE-QWEN-01/audit.py",
  "controls": "All real local proposal, development, first-pass and repair requests have an exact positive completion within the pinned tokenizer budgets including native EOS. Independent stages refuse same-shape stale binding, unrelated scope, wrong amount and reversed effects. Held-out arithmetic derivation confirms eight novel target amounts and native-token/ledger audit refuses five altered transcripts.",
  "paired_analysis": "Eight fixed matched edits in four untouched arithmetic families. Both 1/8 first: improvement hold_tin and regression hold_copper cancel. Original 4/8 after repairs, selected 3/8; hold_copper is the single persistent regression after repair. The 256 descriptive family resamples give [0,0] first and [-0.375,0] final for selected minus original, not population inference.",
  "cost": "Actual COPRO one live proposal plus eight live development scoring calls; 1557 input/376 emitted positions including stop and 74.638s summed local inference. Both evaluation arms made 15 calls including seven repairs; original 3128/609 and 129.339s, selected 3424/605 and 123.088s. Final per accepted 32.335s original, 41.029s selected or 65.909s including all optimization. Setup separate; no billed cost.",
  "outcome": "Released COPRO genuinely chose a distinct development winner (4/4 vs 3/4, score 93.92 vs 73.36). That win did not transfer to these unseen families: first acceptance tied and final acceptance/cost per accepted edit worsened. No useful optimization gain on this exact cohort.",
  "limitations": "One exact quantized local model, structural grammar support, four fixed arithmetic families and an independent finite graph oracle; not a claim about general DSPy quality, external traffic, production LLMLang semantics, or latency speedup."
}
```
