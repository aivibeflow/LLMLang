# RT-01 — Matched SGLang and vLLM prefix-trace protocol

[PLAN §4.1](../../../PLAN.md#41-model-assisted-authoring) requests cold/warm prefix comparisons under matched model, tokenizer, decoding, and hardware. This study pins SGLang `40fa10022ceab0c782dd59ce956b70551fbb5c1c` and vLLM `v0.10.2`, reviews their relevant server code and rehearses a shared request/response driver. The driver has a deterministic loopback self-test. No matched live timing measurements were available.

## What the two servers report

| Concern | SGLang pin | vLLM 0.10.2 pin |
| --- | --- | --- |
| Prefix caching | Radix tree can match nested token prefixes. This source path does not establish which nodes remain resident for a real request. | The V1 cache records reusable prefix blocks. This source path does not establish cache residency or real hit counts. |
| Reset on idle test service | `POST /flush_cache` invokes the tokenizer manager and reports a failure when reset is unsuccessful. | `POST /reset_prefix_cache` is a development-only endpoint. The HTTP handler does not check the engine's reset result. |
| Usage reporting | The OpenAI-compatible route can emit cached prompt tokens when configured to report them. | Enable prompt token details. In this pin's completion path, zero reuse can leave the detail omitted. |
| Grammar | XGrammar is the documented default for structured outputs, with explicit grammar selection available. | Guided-decoding backend can be pinned to XGrammar. Cross-engine comparisons using it share a grammar implementation. |

The driver resets an isolated service, immediately requests one streamed completion and then repeats the same request without another reset. A cold sample is a **post-reset** observation. Where the server supplies cache usage, verify cold and warm behavior in that telemetry. A 200 response from vLLM's reset endpoint alone does not establish zero reuse. Missing cached-token fields remain missing. The runner measures the first nonempty streamed text, which can contain more than one generated token, and reports the full request's completion tokens per second. Those metrics include transport and serving overhead. Greedy decode settings, schema bytes, attempt seed, model name, input prompt bytes and concurrency one are held fixed. Record and compare tokenizer and weights digests and hardware in the supplied engine manifest. Segregate warm-up, cold validity checks and any additional concurrency levels.

```mermaid
flowchart LR
    P["Pinned prompt bytes and model/tokenizer manifest"] --> S["Isolated local SGLang service"]
    P --> V["Isolated local vLLM service"]
    S --> R["Reset then run cold and identical warm pair"]
    V --> R
    R --> T["Capture first text, usage and total duration"]
    T --> E["Compare only matched settings and observed cache counts"]
```

The loopback test checks two request modes across two endpoint shapes and two repetitions, eight cold/warm pairs. It ignores role-only chunks for the first-text event, preserves end-of-stream usage, and confirms that an omitted cold `cached_tokens` field stays absent while the scripted warm value is 192. The [self-test receipt](ENGINE-PREFIX-TRACE-01/self-test.json) contains no recorded timing because the endpoint is scripted. It has no grammar or inference accuracy evidence. The [SGLang frontend replay](RT-01-SGLANG-FRONTEND-REPLAY.md) separately exercises the genuine DSL, real matching and exact Toolchain acceptance.

The [cache-structure replay](RT-01-ENGINE-CACHE-STRUCTURES.md) separately executes the pinned radix-tree and block-pool routines over 23,814 common-prefix cases. The vLLM request manager shortens 414 selected hits at its last-token boundary. These CPU-only source-slice observations exclude serving telemetry.

## Environment and execution boundary

The current Linux x86-64 environment exposes Xeon Platinum 8370C CPUs with AVX-512F and no AMX flag, CUDA GPU device, ROCm device or render device. A live common accelerator profile was unavailable. Retrieval of the public candidate checkpoint metadata from `https://huggingface.co/api/models/Qwen/Qwen2.5-0.5B-Instruct` returned HTTP 403 on the current route. The report does not pin that model as a verified local identity. No paired CPU inference configuration was established. Exact hardware, model and tokenizer configurations need to be present before treating a trial as a performance comparison.

For a future isolated run, use the same local model files on one hardware configuration, served sequentially or on dedicated identical devices. Select XGrammar explicitly (`--grammar-backend xgrammar` on the SGLang pin and `--guided-decoding-backend xgrammar` on vLLM 0.10.2), turn on prefix and usage reporting for both, and enable vLLM development endpoints only on the test service. Record all invocation flags, including tokenizer, dtype, batch and prefix configuration, in a manifest passed to the driver. The required manifest fields are `model`, `weights_digest`, `tokenizer_digest`, `hardware`, `sglang_version`, `vllm_version`, `sglang_command`, and `vllm_command`. Check cold hit counters and keep trials with unconfirmed reset separate. Source archiving and the self-test used CPython 3.12.14; the two test seeds produced identical receipts.

```sh
fixture=research/language-design/RT-01/ENGINE-PREFIX-TRACE-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" --self-test > prefix-self-test.json
cmp "$fixture/self-test.json" prefix-self-test.json
python3 -B "$fixture/run.py" --sglang http://127.0.0.1:30000 \
  --vllm http://127.0.0.1:8000 --manifest engine-manifest.json > engine-prefix-measurements.json
```

The final command is the unexecuted measured route. If a shared grammar backend or streaming telemetry is unsupported, record that specific missing cell instead of comparing a different configuration. No throughput or TTFT ranking follows from this report. Mermaid source was checked against the runner. Hosted rendering remains unverified. [SGLang protocol and reset source](https://github.com/sgl-project/sglang/blob/40fa10022ceab0c782dd59ce956b70551fbb5c1c/python/sglang/srt/entrypoints/http_server.py) · [SGLang grammar selection](https://github.com/sgl-project/sglang/blob/40fa10022ceab0c782dd59ce956b70551fbb5c1c/docs/docs/advanced_features/structured_outputs.mdx) · [vLLM cache design](https://github.com/vllm-project/vllm/blob/v0.10.2/docs/design/prefix_caching.md) · [vLLM reset source](https://github.com/vllm-project/vllm/blob/v0.10.2/vllm/entrypoints/openai/api_server.py) · [vLLM structured outputs](https://github.com/vllm-project/vllm/blob/v0.10.2/docs/features/structured_outputs.md)

The [independent receipt audit](ENGINE-PREFIX-TRACE-AUDIT-01/REPORT.md) checks exact rosters, timing arithmetic and raw hit counters with missing telemetry preserved. Its synthetic qualification does not establish an engine performance result.
