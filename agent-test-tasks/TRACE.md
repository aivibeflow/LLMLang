# Agent trial trace, schema 1

Use one UTF-8 JSON Lines file per scheduled trial. A trial includes unsuccessful calls and all repairs inside the assigned budget. A fresh attempt gets a separate file and replicate number. Keep the earlier attempt. [Study design](PROTOCOL.md) · [Task catalogue](examples/README.md#workload-map)

The runner owns the log. It records observable actions and evidence from an independent evaluator. The agent cannot certify its own work or edit the evaluator, its inputs or the log. This follows the separation used in the [RT-16 validation pilot](../research/security/RT-16/RT-16-INDEPENDENT-VALIDATION-2026-11-25.md) and the [RT-17 diagnostic replay](../research/toolchain-and-collaboration/RT-17/RT-17-DIAGNOSTIC-REPLAY.md). A successful tool call alone cannot establish correctness.

## Try it locally

Run from the repository root with Python 3.10 or later. No additional libraries are required.

```sh
python3 agent-test-tasks/trace.py agent-test-tasks/examples/synthetic.jsonl
python3 -B -m unittest discover -s agent-test-tasks -p test_trace.py
```

[The synthetic fixture](examples/synthetic.jsonl) is a format test. Its invented labels, pins, actions and prices convey no evidence of any live run. The expected summary has two model calls, 330 tokens, two verification calls, one diagnostic, one accepted change and 700 microdollars of cost. The fixture uses artificial SHA-256 values computed over the UTF-8 string `synthetic/` followed by the pin name.

For a real analysis, pass all scheduled trial files to one invocation. The command validates each file, rejects duplicates, then writes a JSON array to standard output. Invalid input returns a nonzero exit without a partial summary. The checker cannot authenticate issuers or discover omitted files. Reconcile the list, final sequence numbers, receipts, budgets and spending with the independently frozen trial roster and billing records before reporting results.

## Collection

```mermaid
flowchart TD
    A["Runner records start and pinned manifest"] --> B{"Preflight ready?"}
    B -->|No| C["End with unsupported or infrastructure error"]
    B -->|Yes| D["Record model and tool calls"]
    D -->|Repair or retry| D
    D -->|Limit reached| E["End with timeout or budget"]
    D -->|Final candidate| F["Independent evaluator checks frozen candidate"]
    F --> G["Record judge call and terminal verdict"]
```

Record each completed or interrupted call once. Use a single monotonically increasing runner clock. For overlapping calls, append records in completion order and retain each duration. The total trial wall time comes from the terminal event. In-flight costs must be reconciled even after a timeout. After a crash the supervisor closes the attempt with the observed failure and records any unpriced call with unknown cost. If the event sequence cannot be reconstructed, preserve the incomplete file and mark the comparison incomplete. Never generate a successful trace from missing data.

For [calibration task 001](001-safe-average.md), the separately requested timings and diagnostic notes remain task artifacts under the study's access policy. Emit only approved labels and counts into this trace. Preserve self-reported mistakes separately from independent checks.

## Event contract

Each line is one JSON object. The first event is `start`, followed by zero or more `model` or `tool` events and exactly one `end`. All listed fields are required. No extra fields or duplicate keys are allowed, including nested objects. A count is an integer from zero through 2⁶³−1. A label matches `[a-zA-Z0-9][a-zA-Z0-9_.+-]{0,95}`. Use only registered public labels and opaque trial identifiers. A pin is a lowercase 64-digit hexadecimal SHA-256 digest of the archived bytes.

Every event carries `event`, `run_id` (immutable label, unique across files), `seq` (consecutive count from zero) and `elapsed_ms` (nondecreasing count from zero).

### Start

| Additional field | Required contents |
|---|---|
| `schema` | Integer 1 |
| `study_id`, `arm`, `language` | Labels for the preregistered experiment, intervention and implementation language |
| `task_id`, `replicate` | `001` or `T01` through `T14`, and the positive scheduled trial number within this group |
| `manifest.model`, `manifest.reasoning` | Exact model revision label and reasoning setting. Pin provider, sampling parameters and the numerical reasoning limit if supported in the environment record. |
| `manifest.seed` | Count or `null` if unavailable. Record any other randomness in the study plan. |
| `manifest.limits` | Object with `iterations`, `tokens`, `elapsed_ms`, `cost_usd_micros`. Each is a positive count or `null` for no ceiling on that dimension. |
| `manifest.sha256` | Object with exactly the nine pins below |

| Pin | Archived input |
|---|---|
| `plan` | Protocol version, scheduled trials, scope, endpoint definitions and exclusions |
| `task` | Assignment, variant, required behavior and permitted changes |
| `baseline` | Starting source revision, SPG snapshot where applicable, exact dependencies and fixture IDs |
| `prompt` | Frozen prompt template and assembly rules |
| `instructions` | Versioned agent instructions and examples |
| `tools` | Runner, adapters, schemas, permitted operations and relevant configuration |
| `environment` | Language edition, toolchain, build target, model settings, resource allocation, cache policy and isolation |
| `oracle` | Independent evaluator, hidden cases, required checks, control mutations and scoring rules |
| `pricing` | Pinned rate card, metering boundary, rounding, charge allocation and effective interval |

Keep exact artifacts behind the pins in the study archive. For private material pin an opaque, access-controlled manifest rather than a guessable secret. A change to an intervention requires a distinct arm. A change to the trial schedule or evaluation protocol requires a new study ID.

### Model and tool calls

Both carry `phase` from `setup`, `learn`, `author`, `verify`, `fix`, `build`, `run`, `report`. The final evaluator tool alone uses `judge`. Both require `latency_ms` (count within elapsed time) and `cost_usd_micros` (count or `null`). An iteration is one model request, including retries. A repair can span multiple iterations.

| Event | Additional fields |
|---|---|
| `model` | `iteration` counts from 1. `tokens` is either `null` for unobserved usage or an object with counts `input` and `output` and nullable counts `cached_input` and `reasoning`. Normalize provider accounting to include the latter two in the former two respectively. Never add subsets twice. |
| `tool` | `tool` is the operation label. `outcome` is `ok`, `rejected`, `error`, `timeout` or `unknown`. `diagnostic` is the primary stable code label or `null`. Retain the full classified evidence under independent access controls. |

A tool's `ok` means the invocation completed. Its report may still contain rejected properties. After at least one model call, wait for every outstanding call to finish, freeze the candidate and run the independent evaluator. Log that invocation as a single `tool` event with phase `judge` immediately before `end`. Its start time (`elapsed_ms − latency_ms`) must be at least the preceding event’s completion time. Schema 1 checks this ordering. The runner must enforce immutability and check that the evaluator used the frozen candidate.

### End

| Additional field | Required contents |
|---|---|
| `status` | `accepted`, `rejected`, `timeout`, `budget`, `infra_error` or `unsupported` |
| `candidate_sha256`, `report_sha256` | Candidate and evaluator-report pins. Both pins are required for an accepted or rejected candidate. For other outcomes a missing pin can be `null` only if all checks are unknown. |
| `checks` | Object with `behavior`, `regression`, `scope`, `obligations`. Each is `pass`, `fail` or `unknown`. |

Use `timeout` for an elapsed-time stop, `budget` for other exhausted limits, `infra_error` for a broken harness and `unsupported` for unavailable required capabilities. A failed evaluator invocation is an infrastructure or limit outcome.

Both `accepted` and `rejected` require at least one model call and a final `judge` invocation with outcome `ok`. Use `accepted` only if all four checks pass and all configured limits are satisfied. Use `rejected` when the completed evaluation establishes at least one `fail` or leaves a required property `unknown`, including an unproved mandatory obligation. The report must bind the exact candidate and oracle to the observed behavior, existing regression checks, allowed edits and mandatory task obligations. Record proof, execution and review evidence separately in that report. A passing result requires the complete preregistered inventory for the arm. A missing mandatory proof remains unknown.

## Accounting and release

- One US dollar is 1,000,000 microdollars. Attribute every in-scope cost exactly once using the frozen pricing policy. Avoid charging a tool wrapper for a nested model call that already has an event. Zero means known zero within the declared boundary. Use `null` for unknown prices, including unallocated subscription costs. Preserve invoice precision privately and reconcile rounding before analysis.
- Group by `(study_id, arm, language, task_id)`. The checker requires a common plan per study and identical manifests except for seed within each group. Duplicate replicates are errors. Record an explicit retry as a new scheduled replicate. Retain the original in the denominator.
- The summary counts every supplied trial by status, iterations, wall time, token use, tool activity and diagnostic codes. Missing token use makes that token total unknown. Missing cost makes the group's total and unit cost unknown. Cost per accepted change divides **all trial costs** by the number accepted, rounded to the nearest microdollar with ties rounded up. Zero accepted changes yield `null`. Use the integer totals when combining eligible groups. Do not average rounded unit costs.
- The runner writes outside the editable workspace. Store logs, candidate manifests, timing sources, receipts and the oracle under role-based access with an owner and deletion date specified before the experiment. Keep hidden cases sealed for their evaluation lifetime. Redact before export and audit labels against the approved registry. The grammar alone cannot prevent accidental disclosures.
- Exclude private reasoning, credentials, personal identifiers, prompt bodies, source text, raw arguments and raw responses from shared traces. Retain only approved aggregate reasoning token counts if available. Release a reviewed trace or aggregate only with the corresponding disclosure approval. Never commit raw production runs by default.
