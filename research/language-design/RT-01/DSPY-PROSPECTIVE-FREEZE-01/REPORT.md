# RT-01 — Prospective development freeze for DSPy instruction selection

**Registry:** `dspy-instruction-optimization/c2`; new prospective bounded evidence, do not promote the criterion.  
**Model under observation:** pinned TinyStories 15M, CPU greedy native tokenizer and decoder.  
**Baseline:** `153976c60f209f761da543f3a8b7e3e3760287f9`.

## Question and evidence boundaries

Would a fixed, development-only two-candidate instruction search improve a small local producer's first or repaired semantic edits on untouched task variants? The [prior pinned local study](../RT-01-DSPY-PINNED-LOCAL.md) measured a similar bounded search but did not establish prior publication of the selection freeze. The new run establishes observable chronology, checks budget fit on the exact production prompt strings for this trial, and compares actual native calls. It does not substitute local storytelling-model performance for an instruction-tuned participant or a live LLMLang Toolchain publication.

The staged edit here is a single arithmetic-body replacement with exact current revision, not a multi-operation workspace edit. A separate AST interpreter checks 33 input values against case-specific arithmetic functions, then checks the allowed edited structure. Case definitions and references never enter the producer process: the runner passes the pinned model and tokenizer paths, capped exact prompt, and sampling settings. The producer receives visible source and user-facing edit request, not the reference body, hidden expected values, registry, or evaluator script contents.

## Frozen chronology

```mermaid
flowchart LR
    A["Development protocol and fixed instructions"] --> B["Six actual development calls"]
    B --> C["Publish exact decision and transcript freeze"]
    C --> D["Release new four-family evaluation cohort"]
    D --> E["Matched native calls and independent transcript recount"]
```

The arrows denote actual reachable repository order, not a claim of statistical independence between the two calls with the same selected instruction.

1. The [protocol](protocol.json), development inputs, runner and oracle were already reachable at `dde7b20f947548d6372a5d35e9bc9566f963fc5e` before any development measurement.
2. The [full development freeze](development-freeze.json) was pushed and read back at `c7d083f657d779e7aed5009f2c07d522b5e71e77`. Its file SHA‑256 is `53e22025b5132c85beb7451ba35fa13a36715d5a1839ac199f898e7fa5986358`; each held-out receipt rebinds it. Both candidate instructions accepted 0/3. Each generated 192 positions. The preregistered exact tie-break retained the original.
3. New [eight evaluation inputs](evaluation.json), two per family (precedence, branch boundaries, product structure, and branch-local changes), were added at `1052504345fc884809aafcf1f71ff7d4bca80000`, after development freeze and before held-out inference. The task IDs differ from development and prior experiments. The control packets are now public, were authored after freeze, and are not a private benchmark for future runs.

[Released DSPy COPRO 3.5.1](https://github.com/stanfordnlp/dspy) independently scores the capture under the preregistered two-candidate procedure. Both scores are exactly 0.0; on that tie COPRO's native choice is the alternate, while the registered tie-break is original. The [COPRO receipt](copro.json) counts one **dummy** candidate proposal and six **dummy** cached-response replays; it does not convert those into actual inference calls or claim a live self-generated optimizer search. The native measurement is from six real development calls and the held-out calls below.

## Controls and results

All 36 development and 48 held-out tokenizer-qualified prompt/diagnostic controls passed. The tokenizer verified the real prompt-token prefix of every faithful complete response. Maximum prompt lengths were 85 and 88 tokens, maximum faithful replies with stop were 26 and 36, and the context and completion caps were 256 and 64. Each distinct task also accepted its known faithful JSON and refused stale revision, duplicate key, and wrong-value controls. The separate [ledger audit](audit.py) refused four further mutations: missing call, repeated call, extra unregistered prompt material, and changed sampled-position count.

| Route | First accept | After retry | Live calls | Input positions | Generated positions | Child CPU | Summed elapsed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Baseline evaluation | 0/8 | 0/8 | 16 | 1,216 | 1,024 | 41.55 s | 41.64 s |
| Selected evaluation | 0/8 | 0/8 | 16 | 1,216 | 1,024 | 41.82 s | 41.93 s |
| Selected, development included | same | same | 22 | 1,609 | 1,408 | 55.64 s | 55.84 s |

Every first attempt and retry was refused for outer shape; no reply reached semantic grading as an admitted edit. All 16 matched first/retry transcript pairs are byte-identical because the selected and baseline instructions are the same, despite two actual calls. There are no individual regressions or improvements at either checkpoint. The descriptive bootstrap of all 256 resamples of four family clusters is [0, 0] at both checkpoints. This is a degenerate within-panel summary of identical prompts, **not** uncertainty for a genuinely different instruction or for a broader population. Cost per accepted edit is undefined for both approaches. No billed token cost exists for this local CPU run; wall and child CPU are recorded per actual native call, setup and tokenizer qualification are separate, and prompt authoring, package installation and COPRO dummy replay are not treated as inference.

![Elapsed CPU-route comparison](cost.svg)

The chart uses the [machine-readable summary](summary.json) and shows additive subprocess elapsed measurements; it is not a speed significance claim.

## Reproduction and disposition

Use CPython 3.12.16 and the exact GCC and input hashes in [protocol.json](protocol.json). Public model bytes are pinned to [this TinyStories mirror revision](https://github.com/JLucGauvrit/Inference-HW/tree/86717a2ce87aacdaff365418dff45bad4f968c17), with upstream native runtime and tokenizer pinned to [llama2.c](https://github.com/karpathy/llama2.c/tree/350e04fe35433e6d2941dce5a1f53308f87058eb). Place `run.c`, `tokenizer.bin`, and `stories15M.bin` in `$MODEL_ASSETS`. Regenerated times will differ; compare transcript bytes and qualified outcomes, not fresh whole-ledger file hashes. The historical freeze must remain byte-identical for an audit of these published observations.

~~~sh
study=research/language-design/RT-01/DSPY-PROSPECTIVE-FREEZE-01
python3 -B "$study/audit.py" "$study/development-freeze.json" "$study/evaluation-raw.json" | cmp "$study/summary.json" -
python3 -B "$study/chart.py" | cmp "$study/cost.svg" -
# Optional exact package replay in an isolated environment populated from copro-environment.txt:
python3 -B "$study/copro.py" "$study/development-freeze.json" | cmp "$study/copro.json" -
# Fresh native held-out replay against the same frozen ranking:
work=$(mktemp -d)
pin=$(sha256sum "$study/development-freeze.json" | cut -d' ' -f1)
python3 -B "$study/runner.py" evaluation "$MODEL_ASSETS" "$work/evaluation.json" --freeze "$study/development-freeze.json" --freeze-sha "$pin"
python3 -B "$study/audit.py" "$study/development-freeze.json" "$work/evaluation.json"
~~~

This closes the chronology gap **for these observations**, not the usefulness of a real instruction optimization. Keep c2 open pending a fresh preregistered producer and development cohort capable of admitting at least one actual model-authored edit and producing a genuinely different selected arm. Positive tokenizer controls establish feasibility, not producer competence. The next discriminating step is a fixed-budget development-only qualification on the exact edit interface using an instruction-tuned local model, followed by new disjoint evaluation inputs published only after a successful freeze. Do not select a new prompt or producer using these public evaluation outcomes.
