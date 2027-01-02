# RT-01 — SGLang independent requests and shared-prefix DSL branches

[PLAN §4.1](../../../PLAN.md#41-model-assisted-authoring) asks whether constrained replies or branch orchestration produce more applicable edit candidates. The [prior source comparison](COMPARISON-SGLANG-LLMLANG.md) identifies the relevant API paths and the difference between syntax and semantic admission. This experiment runs the actual pinned SGLang Python DSL and RuntimeEndpoint through a local scripted HTTP service, XGrammar and the real LLMLang Toolchain. It measures frontend requests and acceptance outcomes. It does not measure inference, KV residency or live model quality.

## Design

There are six edit cases with three scripted candidates each. The free arm returns the exact scripted strings. The schema arm passes the exact JSON schema through the same SGLang API and runs XGrammar's byte-token matcher inside the loopback service. If the original script is invalid, the service selects one fixed eligible alternate. This is a deterministic substitute for choosing among candidate generation paths. The alternate was chosen by the fixture, so it supplies no estimate of what a live model or its constraint decoder would choose.

The orchestration factor compares three independent `run` calls with one DSL function that explicitly materializes its common prefix before `fork(3)` and `join()`. Each route sends the same public text, slot, token limit and temperature for the three generation requests. The branch route also sends a zero-token prefix preload per case. The explicit `text()` barrier makes the prefix available when the pinned frontend decides whether to send that preload. No cache hit is inferred from the preload request.

```mermaid
flowchart LR
    A["Six tasks and three candidate scripts each"] --> I["Independent runs or synchronized DSL fork and join"]
    I --> W["Real RuntimeEndpoint HTTP requests"]
    W --> P["Free script or exact XGrammar shape gate"]
    P --> S["Strict decoding and exact workspace revision"]
    S --> B["Verify the promised scalar behavior before publication"]
```

Each arm gets 18 attempts. Every valid reply is tried in its own real workspace with the fixed result contract. Stale, wrong-body and syntactically malformed attempts produce different outcomes. The raw variant count includes malformed variants. The decoded variant count counts distinct candidate payloads that reach the Toolchain.

| Per arm | Malformed | Stale | Failed verification | Published | Distinct raw / decoded | Extra prefix preloads |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Independent, free | 8 | 2 | 2 | 6 | 10 / 3 | 0 |
| Independent, schema | 0 | 2 | 2 | 14 | 3 / 3 | 0 |
| Branches, free | 8 | 2 | 2 | 6 | 10 / 3 | 6 |
| Branches, schema | 0 | 2 | 2 | 14 | 3 / 3 | 6 |

The schema arm makes eight substitutions per orchestration. It does not eliminate stale edits or wrong bodies. Both orchestration routes send the same generation requests and receive the same results in the fixture; only the explicit preload traffic differs. The matched 72 generation attempts and 12 additional prefix preload calls show why request budgeting, prefix reuse and edit acceptance need separate measurement.

## Reproduction and limits

Use CPython 3.12.14, the [SGLang frontend pin](https://github.com/sgl-project/sglang/tree/40fa10022ceab0c782dd59ce956b70551fbb5c1c) with source archive SHA-256 `19ea5b97972d568408f2745ac52b62c95bbcede283b6787d699cc20d4d7f1a90`, XGrammar 0.2.9, and the pinned Toolchain at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with Rust 1.85.1, Boogie 3.5.5 and Z3 4.13.3-1. Use an environment with XGrammar and its CPU dependencies as in the [scalar grammar study](RT-01-XGRAMMAR-SCALAR-REPLAY.md) and add the SGLang frontend transport dependencies `aiohttp`, `requests`, `pybase64==1.4.3`, `pillow==12.0.0` and `msgspec==0.20.0`. Expose the pinned source's `python` directory on `PYTHONPATH`. The [runner](SGLANG-FRONTEND-REPLAY-01/run.py) binds the exact frontend and verifier fixtures. The [receipt](SGLANG-FRONTEND-REPLAY-01/evidence.json) preserves every payload and categorical disposition. Hash seeds 37 and 91 agree byte for byte. The Mermaid flow was checked against the two request paths. Hosted rendering remains unverified.

```sh
fixture=research/language-design/RT-01/SGLANG-FRONTEND-REPLAY-01
PYTHONPATH="$SGLANG_SOURCE/python:${PYTHONPATH:-}" PYTHONHASHSEED=37 \
  python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > sglang-replay.json
cmp "$fixture/evidence.json" sglang-replay.json
```

The actual model server, model/tokenizer behavior, cold and warm cache measurements, performance effects of batching and variable live attempt success remain outside this run. The experiment does not deploy or authorize an external model endpoint.
