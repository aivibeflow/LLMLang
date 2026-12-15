# SGLang and LLMLang

**RT-01 · Related projects · Source review**

**Scope** — [SGLang at 40fa1002](https://github.com/sgl-project/sglang/commit/40fa10022ceab0c782dd59ce956b70551fbb5c1c) and [LLMLang at b81c05ef](https://github.com/aivibeflow/LLMLang/commit/b81c05effde04c2c7acb1028fa1d583f053622a0). The comparison covers authoring a scalar function through the Toolchain. Integration and performance remain untested.

**Where could SGLang help?** An agent could use SGLang to generate several candidate bodies from the same task and restrict the format of each reply. LLMLang could then check each candidate against a fixed contract. This is worth testing at the agent boundary because the two systems give the model different jobs. In SGLang a developer programs calls to a model. In [LLMLang](LLMLang-CONCEPT.md) the model is a developer proposing edits to a program.

## What each system controls

| Question | SGLang | LLMLang | Consequence for an agent |
| --- | --- | --- | --- |
| What does the program describe? | The Python domain-specific language (DSL) describes prompts, named generations and choices. The inference server can also serve independent clients. | A typed Semantic Program Graph (SPG) records functions, contracts, interfaces and bindings. The Toolchain exposes operations through the Model Context Protocol (MCP). | A generation produces a proposed edit. Its name in the DSL has no standing as a graph identity. |
| What can a constraint enforce? | A supported grammar restricts the output during decoding. The Python runtime endpoint can also score a finite set of alternatives using model log probabilities. | The server validates graph edits, then checks behavioral obligations on a specific workspace revision. | Use a grammar for the reply format and an independent checker for the meaning of the selected body. |
| What branches? | `fork` copies the current text, messages and variable bindings into child execution states. | A Change Set addresses a workspace and an expected revision. Applying an edit advances that revision. | Compare candidates on isolated copies of the same baseline. A prompt branch does not reserve a workspace revision. |
| What can be reused? | RadixAttention can reuse attention keys and values (KV cache) for an available matching token prefix. | The server can reuse supported proofs when proof inputs and tool fingerprints still match. | Measure saved prompt processing separately from proof reuse. Neither count measures accepted repairs. |

In the [Python API][api], `gen("body")` names a generated result. Supplying `choices` switches to a selection expression. The [runtime endpoint][select] scores choices, while the [OpenAI client adapter][client] rejects `select` for chat models at this revision. A separate path lets clients request [structured output from the SGLang server][structured]. A client should check which operation its endpoint supports and report a [disabled grammar backend][grammar] as an unavailable capability.

The [interpreter][fork] defines the branch operation. The [RadixAttention paper][paper] explains prefix sharing. The [cache lookup][cache] matches token IDs in a compatible key namespace, rounds down to page boundaries when applicable and can return zero. Entries can also be [evicted][eviction].

For illustration, four requests with a 50,000-token shared document would process 200,000 document tokens without reuse. If the first request populates the entire prefix and the other three reuse it in full, only 50,000 document tokens need initial processing. The 75% saving applies to that portion of the input under these assumptions. It says nothing about output generation time or end-to-end speed.

## A valid reply that fails verification

Take the [scalar workspace example][example] and keep the signature `() -> I64` and postcondition `result == 42` fixed. Let the agent generate only the return value. The following **illustrative** JSON Schema makes the difference between selecting a value and checking a contract explicit.

```json
{"type":"object","properties":{"value":{"type":"integer","enum":[41,42]}},"required":["value"],"additionalProperties":false}
```

Both `{"value":41}` and `{"value":42}` satisfy the schema. A host adapter can substitute the selected integer in the example's `canonical_body` while keeping the contract and binding outside the model's control. For `41`, the postcondition reduces to the false proposition `41 == 42`. Restricting the schema to `42` would encode the solution in this fixture and defeat the comparison.

```mermaid
flowchart TD
    T["Fixed task and workspace baseline"] --> G["SGLang generates a candidate value"]
    G --> J{"Complete reply matches schema?"}
    J -->|No| F["Record a format failure"]
    J -->|Yes| A["Host fills the body and submits a fresh Change Set"]
    A -->|Stale revision| S["Refresh the baseline and reassess the edit"]
    A -->|Applied| V["Verify the returned workspace revision"]
    V -->|Returns 41| R["Reject the failed postcondition"]
    V -->|Returns 42| C["Eligible for publication checks"]
```

This proposed workflow shows selected outcomes for the scalar example. The host supplies the workspace, revision and retry key. The server checks the revision again at publication. The diagram assumes a working verifier and omits unrelated errors.

The [regression fixture][fixture] uses the equivalent structured return expression in a helper. Its [assertions][rejected] distinguish an applied edit from a rejected verification report. The [publication path][commit] checks the report before publishing. A second [regression case][stale] distinguishes a new edit on a stale revision (`StaleRevision`) from changing a previously submitted request under its old key (`Conflict`). An identical retry with the original key returns the stored receipt because [receipt lookup precedes the revision check][apply]. Use a fresh idempotency key for each different edit in the same workspace.

## Implications for LLMLang

**Keep the inference cache separate from authoring context.** In the [RT-14 identity study](../../toolchain-and-collaboration/RT-14/RT-14-CONTEXT-IDENTITY-2026-11-25.md), a snapshot change can leave rendered bytes identical. The Knowledge Context ([LL-026](../../../PLAN.md#knowledge-context--ll-026)) records which facts and provenance support the task. The Task Context ([LL-027](../../../PLAN.md#task-context--ll-027)) describes scope and obligations. A prefix hit establishes neither the currency of those facts nor permission to reuse them. [DEP-078](../../research-management/RESEARCH-DEPENDENCY-MAP.md#11-ai-authoring-context-models-rt-14) tracks the underlying identity dependency.

**Compare three options.** The baseline agent generates an unconstrained reply and validates it locally. This works across providers but can spend attempts on malformed replies. A schema-constrained request adds backend compatibility and grammar compilation costs. A Python DSL controller can additionally branch and score candidates, at the cost of more model work and coordination across revisions. Test the schema first, then vary branching separately. Keep the existing transport-neutral [Toolchain API](../../../draft/adr/015-toolchain-server-semantic-api.md) and [JSON interchange](../../../draft/adr/017-mcp-agent-object-format.md) fixed. Introducing model calls into executable LLMLang programs would raise separate questions about effects, failure and reproducibility beyond the [shared semantics of syntax dialects](../../../draft/adr/022-syntax-dialects-and-shared-semantics.md).

**Evidence and open test.** Separate agents traced the SGLang operations and the LLMLang acceptance checks. A second reading of the same pinned sources agreed on the distinction between reply shape, workspace admission and verification. The JSON counterexample is checkable by inspection. The tests cited here are source evidence only. No server, model or GPU benchmark was run for this review.

Would constraints reduce cost per independently accepted edit on held-out variants of the [RT-31 authoring tasks](../RT-31/RT-31-AUTHORING-CORPUS-AND-PROTOCOL-2026-11-25.md)? Follow the [comparison plan](../../../PLAN.md#41-model-assisted-authoring) and retain the baseline if format gains disappear after retries, verification and serving costs, or if valid edits become inexpressible. This review establishes no ranking and adopts no dependency or language feature.

[api]: https://github.com/sgl-project/sglang/blob/40fa10022ceab0c782dd59ce956b70551fbb5c1c/python/sglang/lang/api.py#L75-L139
[select]: https://github.com/sgl-project/sglang/blob/40fa10022ceab0c782dd59ce956b70551fbb5c1c/python/sglang/lang/backend/runtime_endpoint.py#L249-L316
[client]: https://github.com/sgl-project/sglang/blob/40fa10022ceab0c782dd59ce956b70551fbb5c1c/python/sglang/lang/backend/openai.py#L312-L324
[structured]: https://github.com/sgl-project/sglang/blob/40fa10022ceab0c782dd59ce956b70551fbb5c1c/docs/docs/advanced_features/structured_outputs.mdx#L6-L20
[grammar]: https://github.com/sgl-project/sglang/blob/40fa10022ceab0c782dd59ce956b70551fbb5c1c/python/sglang/srt/constrained/grammar_manager.py#L236-L283
[fork]: https://github.com/sgl-project/sglang/blob/40fa10022ceab0c782dd59ce956b70551fbb5c1c/python/sglang/lang/interpreter.py#L367-L395
[paper]: https://arxiv.org/abs/2312.07104
[cache]: https://github.com/sgl-project/sglang/blob/40fa10022ceab0c782dd59ce956b70551fbb5c1c/python/sglang/srt/mem_cache/radix_cache.py#L450-L503
[eviction]: https://github.com/sgl-project/sglang/blob/40fa10022ceab0c782dd59ce956b70551fbb5c1c/python/sglang/srt/mem_cache/radix_cache.py#L642-L670
[example]: https://github.com/aivibeflow/LLMLang/blob/b81c05effde04c2c7acb1028fa1d583f053622a0/draft/docs/server.md#L379-L445
[fixture]: https://github.com/aivibeflow/LLMLang/blob/b81c05effde04c2c7acb1028fa1d583f053622a0/draft/build/server/tests/mcp_e2e.py#L186-L229
[rejected]: https://github.com/aivibeflow/LLMLang/blob/b81c05effde04c2c7acb1028fa1d583f053622a0/draft/build/server/tests/mcp_e2e.py#L2352-L2374
[commit]: https://github.com/aivibeflow/LLMLang/blob/b81c05effde04c2c7acb1028fa1d583f053622a0/draft/src/server/lib.rs#L2389-L2449
[stale]: https://github.com/aivibeflow/LLMLang/blob/b81c05effde04c2c7acb1028fa1d583f053622a0/draft/build/server/tests/mcp_e2e.py#L287-L293
[apply]: https://github.com/aivibeflow/LLMLang/blob/b81c05effde04c2c7acb1028fa1d583f053622a0/draft/src/server/lib.rs#L501-L549
