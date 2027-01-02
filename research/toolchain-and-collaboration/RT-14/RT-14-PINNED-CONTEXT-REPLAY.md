# RT-14 — Context sufficiency and task revision checks on pinned Git sources

PLAN §7.8 distinguishes Knowledge Context (LL-026), which records the evidence available to a task, from Task Context (LL-027), which records the task and its acceptance obligations. This experiment uses immutable project source lines for two review tasks over two real Git revisions. It also reproduces five archived context and lifecycle studies. The outcome applies to the declared source roster and the existing candidate completion predicates.

The [independent task inventory](PINNED-CONTEXT-REPLAY-01/tasks.json) names the required evidence before running the assembler. For guarded-call review it requires the pinning rule and the observed rebind result. For scalar authoring review it requires the fixed scalar goal and the workspace revision admission rule. Each task also has an optional note. Every reference binds the actual Git revision, source path, line and content digest, with a separate hash of the Git blob. The read scope permits a specified list of sources. The corpus includes a deliberately unauthorized, unrelated entry and a permitted retrieval result tied to a historical revision. The prototype's current-snapshot marker is mapped to the exact active Git revision for each invocation.

```mermaid
flowchart LR
    T["Task roster and allowed sources"] --> P["Resolve exact Git references"]
    P --> C["Assemble with explicit byte budget"]
    C -->|Missing or over budget| R["Retry with eligible sources and budget"]
    C -->|Ready| M["Bind exact manifest to task revision"]
    M --> E["Check exact obligation receipts and active state"]
```

A budget is the number of UTF-8 bytes rendered, including one newline per fact. The exact assembler reserves required facts before including optional material. The rank-only comparator prioritizes the design note and checks read scope. It can select an older visible record even when the task expects a more recent one. Each assembler test receives the same source inventory and budget. The task completion fixtures use synthetic receipts for graph, test, proof and review roles. They exercise matching and cancellation semantics.

## Context and lifecycle observations

Four task–revision pairs yield 28 context variants per selection policy. Each expected full context contains three facts. The bounded target contains the two mandatory facts per pair. The table counts fact identities over the four pairs. Precision is selected relevant facts divided by selected facts. Recall is selected relevant facts divided by expected facts. A deliberate refusal supplies no prompt, so precision is undefined and recall is zero under those inventory and budget conditions.

| Context variant | Exact true / false / missing | Ranked true / false / missing | Outcome |
| --- | --- | --- | --- |
| Full | 12 / 0 / 0 | 12 / 0 / 0 | Both expose the full roster. |
| Bounded to mandatory byte cost | 8 / 0 / 0 | 2 / 4 / 6 | Exact precision and recall are 1. Ranked precision is 2/6 and recall is 2/8. |
| Historical and current results coexist | 12 / 0 / 0 | 8 / 4 / 4 | Exact selection gives the current roster. Ranked precision and recall are 8/12. |
| Historical result replaces current | 0 / 0 / 12 | 8 / 4 / 4 | Exact selection requests the current authorized result. |
| Required source missing | 0 / 0 / 12 | 8 / 0 / 4 | The same permissible sources can be reloaded for recovery. |
| Budget below all mandatory facts | 0 / 0 / 12 | 6 / 0 / 6 | A bigger budget is needed before exact assembly. |
| Required source denied | 0 / 0 / 12 | 8 / 0 / 4 | Retry cannot recover under the existing read scope. |

The exact gate accepts fresh synthetic receipts when the full or bounded manifest is bound to the corresponding task. The bounded manifest differs from the full one at the same Git revision, so the full-context receipts are refused in the bounded run. Earlier task-revision receipts, an incomplete roster and cancellation are independently rejected. The [ledger](PINNED-CONTEXT-REPLAY-01/evidence.json) records the selected references and outcomes.

Five earlier ledgers reproduced byte for byte. [Context scoring](RT-14-CONTEXT-FIXTURE-SCORING-2026-11-25.md) covers 15 inventories and 164 orderings. [Joint validation](RT-14-CONTEXT-INTEGRATION-2026-11-25.md) checks 144 argument orderings and makes equal prompt bytes distinct when provenance changes. [SQLite settlement](RT-14-TASK-CONTEXT-SQLITE-2026-11-25.md) checks 27 schedules and exact retry after an interrupted transaction. [Lifecycle validation](RT-14-TASK-LIFECYCLE-BOUNDARY-2026-11-25.md) covers 1,144 combinations. [Sibling ownership](RT-14-TASK-SIBLINGS-2026-11-25.md) tests conflicting and disjoint delegation and both cancellation orders.

## Candidate representation choices

| Question | Candidate and alternative | Joint failure boundary |
| --- | --- | --- |
| LL-026 identity | Versioned source manifest with scoped exact references and omissions. A rendered-text digest offers byte-level replay. | Equal rendered prompts can conceal changed scope or provenance. A pinned Git line also needs an independent relevance and permission decision. |
| LL-026 syntax and content | Typed fact roles and explicit limits, with plain text as rendering. Ranked retrieval can suggest optional material. | Free text and similarity cannot establish required coverage. Missing facts require recovery or a refusal, even when a prompt can be emitted. |
| LL-027 identity and lifecycle | Stable requirement lineage plus exact task revision, baseline, execution epoch and manifest identity. Phase-only or task-only matching needs fewer keys. | Earlier children or incomplete receipts can settle a current task under weaker rules. Delegated scopes require explicit invalidation when the task changes or is cancelled. |
| LL-027 authoring and completion | A typed plan can link source request text, permitted operations, required deliverables and issuer-specific receipts. Prose can aid review. | A prompt or a result token cannot authorize a task transition, commit or push. Publishing needs a separate current capability. |

Use independent evidence rosters and explicit context identity in this bounded design. The remaining questions are how to establish real task rosters, when compatible context changes may reuse receipts, how to govern distributed scope changes and how to measure review effort. The byte budgets do not measure tokens or inference cost. Live matched trials under §7.5 and participant outcomes remain open.

## Reproduction

Use CPython 3.12.14 and a checkout containing both task snapshot revisions and the parent of the earlier revision. Hash seeds 7 and 37 produce identical results. The archived suites use the commands in their individual reports. The diagram was checked against the runner's branches. GitHub rendering remains unverified.

```sh
fixture=research/toolchain-and-collaboration/RT-14/PINNED-CONTEXT-REPLAY-01
PYTHONHASHSEED=7 python3 -B "$fixture/run.py" > pinned-context.json
cmp "$fixture/evidence.json" pinned-context.json
```
