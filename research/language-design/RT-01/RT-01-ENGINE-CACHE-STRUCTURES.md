# RT-01 — Prefix accounting in SGLang and vLLM cache structures

[PLAN §4.1](../../../PLAN.md#41-model-assisted-authoring) asks for a matched server comparison. The [transport protocol](RT-01-ENGINE-PREFIX-TRACE.md) rehearses that comparison and leaves generation, runtime telemetry and timing open. This study measures a narrower question. Given the same stored token sequence, query, namespace and block length, which part of the query do the pinned cache implementations expose as reusable? That distinction matters when an LLMLang trial attributes savings to prompt layout. An edit can change the reusable prefix while a cache hit says nothing about which LLMLang source revision the edit targets.

## Method

A cache page is a fixed-length group of token IDs. The harness executes the exact selected upstream SGLang radix-key, radix-tree, eviction and parameter definitions and the vLLM block pool, block-hash chain, full-attention lookup and request-level cache selection. It reads and compiles these definitions from the pinned source files. Names assigned to the omitted runtime pieces supply CPU index rows, a plain-text no-media identity, disabled event and metrics sinks, single-group full-attention metadata, an injectable interned block ID and a deterministic initial ID. The vLLM request-manager adapter forwards to the exact full-attention lookup for the requested group IDs. It bypasses the engine coordinator and reporting path. The fixture clock supplies access order for the SGLang LRU policy. Both sibling leaves are evicted in the lifecycle case, so their relative order is immaterial.

The independent oracle compares the original token sequences until the first difference, requires the same namespace and rounds the resulting length down to the page size. A separate projection for the vLLM request manager caps the shared prefix at one token before the query ends, then rounds it to a block. This is the request manager's explicit logits boundary. A query ending exactly on a fully matched block can therefore lose that entire block from the selected hit length. The cumulative block ID also ensures that a shared suffix after an earlier difference cannot count toward a longer common prefix.

```mermaid
flowchart LR
    A["Stored and query token IDs, namespace, page length"] --> S["SGLang radix tree lookup"]
    A --> V["vLLM full-attention block lookup"]
    A --> M["vLLM request manager caps usable length"]
    M --> V
    A --> O["Independent common-prefix oracle"]
    S --> C["Compare observed reusable tokens"]
    V --> C
    O --> C
```

The diagram shows the same inputs feeding two lower-level lookups and the separately capped vLLM path. The experiment omits the external serving route for all three. Replaying the source slices avoids installing model and GPU dependencies and isolates the cache accounting behavior. A source review alone cannot exercise the state transitions. A matched end-to-end run is still needed to attribute server telemetry and timing.

## Bounded results

There are 63 token sequences of lengths 0–5 over the alphabet {1, 2}. For each page size, the fixture inserts each stored sequence into a fresh cache and queries all 63 sequences under the stored salt and one different salt. The cache is initialized once per stored sequence, so queries can split the radix tree before later lookups. No other sequence is inserted during that grid. The pool and radix lookups agreed with the independent oracle on all 23,814 cases. The vLLM request-manager comparison covers the 23,436 nonempty queries and agrees with the capped oracle throughout. Empty stimuli remain in the lower-level grid.

| Page length (tokens) | Lower-level cases | Nonempty lower-level hits per engine | Nonempty manager hits | Manager hits shorter than lower-level hits |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 7,938 | 1,922 | 1,860 | 258 |
| 2 | 7,938 | 900 | 840 | 108 |
| 4 | 7,938 | 144 | 96 | 48 |
| Total | 23,814 | 2,966 | 2,796 | 414 |

The study counts events within an exhaustive finite grid. There is no timing or sampling interval. For an independent count check, let $A(t)=\sum_{k=t}^{5}2^k$ be the number of words at least $t$ tokens long. At page length $p$, the positive lower-level hit count is $A(p)^2/2^p$. The manager requires one more query token for a first-block hit, giving $A(p)A(p+1)/2^p$. The two observations differ exactly when the same-salt query ends at a positive page boundary with a full prefix match. That yields $\sum_{t\in\{p,2p,\ldots\},t\le5}A(t)$.

The lifecycle scenarios exercised additional state:

| Path | Positive and negative controls |
| --- | --- |
| SGLang, page length 2 | Querying the first page split an existing segment at two tokens. A second branch brought the total to six slots with the prefix shared. Holding the common prefix left both two-token suffixes evictable. Releasing it made its two slots evictable. A subsequent reset restored zero matched tokens. |
| vLLM, block length 2 | Cold state matched zero tokens. The stored four-token query matched four at the pool and two at the manager. An unpopulated second group or requested prompt log probabilities returned zero on its respective lookup route. Reset refused to clear referenced blocks. Protecting the first block and allocating another block evicted the suffix. Reset after release cleared the remaining prefix. |

The fixture uses text-only requests with ordinary token IDs. It leaves real KV buffers, device allocation, adapters, multimodal keys, speculative modes, mixed attention, concurrency, output events and full inference outside its scope. An engine's scheduler can apply further eligibility and residency rules. The lower-level agreement cannot predict which implementation will serve a request faster or whether a warm trace will report a hit. The same warm prefix also cannot establish exact Toolchain implementation identity, as the [scalar profile replay](../RT-31/RT-31-PRODUCTION-SCALAR-PROFILES.md) shows with comment-only changes.

## Claim boundaries

| Claim | Evidence and independent check | Falsifier and remaining scope |
| --- | --- | --- |
| Equal reusable prefixes at the two lower lookup layers | Source-slice observations and an independent token-by-token oracle. A separate calculation checks the case and hit counts. | Any tuple with a different hit length refutes agreement on the grid. Device state and complete engines are outside the fixture. |
| The vLLM request cap changes 414 observations | Exact request-manager method plus the capped oracle and a separate count of queries ending at a fully shared page boundary. | A shortened hit away from that boundary or a different count refutes this projection. Server telemetry was unmeasured. |
| A live comparison should distinguish these layers | Cache-slice lifecycle observations and the [transport protocol](RT-01-ENGINE-PREFIX-TRACE.md). | A matching engine trial could establish a different relationship between the observed scheduler and HTTP layers. No draft change is proposed. |

## Reproduction

Use CPython 3.12.14 with unmodified files from SGLang `40fa10022ceab0c782dd59ce956b70551fbb5c1c` and vLLM `01efc7ef781391e744ed08c3292817a773d654e6` (tag `v0.10.2`). The [receipt](ENGINE-CACHE-STRUCTURES-01/evidence.json) records the eight source paths, full-file SHA-256 digests and definition names. All eight byte sets were compared with the public revision URLs. The two seed runs reproduced both output files byte for byte.

```sh
p=research/language-design/RT-01/ENGINE-CACHE-STRUCTURES-01
PYTHONHASHSEED=37 python3 -B "$p/run.py" \
  --sglang /path/to/sglang --vllm /path/to/vllm \
  --observations /tmp/engine-cache-observations.json.gz > /tmp/engine-cache-evidence.json
cmp /tmp/engine-cache-evidence.json "$p/evidence.json"
cmp /tmp/engine-cache-observations.json.gz "$p/observations.json.gz"
```

Repeat with seed 91 for the second checked run. The compressed [observation grid](ENGINE-CACHE-STRUCTURES-01/observations.json.gz) contains one array per case ordered by page size, stored sequence, query sequence, and query salt. The final three fields are the SGLang hit length, vLLM full-attention hit length, and vLLM manager hit length. The last field is null for an empty query. The receipt also records the named lifecycle checks. The table conveys the finite counts directly. The Mermaid diagram was checked against the harness and was not rendered on GitHub. [SGLang radix cache source](https://github.com/sgl-project/sglang/blob/40fa10022ceab0c782dd59ce956b70551fbb5c1c/python/sglang/srt/mem_cache/radix_cache.py) · [vLLM request manager source](https://github.com/vllm-project/vllm/blob/01efc7ef781391e744ed08c3292817a773d654e6/vllm/v1/core/kv_cache_manager.py)
