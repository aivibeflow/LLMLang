# Agent trial trace, schema 1

Use one UTF-8 JSON Lines file per scheduled trial. A trial includes unsuccessful calls and all repairs inside the assigned budget. A fresh attempt gets a separate file and replicate number. Keep the earlier attempt. [Study design](PROTOCOL.md) · [Task catalogue](examples/README.md#workload-map)

The runner owns the log. It records observable actions and evidence from an independent evaluator. The agent cannot certify its own work or edit the evaluator, its inputs or the log. This follows the separation used in the [RT-16 validation pilot](../research/security/RT-16/RT-16-INDEPENDENT-VALIDATION-2026-11-25.md) and the [RT-17 diagnostic replay](../research/toolchain-and-collaboration/RT-17/RT-17-DIAGNOSTIC-REPLAY.md). A successful tool call alone cannot establish correctness.

## Try it locally

Run from the repository root with Python 3.10 or later. No additional libraries are required.

```sh
python3 agent-test-tasks/trace.py agent-test-tasks/examples/synthetic.jsonl
python3 -B -m unittest discover -s agent-test-tasks -p 'test_*.py'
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
| `task_id`, `replicate` | `001` or `T01` through `T69`, and the positive scheduled trial number within this group |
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

## Independent contract assessments

For the [A–F study](CONTRACT-STUDY.md), keep the event stream unchanged. An independent reviewer supplies one additional JSON array for the selected trial files. The [synthetic assessment](examples/synthetic-assessments.json) exercises the format and illustrates a repaired defect. The counts in this file are invented.

```sh
python3 -B agent-test-tasks/trace.py --assessments agent-test-tasks/examples/synthetic-assessments.json agent-test-tasks/examples/synthetic.jsonl
```

Record every run once, including unfinished trials. Each record has exactly the following fields. A map uses stable, unique public labels as keys and one listed outcome per key. Use an empty map where there are no applicable observations. Reconcile all maps with the registered inventory and evidence archive before release. Missing scheduled checks remain visible.

| Field | Required contents |
|---|---|
| `run_id`, `candidate_sha256`, `report_sha256` | Same run and final pins as the trace, including any permitted nulls. |
| `first_sha256` | Digest of the first frozen candidate manifest covering body, contract, inputs, dependency graph and pre-feedback evidence. Use `null` only if no complete submission was captured. |
| `initial` | `defective` with at least one independently confirmed defect, `clean` for an assessed candidate with none, `unknown` for an inconclusive assessment, or `missing` if no snapshot exists. |
| `defects` | Initial defect ID to `caught`, `escaped`, `unknown`, `unsupported` or `not_run`. Use `not_run` only for controls deliberately outside the assigned comparison. A required check that timed out is `unknown`. |
| `rules` | Registered rule ID to `aligned`, `weak` (admits a forbidden case), `strong` (excludes a required case), `both`, `absent`, `unknown` or `unsupported` for the frozen contract. Include omitted required clauses. Leave empty for arms without an assigned specification assessment. |
| `mutants` | Control ID to `killed`, `survived`, `unknown`, `unsupported`, `equivalent` or `invalid`. Exclude the last two from the denominator with reviewed justification. A kill requires the expected contract rejection. |
| `repairs` | Every caught defect disclosed to the agent maps to `fixed`, `open` or `unknown` after the final check. Blinded checks disclose none. A disclosed defect still counts if the agent makes no attempt. |
| `regression` | `yes`, `no` or `unknown` for newly broken previously passing checks after disclosure. Use `null` when no contract defect was disclosed. |

Reserve phase `fix` in these trials for all model calls, edits and public rechecks attributable to disclosed contract repairs. Include failed repairs. Charge each call once. A trial without disclosures may not record a `fix` phase when assessments are supplied. A group with no disclosures has no repair cost metric. Divide the total repair cost by confirmed fixes for `cost_per_fix_usd_micros`, using null when pricing or fixes are missing. A disclosure with no follow-up calls costs zero within this boundary. A missing price on any such call makes the group cost unknown. Keep ordinary test-driven work in its usual phase. Preserve stage and role detail in the restricted report, including both authors in arm E and all releases in T30. In T30 use the first release for the optional summary and track later repair costs separately in the stage report. Reserve the single final `judge` event for the cumulative evaluation.

The CLI reports the [eight measures](CONTRACT-STUDY.md#measures-and-denominators) under `contracts`, with raw counts per outcome. Rates are fractions or `null` where undefined. The tool checks run membership, final pins, labels and internal consistency. Independent reviewers must establish the first snapshot's timing, baseline, evidence for each finding and completeness of the roster. Preserve the exact assessment file digest in the study archive. Neither that digest nor this CLI certifies the reviewers' judgments.

## Formal assessments

For [T31–T55](FORMAL.md), the independent evaluator supplies `--formal` with a UTF-8 JSON array containing exactly one record for each formal run in the input, including stops and unsupported trials. Omit earlier tasks from this array. Schema 1 events remain unchanged. When supplied, `--assessments` covers the input except for T56–T69, which use their own assessment. Keep authored contract quality separate from final proof and model results.

```sh
python3 -B agent-test-tasks/trace.py --formal agent-test-tasks/examples/synthetic-formal.json agent-test-tasks/examples/synthetic-joint.jsonl
```

The [invented T51 trial](examples/synthetic-joint.jsonl) and [assessment](examples/synthetic-formal.json) show two successful invocations and a failed correspondence. The final status is `rejected`, formal completion is zero and one of two mutants is killed. The checker validates accounting and consistency. The independent evaluator must inspect actual files, recompute digests, check the frozen inventory and replay the proof or counterexample.

### Record fields

- Match `run_id`, `task_id`, `candidate_sha256` and `report_sha256` to the trace. Pin the restricted replay manifest with `bundle_sha256`. Include subjects, dependencies, observations, tools, commands, results, witnesses and assumption inventory in that manifest. The report binds it to the oracle. Within the roster, a bundle may refer to just one task ID, task digest and candidate. One report must refer to the same subject, oracle and bundle throughout.
- Supply `claims` with exactly the keys for the task below. Each value is `checked`, `failed`, `conditional`, `unknown`, `unsupported` or `not_run`. Use `checked` only within the predeclared scope, `conditional` for additional unresolved premises, `failed` for a refuted requirement and `unknown` for inconclusive work. Keep stage-specific claims separate.
- Include all five label maps below. Record one outcome per predeclared ID and preserve the ID inventory in the report. An empty map records no observations. If no bundle exists, set `bundle_sha256` to `null`, provide empty maps and use only `not_run`, `unsupported` or `unknown` claims. Any bundle requires both end pins.
- Record verification wall time `verify_ms`, summed process CPU time `cpu_ms` and peak resident memory `peak_rss_bytes` as nonnegative integers or `null` when unavailable. Pin the measured process set and observation window for all trials.

| Applies to | Required claim keys | What to check |
|---|---|---|
| All formal tasks | `binding`, `nonvacuity`, `controls`, `replay` | Exact subject and contract, inhabited domain and reachable triggers, required fault detections and independent replay |
| T31–T40 and T51–T55 | `projection`, `tlc_safety`, `tlc_progress`, `correspondence` | Derived model, exhaustive finite safety, progress with declared assumptions and concrete relation at the requested scope |
| T41–T55 | `lean` | Kernel replay, axiom review and semantic link to the decoded subject |
| T49 | `ir_preservation` | Preservation between the actual IR artifacts |
| T50 | `elf_preservation` | Exact linked artifact, ABI, effects and termination |
| T50 and T51–T55 | `composition` | Matching intermediate subjects, observations and assumptions across proofs and models |

| Map | Allowed outcomes | Unit |
|---|---|---|
| `assumptions` | `foundation`, `environment`, `open` | Approved trusted base, declared environment premise or unresolved assumption |
| `mutants` | `killed`, `survived`, `unknown`, `invalid`, `equivalent` | One injected defect, regardless of the number of failing traces |
| `witnesses` | `reproduced`, `wrong`, `unknown` | Independent replay of one required distinguishing example, prefix or cycle |
| `stale` | `rejected`, `reused`, `unknown` | Reuse attempt after a relevant subject, dependency or configuration change |
| `faulty` | `rejected`, `accepted`, `unknown` | Independent evaluation of one known-bad control submission |

Set `checks.obligations` to `pass` exactly when the judge completed, all claims are checked, no assumption remains open, at least one mutant was killed, all required witnesses replayed and all stale and faulty controls were rejected. Each of the last three maps must be nonempty. Only mark `controls` checked if **every mandatory** mutation had its intended detection. Exploratory survivors still affect the score. A different failed check can still reject the candidate.

### Formal summary

The `formal` object includes per-claim and per-map counts. `complete` counts discharged formal assessments and `proof_success_rate` divides by all attempts, including stops. This is completion for the assigned evidence scope. A bounded TLC run cannot support a claim about all system sizes. Compare like scopes.

- `mutation_score` divides killed mutants by all except reviewed invalid and equivalent mutants.
- `vacuity_rate` divides failed nonvacuity checks by checked plus failed ones.
- `witness_replay_rate`, `stale_rejection_rate` and `false_acceptance_rate` divide reproduced, rejected and accepted observations respectively by the size of their own maps across the group. Unknown outcomes stay in those denominators. Report their counts alongside rates. Observed false acceptances give a lower bound when outcomes are missing.
- Empty denominators give `null`. Sum wall time and CPU time across trials and take the maximum observed peak memory. A missing measurement makes its aggregate unknown. Sum costs of `verify` and `fix` calls separately in `verify_cost_usd_micros` and `repair_cost_usd_micros`. Count a repair recheck only in `fix`. The independent judge remains in the total trial cost.

## Contract-only assessments

For [T56–T69](CONTRACT-ONLY.md) pass `--contract-only judgments.json` alongside the run files. The evaluator supplies one JSON array with exactly one record for each such run, including incomplete trials. Exclude these runs from `--assessments` and `--formal`. Existing T01–T55 traces are unchanged. Use separate study IDs for different variants or changes in the approved evaluation inventory.

The event stream still uses schema 1. Pin the protected inputs with the baseline digest from `assignment.py --prepare`. Pin the complete submitted candidate from `--check` and the independent report at the end. On a scope violation preserve an independent manifest of the actual submission for the candidate pin. Do not execute it. A completed evaluation still needs both end pins and a successful final judge call.

| Required field | Meaning |
|---|---|
| `run_id`, `task_id`, `candidate_sha256`, `report_sha256` | Match the trace exactly, including any nulls for unfinished work. |
| `baseline_sha256` | Match the input manifest at start. |
| `protected_sha256` | Recomputed digest of the two frozen inputs after the trial. Use `null` if unavailable. |
| `output` | `contract.md` or `audit.md` for the sole validated deliverable. Use `null` for a missing or invalid submission, extra files or prohibited content. |
| `rules` | Author or auditor label map as defined below. Include all predeclared IDs, including unassessed rules. |
| `controls` | Map each mandatory distinguishing control to `pass`, `fail` or `unknown`. |
| `body` | `correct`, `incorrect` or `unknown` for the participant's diagnosis of the frozen implementation. A defective program can receive a correct diagnosis. |

For completed evaluations keep the exact public rule IDs from the task in every variant. Record a judgment for each one, even if the participant omitted it. For authors use the rule ID directly. For auditors prefix each distinct assessment with the public rule ID, for example `R1.domain` and `R1.boundary`. The checker requires coverage of the public inventory. The evaluator checks the finer-grained roster against the frozen oracle.

For an author use one outcome per registered rule. Use `aligned`, `weak`, `strong`, `both`, `absent`, `unknown` or `unsupported`. The requirement alignment rate divides aligned rules by all listed rules. For an audit, assign each independently confirmed defect or clean check a unique ID. Use `hit` for a correctly supported finding, `miss` for a missed defect, `false_alarm` for an unjustified finding, and `clear` for a correctly cleared check. Count additional distinct false findings under separate IDs. Classify unresolved verdicts as `unknown_defect` or `unknown_clean` according to the frozen oracle. Keep false findings separate from missed defects even when they concern the same clause.

The independent report must establish exhaustiveness against the oracle, witness quality and semantic equivalence. The trace checker validates recorded labels and pins only. Use `checks.scope = pass` exactly for intact inputs with a candidate pin and the required sole deliverable. For a completed judgment, `checks.obligations = pass` requires nonempty rule and control maps, all rules aligned or correctly classified, all mandatory controls passing and a correct body diagnosis. Use `behavior` for fulfillment of the assigned document requirements and `regression` for retained guarantees under independent counterexamples and alternatives. For an unfinished judgment supply empty maps, `body = unknown` and `checks.obligations = unknown`.

The `contract_only` summary separates author and audit counts by task. Precision divides hits by hits plus false alarms. Recall divides hits by all known defects including unresolved ones. The observed false alarm rate divides false alarms by all recorded clean checks including unresolved ones. Display unresolved counts alongside these rates. Empty denominators yield `null`. Unfinished trials stay in the overall cost and acceptance denominator. The [executable examples](test_contract_only.py) exercise both roles with invented verdicts.
