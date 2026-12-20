# RT-31 — Qualification of a shared label decoder for three syntax profiles

- **Registry study:** `syntax-profile-trials/c2` (remains open)
- **Experiment:** `RT-31-DECODER-QUALIFICATION-01`
- **Evidence:** Local development-only inference; qualification rejected, no held-out trial
- **Registration:** [fc19903ebe88c67ea114fd501403d6ee9ecb60e3](https://github.com/aivibeflow/LLMLang/commit/fc19903ebe88c67ea114fd501403d6ee9ecb60e3), before collection

## Question and scope

The [earlier TinyStories pilot](RT-31-PINNED-PROFILE-TRIALS.md) returned its explicit refusal for every supported edit. This development qualification uses a different instruction-tuned local model and chooses among identical single-letter responses for all three spellings. That removes profile-specific output spelling and unequal choice length from the decoder. The protocol asks whether this route can clear modest positive and unsupported controls before spending on held-out edits. It does not compare the old and new models causally: the decoder also changed since the earlier pilot.

The frozen [protocol and cases](DECODER-QUALIFICATION-01/protocol.json) fix candidate order within each profile comparison, seed, sampling, grammar, response/context budget and pass rule. The only changed input within each matched comparison is the surface spelling of the initial and four candidate expressions. The two addition cases are the same semantic task with switched option positions; they are controls for choosing by a fixed position, not independent families. The subtraction case and genuinely unavailable asynchronous request are distinct development controls. The independently parsed scalar subset of the three research spellings is exercised, not all of their adapters or the maintained Toolchain.

```mermaid
flowchart LR
  C["Fixed semantic choices and request"] --> S["Render three matched spellings"]
  S --> P["Check token budget and scalar oracle"]
  P --> M["Pinned model; same A–E grammar"]
  M --> A["Audit raw label and EOS"]
  A --> G["Check registered development gate"]
  G -->|fails| X["No held-out run"]
```

## Outcome

All five allowed labels are unique single tokens. Each request consumed 134–151 prompt tokens, plus the reserved eight-position generation budget against 2,048 context positions. All 12 responses had one valid allowed label and the native EOS in exactly two generated positions. The original collector counted that return as malformed because it compared the returned ID list to the label alone. Its raw result is preserved. The [independent retrospective audit](DECODER-QUALIFICATION-01/audit.py) checks the actual server-reported `eos` finish, exact installed EOS ID 2, requested grammar, token IDs, nontruncated prompt echo and exact case/route roster. Only the format attribution changes; the registered qualification decision remains a refusal.

| Control | Correct | Infix | JSON tree | S-expression |
|---|---|---|---|---|
| Replace added constant | C | A | B | A |
| Same task, switched labels | A | B | B | B |
| Replace subtracted constant | D | A | B | A |
| Unavailable behavior | E | A | B | A |

All nine supported outputs are wrong-value, not formatting failures or unsupported replies. For all three unavailable controls the model proposed arithmetic and the judge rejected that choice. None of the 12 controls passes. The twelve local calls took 6.822 seconds in total around the HTTP calls, including every failure; setup and tokenization checks are excluded. No paid service was called. The [runtime record](DECODER-QUALIFICATION-01/runtime.json) pins the actual loaded Q8 SmolLM2-135M-Instruct derived GGUF and llama.cpp b6700 CPU binary; `model: gpt-3.5-turbo` in the raw response is a local server alias, not a hosted model identity.

## Decision boundary

Do not spend on a held-out trial with this combination. The smallest next test is to freeze **one** more code-tuned local checkpoint and rerun these same four development cases and three profiles with the same tokenization verification, EOS-aware response check, option order, and pass threshold. Do not change the responses or promote the existing outputs to scored results. If the route can pass varied supported targets and the actual unavailable control, publish a distinct holdout protocol with the established parser and ordered-effects oracle, and keep binding, value and trace families separate in paired analysis. Neither this refusal nor the earlier TinyStories results rank the three syntaxes.

## Reproduction

Fetch the [pinned CPU archive](https://github.com/ggml-org/llama.cpp/releases/download/b6700/llama-b6700-bin-ubuntu-x64.zip) and [pinned GGUF](https://huggingface.co/bartowski/SmolLM2-135M-Instruct-GGUF/resolve/09816acd5d99df7be770d85ea30822623dab342c/SmolLM2-135M-Instruct-Q8_0.gguf). Verify their complete SHA-256 digests and lengths recorded in the protocol before extracting or loading them. Run the extracted `llama-server` with the relative model path, CPU only, `--host 127.0.0.1 --port 31987 -ngl 0 -c 2048 -t 2 -np 1 --no-warmup`. Record the startup EOS and loaded model metadata. Use CPython 3.12.16.

```sh
d=research/language-design/RT-31/DECODER-QUALIFICATION-01
python3 -B "$d/check.py" http://127.0.0.1:31987 > /tmp/rt31-qualified-rerun.json
python3 -B "$d/audit.py" "$d/evidence.json"
```

The [original raw records](DECODER-QUALIFICATION-01/evidence.json) retain the collector's attribution and complete responses. The [audit output](DECODER-QUALIFICATION-01/audit-result.json) records 12 valid shapes, the corrected outcomes and an unqualified result. Fresh timings can vary. No maintained Toolchain edits, held-out data, design decision, or production syntax recommendation follows.
