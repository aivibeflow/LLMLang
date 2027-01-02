# RT-01 — Generated BAML and strict scalar reply clients

PLAN §4.1 asks how a generated typed client changes acceptance of proposed edits. The experiment generates a BAML Python client from a three-field scalar edit and compares it with a strict Python JSON client. Both call the same loopback HTTP fixture and receive separate copies of the same reply. The fixture uses an OpenAI-compatible response envelope and fixed cases. It separates provider failures, reply parsing and Toolchain acceptance without making model calls.

```mermaid
flowchart LR
    P["Loopback provider with pinned reply cases"] --> B["Generated BAML client"]
    P --> J["Strict JSON client"]
    B --> O["Compare normalized fields and failures"]
    J --> O
    O --> W["Submit exact agreed controls to Toolchain"]
    W --> V["Check revision and result contract"]
```

The strict route checks decoded keys, exact field set and enum values, string type and absence of duplicates. BAML produces a typed edit through its own parser. Normalization maps the generated enum members back to their declared wire spelling and preserves the resulting body. The Toolchain receives only the three selected controls on which the two clients agree.

| Fixture family | Cases | Strict client parses | BAML client parses |
| --- | ---: | ---: | ---: |
| Correct, wrong and stale, plus lawful JSON spelling variants | 6 | 6 | 6 |
| Code fence, surrounding text, single quotes and trailing comma | 4 | 0 | 4 |
| Truncated reply and empty reply | 2 | 0 | 1 |
| Extra key, two duplicate-key controls and two concatenated objects | 4 | 0 | 4 |
| Missing fields, unknown enum, number and null body controls | 6 | 0 | 1 |
| Provider HTTP 400 | 1 | 0 | 0 |

Each route makes 23 requests. Typed BAML parsing agrees with the strict reader on all six strict-valid replies. It admits ten additional replies. It drops an unknown field, keeps the first value when two revisions conflict, selects the first object when two are present, coerces a numeric body to a string, and returns a partial body from the truncated reply. These are observed normalizations in this client and schema. They can help recover formatting variation, while duplicate or incomplete revisions and bodies need strict admission when the proposed edit has authorization or verification consequences. Preserve the original reply when evaluating or explaining such changes.

Both clients distinguish the HTTP 400 from reply parsing failures. Of the three shared parse-success controls, the current revision returning 42 publishes, the current revision returning 41 fails with `VerificationFailed`, and the stale revision fails with `StaleRevision`. The report measures typed parsing under deterministic transport, plus the independent revision and behavior gates. Live model behavior, retry cost, streaming completion and larger edit schemas remain unmeasured.

## Reproduction

Use CPython 3.12.14, BAML 0.226.3, Pydantic 2.12.5 and Pydantic Core 2.41.5. The Linux x86-64 BAML wheel SHA-256 is `0816aaf63979384af4397a71c8c20697453aed855fcedec18f41987239380af7`. Use the locked Toolchain build and proof tools from the [guarded call replay](../../semantic-representation/RT-06/RT-06-SERVER-CALL-REPLAY.md). The [runner](BAML-SCALAR-REPLAY-01/run.py) invokes the shipped generator in a fresh directory with [the BAML source](BAML-SCALAR-REPLAY-01/baml_src/main.baml). The [ledger](BAML-SCALAR-REPLAY-01/evidence.json) pins the generated sources, executable and exact dispositions. The artificial token counts in the transport stub are envelope fields that receive no measurement interpretation.

```sh
fixture=research/language-design/RT-01/BAML-SCALAR-REPLAY-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > baml-scalar.json
cmp "$fixture/evidence.json" baml-scalar.json
```

Two Python hash seeds yield byte-identical ledgers. The Mermaid flow was inspected against the runner. GitHub rendering remains unverified.
