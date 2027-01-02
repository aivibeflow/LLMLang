# RT-01 public semantic calibration for T56–T69

The [contract-only protocol](../../../agent-test-tasks/CONTRACT-ONLY.md) uses the same seven frozen projects for separate author and auditor jobs. The author must preserve the public rules even when the frozen body disagrees. The auditor judges the candidate clauses independently of the implementation. The [earlier setup replay](RT-01-CONTRACT-STUDY-HARNESS.md) exercises the frozen workspaces and the pricing controls. This follow-up provides public reference oracles and explicit discrepancy witnesses for all seven projects. It runs as organizer-side calibration using already public material. No participant response, sealed variant or human scoring claim follows from these executions.

```mermaid
flowchart LR
    R["Public rules and permitted alternatives"] --> O["Independent observation relation"]
    S["Exact frozen source"] --> B["Execute frozen model or interpret inspected source"]
    C["Supplied audit clauses"] --> W["Construct clause witnesses"]
    O --> V["Compare body behavior and public obligations"]
    B --> V
    O --> D["Compare clause permissions and public obligations"]
    W --> D
```

The two outputs are separate observations. A contract can allow excessive behavior while the frozen implementation agrees with the rules, and a conforming contract can expose a frozen defect. Domain exclusions, observation weakening and extra algorithm requirements require separate classifications.

## Project findings

| Public pair | Author reference and finite check | Supplied audit clauses and the frozen body |
| --- | --- | --- |
| T56–T57 pricing | Check both independent domains, exact subtraction and the set of winning labels. All 80,002 helper inputs and 80,040 quote inputs agree. Gross 39,999 is a valid direct input outside checkout reachability. At a positive tie either label is allowed, and the strict-winner control rejects a losing label with the correct amount. | C1–C4 align with the public rules. Algebraic alternatives such as applying the cap before division express the same integer amount. The frozen implementation consistently selects Store at a tie and passes every input. |
| T58–T59 ledger | Check the complete returned ledger over 540,000 cases, including each refusal in its priority position. A recorded key compares both endpoints and amount before other checks. A failed write leaves each balance and journal entry unchanged. | C1 excludes same-account requests. C2 omits amount, C3 reverses insufficient-funds and full-destination priority, C4 substitutes aggregate balance conservation for the full frame and C5 allows a changed uninvolved account or journal prefix. The frozen model returns the right status in this matrix but leaks staged balances in 8,280 two-entry write failures. |
| T60–T61 checked lowering | Check legal output shape, removal of zero adds and exact terminal observations for all 256 start values across 7,381 short programs. The observation includes failure and the ordered emit prefix. | C1 excludes −128. C2's admitted output shape agrees. C3 omits failures, C4 erases order and failed prefixes, and C5 requires unnecessary fusion. A legal unchanged pair of positive nonzero additions is an admissible alternative. The frozen lowering changes 220,284 previously failing observations. An opposite-signed merge can erase an early overflow. |
| T62–T63 proof reuse | Compare exact role, query, consumed-premise and current-route identities. Inspect 409,600 two-row resolutions, 8,025 paired admissions and a first match at index 7. Replay-certified and ordinary receipt routes have separate eligibility conditions. | C1 aligns. C2 admits a changed premise or rejected certificate replay and excludes a valid certificate from another trusted route. C3 inherits the wrong eligible set. C4 can admit a nonproved provider. The frozen source agrees with the public relation in every checked case. |
| T64–T65 workspace commit | Resolve base conflict, absent or nonpass evidence, then exact receipt identity before append. The matrix checks 2,316 calls and includes repeated active candidate IDs. Both edits and both provider fields must be preserved. | C1 excludes absent receipts. C2, C4 and C6 align in their scope. C3 misses the edit revision and provider snapshot. C5 lacks a provider frame. The frozen body checks revision but accepts six stale provider-snapshot receipts. It preserves the provider pin on publication. |
| T66–T67 publication recovery | Compare 17,496 publication calls in finite three-step histories, with explicit before- and after-decision interruption and independently recovered durable prefixes. An exact replay returns the original entry revision. Each concurrent history requires one common real-time-consistent order. | C1, C3 and C4 align. C2 weakens the exact replay revision. C5 quantifies over each observation separately. Two overlapping requests for revision zero can each be published first under different serial orders, while neither serial order can explain two successes at revision one together. The frozen body matches the sequential durable-prefix oracle. Concurrent storage behavior is outside the frozen fixture. |
| T68–T69 calculator | Resolve all four opaque implementation and contract references in the five-record snapshot. Independently model mathematical checked arithmetic, signed digit accumulation, the first record and exact stdout, stderr and exit status. Compare 784 direct arithmetic cases and 32,256 read-partition observations across 10,752 streams. | C1 limits digits even when leading zeros preserve an admitted value. C2 aligns. C3 rounds negative division down instead of toward zero. C4 leaves failure stdout free, so C5 inherits an incomplete frame. The interpreted frozen source agrees in the tested profile. This is a source interpretation, with no native build or inference of proof validity from a hash. |

The [organizer runner](CONTRACT-ONLY-PUBLIC-ORACLES-01/check.py), [calculator interpreter](CONTRACT-ONLY-PUBLIC-ORACLES-01/calculator.py) and [receipt](CONTRACT-ONLY-PUBLIC-ORACLES-01/evidence.json) retain exact digests of all 14 briefs, seven projects, scope and source. The machine records preserve concrete clause witnesses and denominators. Counts describe finite grids, never participant successes or defect-detection rates in the live protocol. The public material can validate a sealed evaluator's declared outcomes before deployment, but the actual private evaluator and matched participant runs remain open. Project snapshots are unchanged.

## Reproduce

Use CPython 3.12.14 and the repository-pinned public briefs and projects. The seven existing frozen-project integrity tests also pass. Hash seeds 37 and 91 produce identical output. The diagram was checked against the evaluation paths. Hosted rendering was not tested.

```sh
fixture=research/language-design/RT-01/CONTRACT-ONLY-PUBLIC-ORACLES-01
out=$(mktemp)
PYTHONHASHSEED=37 python3 -B "$fixture/check.py" > "$out"
cmp "$fixture/evidence.json" "$out"
python3 -B agent-test-tasks/test_frozen_projects.py
```
