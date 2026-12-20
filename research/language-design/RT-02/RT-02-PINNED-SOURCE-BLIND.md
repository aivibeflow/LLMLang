# RT-02 — Pinned local source-blind reconstruction

- **Registry study** `source-blind-reconstruction/c2`
- **Experiment** `PINNED-SOURCE-BLIND-01`
- **Baseline** `a24fdf26c692a16b28a4fa6db61fbf90ddb3a4e7`
- **Status** Exploratory observations for both declared corpora. Criterion c2 remains open.
- **Outcome** All six model responses were unreadable by the independent grammar.
- **Evidence** Actual local generation, exact typed packets, strict reader, deterministic renderer and independent source evaluators
- **Decision status** Exploratory

The [inherited live pilot](RT-02-INHERITED-SOURCE-BLIND.md) found faithful drafts that still disagreed with the source. Its model deployment was opaque. This experiment asks the same comparison using an exact local checkpoint and token budget. It measures whether the reader and fixed fallback preserve the supplied clauses when first responses from a small local language model are unusable.

The [protocol](PINNED-SOURCE-BLIND-01/protocol.json) is available with the results at `b7613b22`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not recover the reported protocol revision `29d39f43` or prompt revision `c4aa687a`. The order of edits and inference is based on the run account. A tokenizer-only preflight found that the first order prompt consumed 193 tokens, one over the allowance left by the 64-token generation cap. The fixture stopped before inference. With the concise instructions, all six typed JSON packets were unchanged, and the maximum prompt was 174 tokens in the model's 256-token context. Each case ran in a separate process with greedy sampling and the same runner, tokenizer and budget.

~~~mermaid
flowchart LR
    T["Exact typed packet and controlled sentence grammar"] --> M["Pinned standalone model continuation"]
    T --> D["Deterministic renderer"]
    M --> P["Check independent JSON and sentence grammar, then typed fidelity"]
    P --> H["Use faithful draft or checked deterministic fallback"]
    D --> H
    H --> E["Independent source and provenance evaluation"]
    S["Held evaluator requirements, outcomes and negative controls"] --> E
~~~

The model receives the typed packet and general rendering instructions. It does not receive the source request, accepted outcomes, source metadata or evaluator canary. A separate input audit compares the JSON suffix of all six prompts to the original packets and checks absence of each of the three withdrawal source sentences. The malformed packet and canary controls are refused before model calls. The result does not establish absence of training overlap.

## Observations

| Corpus | Calls | Prompt tokens | Generated tokens | Unreadable model replies | Checked fallbacks | Source-eligible after fallback | Source disagreements after fallback |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Order | 3 | 461 | 184 | 3 | 3 | 1 | 2 |
| Withdrawal | 3 | 512 | 115 | 3 | 3 | 1 | 2 |

Per repeat, the six calls produced 299 generated tokens and 1,084 decoded response bytes before display filtering. Two continuations used all 64 permitted tokens and four stopped at the checkpoint's delimiter. The total was 1,270 model forward calls, including prompt processing and stop-token decisions. No model reply produced an independently parseable draft. The deterministic renderer alone and the hybrid agreed in all six cases. Source eligibility was established only for the two matching cases in the bounded evaluator.

The independent order evaluation checks 484 observations per case. The two defects respectively add 22 and 110 candidate-only approvals, with zero source-only approvals. The independent withdrawal evaluation checks 3,402 observations per case. Its two defects give seven candidate-only and seven source-only observations, and 1,200 candidate-only with zero source-only. These are defects already present in the shown typed clauses. The model's unreadable text has no admitted clause semantics to compare. The planted altered draft and unreadable draft controls separately confirm fallback behavior, and the same visible packet with missing provenance stays unresolved.

Two executions produced byte-identical stable receipts at Python hash seeds 37 and 91. These repetitions retain the same greedy model settings. The two six-call lanes took 27.34 and 32.33 seconds of elapsed time and 27.27 and 32.15 seconds of child CPU time on the Intel Xeon Platinum 8370C x86-64 host. These sums include local process setup, model load and inference for the six corpus calls and exclude the two narrative controls and the evaluator. A separate narrative run matched the visible output bytes of the stock executable and the instrumented runner. It supplies a positive generation check and no additional corpus observation.

## Exact inputs and reproduction

Use the [acquisition receipt](PINNED-SOURCE-BLIND-01/acquisition.json) and the [exact Git LFS pointer](PINNED-SOURCE-BLIND-01/stories15M.pointer). Two public repository revisions provide the same pointer. The first public Git LFS endpoint supplied the complete 60,816,028-byte object, verified against that pointer's SHA-256. The [runner and tokenizer](https://github.com/karpathy/llama2.c/tree/350e04fe35433e6d2941dce5a1f53308f87058eb) are pinned independently. The [driver](PINNED-SOURCE-BLIND-01/check.py) verifies all three file hashes, builds the stock and instrumented executables with GCC 14.2.0 and binds the resulting executable identities. No model weights are stored in LLMLang.

From the repository root, prepare a directory containing the verified files. The convenience commands use standard Git LFS and the exact public source links. The run checks all inputs again.

~~~sh
study=research/language-design/RT-02/PINNED-SOURCE-BLIND-01
tools=$(mktemp -d)
git -C "$tools" init -q
git -C "$tools" remote add origin https://github.com/JLucGauvrit/Inference-HW.git
git -C "$tools" lfs smudge stories15M.bin < "$study/stories15M.pointer" > "$tools/stories15M.bin"
rev=350e04fe35433e6d2941dce5a1f53308f87058eb
for name in run.c tokenizer.bin; do
  curl -fsSL "https://raw.githubusercontent.com/karpathy/llama2.c/$rev/$name" -o "$tools/$name"
done
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$tools" "$(command -v cc)" "$out/time-$seed.json" \
    > "$out/seed-$seed.json"
  cmp "$study/evidence.json" "$out/seed-$seed.json"
done
python3 -B "$study/audit.py" "$PWD" "$out/seed-37.json" "$out/seed-91.json" "$out/time-37.json" "$out/time-91.json"
~~~

The [stable receipt](PINNED-SOURCE-BLIND-01/evidence.json) preserves exact prompts, token IDs, byte pieces, source distinctions and controls. The [audit](PINNED-SOURCE-BLIND-01/audit.py) recomputes counts and the [measured summary](PINNED-SOURCE-BLIND-01/summary.json) derives the original timing data ([37](PINNED-SOURCE-BLIND-01/timing-37.json), [91](PINNED-SOURCE-BLIND-01/timing-91.json)). A separate reviewer independently enumerated both complete finite products and confirmed the exact counts and pinned acquisition. The categorical comparisons and separate per-call timing artifacts give the denominators without a chart.

| Criterion | Disposition and limits |
| --- | --- |
| c2 · Run the same typed-only inputs with a pinned model and checked fallback for both corpora, retaining settings, costs, parse outcomes and source disagreements | The six exact packets support a retrospective check. Publish the typed-only inputs, final prompts, model budget and leakage controls before a fresh isolated run. Verify raw drafts and fallback decisions against the withheld source independently. The measured language model is a small narrative baseline. The comparison does not establish model success, instruction-tuned model quality, broad prompt robustness or production authorization. |
