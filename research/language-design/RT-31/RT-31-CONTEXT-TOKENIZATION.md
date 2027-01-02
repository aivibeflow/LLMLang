# RT-31 — Exact token costs for public task and pinned knowledge contexts

[PLAN §§7.8–7.9](../../../PLAN.md#78-knowledge-context-and-task-context-rt-14) separates context sufficiency from model performance. The [token-efficiency discussion](TOKEN_EFFICIENCY.md) proposes compact context representations. This study measures whether retaining the same public task text, provenance and required facts has different input costs under three representations. It checks missing facts independently of token cost. It does not submit anything to a language model.

## Matched inputs

The packet corpus uses all 73 released briefs from the 69 public assignments, including all five staged T30 versions. For the 14 author and auditor roles it includes the exact frozen project bytes as a distinct field beside the official brief. The exporter excludes future T30 stages and private test material. A second corpus reuses two real Git-sourced tasks at two revisions from the [pinned context study](../../toolchain-and-collaboration/RT-14/RT-14-PINNED-CONTEXT-REPLAY.md). It measures the full fact roster, mandatory facts only, a deliberately missing required fact, and the view after restoring the missing fact.

All formats carry an unchanged task identity, scope, fact roles, exact source references, content digests and text. Pretty JSON includes indentation. Compact JSON removes layout whitespace and retains string escaping. The literal text format places a compact metadata line before each raw fact, with a UTF-8 byte length to delimit it. Every representation is decoded back to exactly the same data. The code also verifies each source digest against its pinned Git or public exporter receipt and round-trips the rendered text through both vocabularies.

~~~mermaid
flowchart LR
    P["Released briefs and pinned Git facts"] --> C["Classify required and optional content"]
    C --> R["Encode exactly the same packet three ways"]
    R --> D["Decode and compare every field and source reference"]
    D --> T["Count with two pinned token vocabularies"]
    C --> A["Check required facts and the recorded recovery boundary"]
    T --> E["Compare token costs within paired scopes"]
    A --> E
~~~

## Observations

The experiment measures 267 rendered packets and 534 tokenizer round trips. Values below are medians in tokens. The full range and per-packet values appear in the [machine ledger](CONTEXT-TOKENIZATION-01/evidence.json).

| Input and encoding | Packets | Pretty JSON | Compact JSON | Literal text |
| --- | ---: | ---: | ---: | ---: |
| Public packets, cl100k_base | 73 | 746 | 720 | 704 |
| Public packets, o200k_base | 73 | 748 | 723 | 706 |
| Pinned full context, o200k_base | 4 | 549.5 | 494.5 | 500.5 |
| Pinned mandatory context, o200k_base | 4 | 378 | 338 | 342 |
| Pinned incomplete context, o200k_base | 4 | 215 | 190 | 192 |
| Pinned recovered context, o200k_base | 4 | 379 | 339 | 343 |

![Paired public-packet token differences and pinned context token counts](CONTEXT-TOKENIZATION-01/tokens.svg)

The left panel ranks the 73 paired differences independently for each vocabulary. A negative value favors literal text. Its paired savings range from 6 to 85 tokens for cl100k_base and from 7 to 86 for o200k_base, with medians of 17 and 18. For the four small pinned contexts, compact JSON uses fewer tokens than the literal framing. The right panel shows medians and observed ranges, not confidence intervals.

The incomplete views omit the required test fact. The pinned context receipts record refusal when that fact is missing and successful recovery when the admissible data is restored. The smaller incomplete rendering is therefore only a measured candidate payload. The mandatory and recovered views have the same required facts and different scope labels, which sometimes changes token cost even at identical fact coverage. Refusing insufficient input remains separate from minimizing a sufficient input.

The result supports comparing encoders on a fixed, authorized fact roster. Literal text avoids escaped newlines in longer briefs, while its framing overhead can dominate a few short facts. The study measures text before model-specific chat wrappers. It does not measure generated tokens, live latency, repair success, billing cost, prompt caching, or accuracy of task selection. It uses two released token vocabularies and two classes of LLMLang material. Byte-level and token savings cannot be generalized to a different grammar, model prompt or workload without a matching comparison.

## Reproduce

Use CPython 3.12.14, Node.js 24.22.3, npm archives `js-tiktoken` 1.0.21 and `base64-js` 1.5.1, and Matplotlib 3.10.8. The [runner](CONTEXT-TOKENIZATION-01/run.py), [tokenizer bridge](CONTEXT-TOKENIZATION-01/tokenize.cjs) and [chart generator](CONTEXT-TOKENIZATION-01/chart.py) preserve exact source, vocabulary and packet digests. Both Python hash seeds reproduce the ledger and a repeated chart export is byte-identical. The SVG was rendered locally and the Mermaid source was inspected. Hosted rendering was not tested.

~~~sh
fixture=research/language-design/RT-31/CONTEXT-TOKENIZATION-01
work=$(mktemp -d)
mkdir -p "$work/node_modules/js-tiktoken" "$work/node_modules/base64-js" "$work/matplotlib"
curl -fsS https://registry.npmjs.org/js-tiktoken/-/js-tiktoken-1.0.21.tgz -o "$work/js-tiktoken-1.0.21.tgz"
curl -fsS https://registry.npmjs.org/base64-js/-/base64-js-1.5.1.tgz -o "$work/base64-js-1.5.1.tgz"
tar -xzf "$work/js-tiktoken-1.0.21.tgz" --strip-components=1 -C "$work/node_modules/js-tiktoken"
tar -xzf "$work/base64-js-1.5.1.tgz" --strip-components=1 -C "$work/node_modules/base64-js"
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$work" > "$work/evidence.json"
cmp "$fixture/evidence.json" "$work/evidence.json"
MPLCONFIGDIR="$work/matplotlib" python3 -B "$fixture/chart.py" --output "$work/tokens.svg"
cmp "$fixture/tokens.svg" "$work/tokens.svg"
~~~
