# RT-01 — Outlines constraints from typed and handwritten scalar edits

PLAN §4.1 asks whether Outlines constraints derived from a typed model accept the same proposed edits as a handwritten schema. This study uses the same closed three-field scalar edit and the exact reply corpus from the [XGrammar replay](RT-01-XGRAMMAR-SCALAR-REPLAY.md). The revision and operation fields have finite allowed values. The body is a JSON string. The claim in scope is agreement on complete replies under a fixed ASCII byte vocabulary and a separate end-of-sequence token. Model inference and generation quality remain outside the experiment.

The typed route uses an Outlines `JsonSchema` constructed from a strict Pydantic model with extra fields forbidden. The other route constructs `JsonSchema` from the existing handwritten schema. Outlines Core translates each to a regular expression and compiles it against the same token vocabulary. A reply passes when all bytes have valid transitions and the end token is available at the final state. The reference reader compares decoded keys and values and refuses duplicate keys. The standalone Pydantic JSON parser is a separate comparison and does not consult the generated grammar.

```mermaid
flowchart LR
    M["Typed Pydantic edit model"] --> S["Outlines schema and token index"]
    H["Handwritten edit schema"] --> T["Outlines schema and token index"]
    C["Same fixed reply corpus"] --> S
    C --> T
    C --> O["Independent decoded-field and duplicate-key reader"]
    S --> A["Compare dispositions"]
    T --> A
    O --> A
    A --> V["Send three admitted examples to the Toolchain"]
```

The top branches share one constraint engine and vocabulary. The independent reader specifies the external JSON contract. The Toolchain checks the admitted reply's revision and behavior separately.

## Observed results

Both Outlines routes return identical decisions on all 350 labeled cases, representing 346 distinct strings. They each admit 48 of the 100 cases accepted by the independent reader and refuse all 250 cases it refuses. Missing fields, extra fields, wrong field types and unsupported enum choices are refused.

| Cases by family | Reader-valid | Either Outlines route admits | Archived XGrammar admits |
| --- | ---: | ---: | ---: |
| Order and whitespace | 48 | 4 | 8 |
| Equivalent escapes | 6 | 1 | 3 |
| Suffix controls | 3 | 0 | 0 |
| Single-character edits | 43 | 43 | 43 |
| Prefix and schema controls | 0 | 0 | 0 |

The fixed property order passes in compact JSON. Indented replies fail under Outlines' default whitespace rule. Escapes in an enum or key and trailing whitespace after the closing brace can also cause refusal. The standalone Pydantic parser admits all 100 reader-valid replies and one reader-invalid reply that repeats the `op` key with the same value. A standalone parser would therefore need a duplicate-key check if this reader contract applies. For constrained generation, a client can publish a canonical reply format with the tested order and compact spellings. Readers that accept arbitrary valid JSON still need their own contract checks.

Both Outlines routes admit the canonical current revision and correct body, the body returning 41, and the stale revision. Through the Toolchain, the first publishes, the second fails with `VerificationFailed`, and the third fails with `StaleRevision` before changing the workspace. The semantic contract is always `result == 42`. A typed generation constraint can close the transport shape while leaving revision and behavior to the independent authoring gates.

## Reproduction and limits

Use CPython 3.12.14, Outlines 1.3.3, Outlines Core 0.2.14, Pydantic 2.12.5 and Pydantic Core 2.41.5. The Outlines wheel SHA-256 is `0e185dd5a0cfeb62e0268018972d3c22bb9b7d43db3dc1f39f3b754175a82c54`. The Linux x86-64 Outlines Core wheel SHA-256 is `3bb2060c240c4507f334965a8948dbeeb22007560d797f6debd92346c0b620cb`. The [comparison ledger](OUTLINES-SCALAR-REPLAY-01/evidence.json) records schema and regex identities and every reply. The [Toolchain result](OUTLINES-SCALAR-REPLAY-01/server.json) identifies the exact executable, source baseline and scripts. Build with the locked server environment used by the [guarded call replay](../../semantic-representation/RT-06/RT-06-SERVER-CALL-REPLAY.md).

```sh
fixture=research/language-design/RT-01/OUTLINES-SCALAR-REPLAY-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" > outlines.json
cmp "$fixture/evidence.json" outlines.json
python3 -B "$fixture/verify_scalar.py" "$LLMLANG_SERVER" outlines.json > server.json
cmp "$fixture/server.json" server.json
```

Hash seeds 1 and 37 reproduce the same parser ledger. No timings were measured. The Mermaid flow was inspected against the runner, and GitHub rendering remains unverified. This comparison covers one scalar envelope and its finite corpus. Real tokenizers, complex schemas, model behavior and held-out authoring tasks remain separate questions.
