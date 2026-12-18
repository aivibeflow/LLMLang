# RT-00 — Bounded checks of the SGLang comparison

**Research item:** RT-00, [PLAN §0.2 claim mapping](../../../PLAN.md#02-establish-research-quality-and-decision-rules); supporting [RT-01 comparison](../../language-design/RT-01/COMPARISON-SGLANG-LLMLANG.md)

**Status:** Completed for the named source claims and finite controls

**Outcome:** The extracted SGLang key-matching code agrees with a finite reference. The illustrative reply schema admits both a correct and an incorrect scalar candidate.

**Decision status:** No SGLang dependency or publication policy adopted

**Baselines:** LLMLang report `9176a0144c43833b77511af6c1c71bdcea6d6797`; LLMLang server `b81c05effde04c2c7acb1028fa1d583f053622a0`; SGLang `40fa10022ceab0c782dd59ce956b70551fbb5c1c`

**Evidence type:** Pinned source comparison and finite executable controls, 2026-12-18

## Question and method

The comparison places SGLang decoding and prompt-prefix reuse before LLMLang edit admission and behavioral verification. This audit asks which source claims are directly supported at the pinned versions, and whether the scalar example and shared-prefix behavior can be checked independently of an inference server. A wrongly classified reply, unmatched prefix count or unsupported capability represented as available would refute the corresponding part of the comparison.

```mermaid
flowchart LR
    P["Request and fixed public contract"] --> C["Reply-format check"]
    C -->|Admitted format| B["Construct a candidate body"]
    B --> V["Compare behavior with the fixed postcondition"]
    I["Token sequence and cache key"] --> K["Find reusable inference prefix"]
    K --> G["Inference work accounting"]
```

The [runner](SGLANG-CLAIM-REPLAY-01/run.py) retrieves seven immutable upstream files and records their source digests and witness lines. It executes the exact upstream `RadixKey` class in isolation for text-only inputs. The harness supplies empty media metadata and an unused request-salt sentinel. A separate tuple-based oracle turns each sequence into raw tokens or overlapping bigrams and counts the matching prefix before rounding to a page boundary. For reply format, a Draft 2020-12 validator reads the schema verbatim from the comparison and the fixture separately evaluates the fixed scalar predicate. Neither route invokes inference or a live LLMLang server.

## Claim record

| Claim | Class and observation | Falsifier, scope and research consequence |
| --- | --- | --- |
| SG-01 capability boundaries | Source observation. The Python API returns a selection expression for choices. The runtime endpoint uses model log probabilities. The OpenAI adapter explicitly refuses this operation for chat models and the grammar manager aborts a structured request when disabled. | A different branch or endpoint would need its own versioned source and execution. Count grammar availability and output format separately from candidate verification. |
| SG-02 branch state | Source observation. The fork path constructs child states, copies the variables mapping and message list, and retains current text. The copies visible here are container-level copies. | This does not establish arbitrary deep cloning or a LLMLang workspace revision. The pinned LLMLang edit checks the expected revision and distinguishes repeat receipt keys from changed requests. |
| SG-03 prefix reuse | Finite executable result. All 11,907 raw-token and 11,907 bigram comparisons agree for tokens from a two-symbol alphabet, lengths 0–5 and page sizes 1, 2 and 4. Different extra key, cache salt and bigram mode are each refused by the direct matching operation. | The test excludes media identities, offsets, eviction execution, throughput and KV retention. The 75% example in the comparison still assumes four requests and full reuse for the last three. A token-prefix hit is not proof evidence for a workspace or its new revision. [RT-14 context identity](../../toolchain-and-collaboration/RT-14/RT-14-CONTEXT-IDENTITY-2026-11-25.md) |
| SG-04 format and semantics | Finite experimental control. Four of eight examples satisfy the schema. The two replies representing 41 fail the scalar equality, and the two representing 42 satisfy it. The validator admits integral JSON forms such as `42.0`; the fixture normalizes them to an integer when applying the predicate. | The host's actual typed-value conversion and structured decoder constrain the accepted wire subset. The pinned server test inspects a rejected 41 implementation and the commit path checks its verification report. This audit tests the schema boundary and the independent equality, while implementation assertions are source evidence. [Pinned scalar test](https://github.com/aivibeflow/LLMLang/blob/b81c05effde04c2c7acb1028fa1d583f053622a0/draft/build/server/tests/mcp_e2e.py#L2352-L2374) |

The [receipt](SGLANG-CLAIM-REPLAY-01/evidence.json) preserves every schema input and result, oracle totals, negative checks and upstream digests. The eight replies are diagnostic controls, not an accuracy sample. The token domain checks prefix counts at small boundaries and distinguishes matching compatibility from overall service cache availability. Valid JSON formatting therefore cannot stand in for an accepted repair, and higher cache reuse supplies no evidence about behavior or task authority.

## Reproduction and limits

Use CPython 3.12.12 on macOS arm64, Git 2.54.0, curl and the pinned validator packages below. The first command requires access to the pinned public GitHub files. The receipt should match with the same interpreter and versions; its hashes make any changed acquisition evident.

```sh
python3 -m pip install jsonschema==4.26.0 attrs==26.1.0 \
  jsonschema-specifications==2025.9.1 referencing==0.37.0 \
  rpds-py==2026.9.1 typing-extensions==4.16.0
study=research/research-management/RT-00/SGLANG-CLAIM-REPLAY-01
out=$(mktemp)
python3 -B "$study/run.py" > "$out"
cmp "$study/evidence.json" "$out"
```

The next authoring comparison needs actual constrained and unconstrained replies across fixed cases, acceptance by the exact workspace verifier, and costs for decoding, retries and verification. Only that setup can measure model-dependent gains. This pass leaves LL-026/LL-027 context identity and the authoring comparison open. Mermaid source was inspected as text.
