# RT-01 SGLang handoff of a revision-specific response schema

[PLAN §4.1](../../../PLAN.md#41-model-assisted-authoring) asks what structured generation contributes to verified LLMLang editing. The [SGLang frontend replay](RT-01-SGLANG-FRONTEND-REPLAY.md) sends a shared schema that admits two abstract revision labels, `r0` and `r1`. The [XGrammar replay](RT-01-XGRAMMAR-SCALAR-REPLAY.md) shows that a shape-valid reply can still be stale or violate a contract. This follow-up tests a different interface. The host derives a singleton integer constraint from the revision in its request scope and gives it to the existing frontend as the response schema. The question is whether the frontend preserves that exact constraint, which spellings it denotes in JSON Schema, and which checks still belong at edit application.

## Exact handoff and independent checks

The runner verifies four SGLang implementation file digests against the prior frontend receipt and uses the same pinned DSL and `RuntimeEndpoint`. It materializes three numeric variants of the existing scalar schema: a two-revision enum `[0,1]`, an issued singleton `[1]`, and a refreshed singleton `[2]`. The numbers are fixed example scope values. The in-process hook captures the actual request object immediately before SGLang would call its HTTP transport. It returns a fixed acknowledgement unrelated to edit generation. No socket, HTTP request or model endpoint is used. The observed outgoing `sampling_params.json_schema` exactly matches each input string, including the singleton values. The pinned frontend also carries the expected prompt, 128-token budget and zero temperature.

The independent JSON Schema validator consumes the schema from each captured request rather than the construction input. A separate strict JSON reader checks the same field names, exact integer value and host integer type as the proposed revision adapter. Eight fixed public payloads cross the three schema choices. The experiment applies no candidate to a fresh Toolchain. It verifies that the locally available server executable has the same digest as the [prior native controls](XGRAMMAR-SCALAR-REPLAY-01/server.json), then reads those controls as archived findings.

```mermaid
flowchart LR
    Scope["Revision in the host-issued scope"] --> Schema["Singleton integer enum"]
    Schema --> DSL["Pinned SGLang serializes the request"]
    DSL --> Tap["Capture exact schema just before HTTP"]
    Tap --> JSON["Independent JSON Schema validator"]
    Reply["Fixed reply bytes"] --> JSON
    Reply --> Strict["Strict host revision reader"]
    Strict --> Apply["Compare live revision at application"]
    Apply --> Judge["Verify the fixed contract before publication"]
```

The fixture executes the upper path through the capture and both independent shape checks. The application and publication boxes describe the separate native checks. Their three archived outcomes show acceptance for a current, correct edit, `StaleRevision` for a stale edit and `VerificationFailed` for an edit returning the wrong value.

## Observed distinctions

| Fixed candidate | Two-revision schema `[0,1]` | Issued schema `[1]` | Refreshed schema `[2]` |
| --- | --- | --- | --- |
| Integer 0 and correct body | Both accept | Both refuse | Both refuse |
| Integer 1 and correct body | Both accept | Both accept | Both refuse |
| Decimal spelling `1.0` or exponent spelling `1e0` | Schema accepts, strict reader refuses | Schema accepts, strict reader refuses | Both refuse |
| Integer 1 and wrong body | Both accept | Both accept | Both refuse |
| String `"1"` or Boolean `true` | Both refuse | Both refuse | Both refuse |
| Integer 2 and correct body | Both refuse | Both refuse | Both accept |

The data distinguish revision identity from spelling. JSON Schema treats a numeric value with an integral mathematical value as an integer. The strict host reader admits only the decoded integer type to avoid implicit conversions when constructing the actual Toolchain request. An engine's token-constrained grammar could further restrict spellings. This replay does not establish its lexical behavior.

The fixed late-change control issues schema `[1]` and then considers a revision-2 scope. The unchanged reply containing integer 1 still satisfies its original schema and fails the refreshed constraint. This is a scope counterexample, not a measured concurrency experiment. Keep the workspace ID and issued revision in trusted runner state, pass the exact expected revision on the edit call and let the Toolchain compare to its current state. A correctly narrowed grammar can prevent revisions that were stale at issuance from being proposed, once the actual decoder is known to enforce the constraint. The accepted wrong-body shape shows why a separately checked postcondition remains necessary.

## Reproduction and remaining work

Prepare the SGLang frontend and dependencies described in the [previous study](RT-01-SGLANG-FRONTEND-REPLAY.md#reproduction-and-limits) and the prepared `jsonschema` 4.26.0 environment. Use CPython 3.12.14 and the exact recorded Toolchain executable. The [checker](SGLANG-REVISION-HANDOFF-01/check.py) reads source at `e0e1dfb32d147ccb9d9ada361a08d8c8d3f6783c`. The [receipt](SGLANG-REVISION-HANDOFF-01/evidence.json) retains the complete captured request objects, all 24 row/constraint comparisons, exact digests and the three separate archived native controls.

The prepared XGrammar 0.2.9 package could not import because its prepared Torch tree lacked `libtorch_global_deps.so`. No dependency was reinstalled, and XGrammar was not run in this study. Remaining work includes real lexical enforcement by the selected decoder, authenticated evaluator evidence, paired inference on a permitted model and measurements at the actual attempt and resource budgets. The diagram was reviewed against the scripts and receipts. Hosted rendering and empirical timing were outside this replay.

```sh
study=research/language-design/RT-01/SGLANG-REVISION-HANDOFF-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONPATH="$SGLANG_SOURCE/python:$SGLANG_FRONTEND_DEPS:$SGLANG_RUNTIME_DEPS:$JSONSCHEMA_DEPS" \
    PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LLMLANG_SERVER" > "$out/handoff-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/handoff-$seed.json" || exit 1
done
```
