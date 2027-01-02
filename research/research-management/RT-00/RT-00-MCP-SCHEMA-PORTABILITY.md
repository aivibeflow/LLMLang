# RT-00 — Validation of the pinned MCP schema in two independent engines

The [external snapshot audit](RT-00-D-EXTERNAL-SNAPSHOT-PROVENANCE-AUDIT-2026-11-20.md) verifies the copied MCP schema against its upstream Git object and resolves its local references. This follow-up checks the whole bundle against the JSON Schema 2020-12 meta-schema in two implementations. It also tests which claims that check supports when LLMLang references the snapshot for a specific request type. This supplies scoped snapshot and claim evidence for [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) and [§0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules).

## Method

The input is the copied [MCP 2026-07-28 schema](../../references/snapshots/MCP/schema.json) at LLMLang revision `5f7ef3d21980dfb9c47a2cba564f93ec94df066f`. Its upstream revision is `modelcontextprotocol/modelcontextprotocol` commit `5f5440bb26a62e2cf3440b92da5a667efa03b267`. A JSON Schema meta-schema checks whether a schema document uses its keywords and values in well-formed ways. The 155 definitions in the snapshot describe individual structures. To check an operation request, the runner starts at the operation's named definition and resolves references in the same bundle.

```mermaid
flowchart LR
    S["Exact published MCP snapshot"] --> M["Meta-schema validation in two engines"]
    S --> N["Select the generic envelope or a named definition"]
    N --> V["Validate crafted instances with optional URI checking"]
    L["Older Toolchain session negotiated at its own version"] --> R["Observe its ordinary tools/list request"]
    V --> C["Compare only matching scopes"]
    R --> C
```

The two engines are Python jsonschema and Node Ajv. The fixture covers ordinary tool listing and calls, JSON-RPC envelopes, the root schema and resource metadata. Each of 15 inputs is checked both with default structural `format` handling and with the URI assertion enabled. Two schema mutants distinguish malformed keyword syntax from a valid but weakened operation definition. A separate read-only `tools/list` request checks the ordinary Toolchain profile. The flow separates snapshot checks from that version-specific runtime observation.

## Findings

| Check | Result in both validators |
| --- | --- |
| Complete copied schema and 155 definitions | Pass the declared draft meta-schema. |
| Replace one `type` value with `record` | Fails meta-schema validation. |
| Remove `name` from required tool-call parameters | Schema still passes. The named request now admits a case the original refuses. |
| Check a legacy list request against `JSONRPCMessage` and `ListToolsRequest` | The envelope accepts it, while the named list request requires per-request `_meta`. |
| Check a call with no tool name | The generic envelope accepts it, while `CallToolRequest` refuses it. |
| Check a resource URI containing spaces and no scheme | Default validation accepts the string. Explicit URI assertion refuses it. |

All 60 instance dispositions match the fixture expectations across two engines and two configurations. Six additional meta-schema dispositions and the weakened-name control agree. The operational check negotiates `2025-11-25` with the pinned LLMLang Toolchain and receives ten tools from an ordinary `tools/list` call with empty parameters. The newer snapshot rejects that same parameter shape for its named list request. This is direct evidence that the reference snapshot and the shipped Toolchain handshake apply at different revisions. Running the two instances under matching versions would be required for a conformance claim.

Selecting a definition matters. The bundle's root carries a definition catalog without root-level request constraints, and the generic envelope checks fewer requirements than a method-specific definition. A successful meta-schema validation cannot establish that `name` is still required after a change. These checks cover the exact pinned bundle and the fifteen examples for structural and URI behavior. Transport rules, complete method conformance and how the protocol interprets a reported capability remain outside this comparison. The snapshot bytes and the project's MCP versions are preserved.

## Reproduction

Use CPython 3.12.14 with jsonschema 4.26.0, jsonschema-specifications 2025.9.1 and rfc3986-validator 0.1.1, Node 24.22.3 with npm 11.19.1, and the locked Toolchain at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. Install the optional Python URI checker before running the comparison. The exact Node package resolution is in [the lockfile](MCP-SCHEMA-PORTABILITY-01/package-lock.json). The [Python runner](MCP-SCHEMA-PORTABILITY-01/check.py), [Ajv runner](MCP-SCHEMA-PORTABILITY-01/check.mjs), and [receipt](MCP-SCHEMA-PORTABILITY-01/evidence.json) preserve the values, expectations, versions and snapshot digests. Python hash seeds 37 and 91 and a fresh Node dependency installation reproduce the same receipt. The diagram was checked against the runner. Hosted rendering was not exercised.

```sh
fixture=research/research-management/RT-00/MCP-SCHEMA-PORTABILITY-01
out=$(mktemp -d)
cp "$fixture/package.json" "$fixture/package-lock.json" "$out/"
npm ci --prefix "$out" --cache "$out/cache" --ignore-scripts --no-audit --no-fund
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" "$LLMLANG_SERVER" "$out" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
```
