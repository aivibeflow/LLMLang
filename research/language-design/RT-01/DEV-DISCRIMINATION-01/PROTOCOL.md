# RT-01 public assignment discrimination and payment composition

Prospective DEV-DISCRIMINATION-01 under [sealed-assignment-calibration c2 and c3](../../../research-management/registry/stage-7.json).
Base 7816eac18c32aa153386b355a00122c21fb4e4fd, tree ac205de8d50ad5cb63444cfd868c261f3092f61f.
No measurements, participant calls or private variants in this change.
Keep both criteria open. No language, ADR or starter edits.

The [previous preflight](../RT-01-PUBLIC-ASSIGNMENT-PREFLIGHT.md) established
public packet availability and dependency topology. The [roster](../RT-01-PUBLIC-CALIBRATION-ROSTER.md)
links case identities. Neither establishes that the delivered requirements
distinguish a specific faulty outcome from an acceptable one without the
organizer's notes. In particular a parent reference may lack an executable
starter. This matters for attributing failures to LLMLang tooling.

## Public development questions and controls

1. For each task, can independent reviewers recover the same decision from
   the CLI output alone, and separately locate a usable starting point?
   [One new public review card per task](probes.tsv) fixes a concrete
   scenario and two contrasting observations. Some reuse familiar boundaries
   intentionally. They are exposed controls, never an independent holdout.
   Each tests only one distinction. The two answers are organizer hypotheses.
   A wrong key, ambiguity or missing starter is a reportable outcome.
2. Do the existing T17 allocation, T18 currency and T16 refund helpers
   preserve the **whole** observable through composition? A correct final
   sum can conceal wrong allocation, and individually rounded returns can
   lose money. [Ten fixed development vectors](payments.py) include zero,
   full discounts, equal remainders, unreduced rates and an extended target
   bound. Use admitted direct helper discounts, without inferring every
   discount arises from checkout. One unit per return, by line in order.
   Compare line discounts, source payments, rounded total, target payments
   and every incremental credit. The negative paths independently reverse
   discount tie priority, round each converted line separately, or restart
   the refund accumulator for every credit. A mutant can be equivalent on
   one input. Require a distinguishing input for each across the ten.
   [Independent arithmetic](independent.py) uses integer remainder ranking
   instead of T17's rational minimization, enumerates nearest line vectors
   instead of T18's sorted residuals, and carries remainders instead of
   subtracting T16 entitlements. It shares the input list only. An absent
   row, changed subject, wrong value, permutation, duplicate or unexplained
   disagreement stops admission. Preserve counterexamples before diagnosis.

~~~mermaid
flowchart LR
    B[Public briefs] --> C[73 CLI exports]
    C --> R[69 public cards]
    R --> A[Independent starter reviews]
    P[Public payment inputs] --> H[Existing helper composition]
    P --> I[Separate integer oracle]
    H --> D[Difference report]
    I --> D
    A --> F[Publish development findings and exclusions]
    D --> F
    F --> M[Separate private commission after approval]
~~~

Only the last step requires private custody. The helper experiment tests
the actual public Python study paths, without claiming native verification,
journal correctness, end-to-end implementations for 69 projects or
participant performance. No other task acquires executable evidence from
the three payment helpers. Do not infer difficulty from control kills.

## Execution and reviewer separation

Only the following unit tests are permitted before publication. Python
3.12.16, Git 2.56.1, repository root. They exercise the real assignment
CLI on T16 and staged T30 and a scratch vector outside the ten.

~~~bash
s=research/language-design/RT-01/DEV-DISCRIMINATION-01
python3 -B "$s/test_dev.py"
~~~

After independently confirming the exact reachable published protocol SHA,
run in a clean checkout with that SHA. Record full SHA, tree, execution host,
UTC timestamps, command lines, exit codes, output hashes and missing rows.
Use a fresh directory outside any participant workspace. No paid services.
One run per path, 180 seconds per command, no retries or outcome-dependent
subsampling. Stop below 50 percent remaining Work/Codex budget.

~~~bash
set -euo pipefail
s=research/language-design/RT-01/DEV-DISCRIMINATION-01
w=$(mktemp -d)
timeout 180 python3 -B "$s/route.py" "$w/dev"
timeout 180 python3 -B "$s/review.py" "$w/dev"
timeout 180 python3 -B "$s/payments.py" "$w/payments.jsonl"
timeout 180 python3 -B "$s/independent.py" "$w/payments.jsonl" > "$w/differences.json"
~~~

[Route](route.py) invokes the maintained CLI for every release. T30 contributes
five exports but only release 1 is reviewed. The remaining four are withheld
from that review. The first bit used to swap answers is the low bit of
SHA-256 over ASCII development-01/ followed by the task ID. The assignment
API is shared with [review](review.py) for transport comparisons only.
The anchor is a drift check, never a semantic verdict.

Give two independent technical reviewers only one public card at a time,
without repository, TSV, key or prior answers. No participant generation
or simulated reviewer. Use one decision per reviewer per task, ascending
task order for the first reviewer and reverse for the second. Maximum 138
reviews at 15 minutes each. Freeze their answers before revealing source
locations. In a separate starter inspection supply only the public starting
dependencies described by the brief. Require exact revision, baseline digest
and reproduction command for ready. A parent link alone is missing. An
explicit empty start requires the requested entry surface to be constructible.
A broken or contradictory starter is inconsistent. Never give reviewers the
other role's contract or a sealed fixture. If an independent reviewer is
unavailable record the missing slot without imputing agreement.

Archive each reviewer's ordered T01–T69 JSON array with fields card
(SHA-256 from actual bytes), choice (A, B, ambiguous, unavailable), starter
(ready, missing, inconsistent), reason (line-level derivation and necessary
assumptions), source (exact evidence and startup command or specific gap).
Publish independent SHA-256 commitments before scoring. Preserve partial
ledgers without computing complete-case rates.

~~~bash
timeout 180 python3 -B "$s/review.py" "$w/dev" "$a" "$sha_a" "$b" "$sha_b"
~~~

Report supported, contradicted, disputed, ambiguous and unavailable over 69
and separately ready with both reviewers' support. Any nonconfirmation
refutes universal readiness. For payments report each detection count over
ten, list surviving cases and all 40 original rows. Ten correlated vectors
and one probe per task are fixed controls. Report counts without population
inference. Do not quietly replace a failed control. Publish any correction
and rerun affected subjects separately.

## Commissioning design and custody boundary

[VARIANTS.md](../../../../agent-test-tasks/VARIANTS.md) defines the five
task-specific changes and two conditions. requests.json is a deterministic
work order for 690 cells, no hidden parameter values. Preserve pairs
T56–69 by shared project. Keep T30 releases together. Keep tasks sharing
a concrete starter or inherited interaction together even across task IDs.
Count requested, commissioned, preflighted and scored separately.

After development publish the entire exposure inventory and selection
rule before any blind evaluation. A separate authorized custodian must
maintain the full private exclusion inventory including earlier commissioned
and retired variants. Never copy it to this checkout. Assign these ten
cells per task to validation. Reserve confirmation for a distinct subsequent
commission with separately reviewed projects and interactions. Never use
validation outcomes to retune a confirmation case. If lineage makes a fresh
split impossible, stop and report that family. Repeated calls, labels and
equivalent scenarios do not count. No sealed preparation or evaluation is
authorized by this public protocol.

For each cell independently author a complete request, different fixture
history and exact admissible parameters outside the participant workspace.
Require a changed decision with a legal witness against the parent, the
unchanged parent regression, viable starter, full release dependencies,
working positive and specifically failing negative through the assigned
entry point. Independently review trace pins, reachability, semantic
distinctness and recovery. Canonical behavior is the ordered observable
relation on distinguishing inputs after normalizing labels, not prose.
Lineage includes parent interactions and shared histories. Use the same
reviewed canonicalization for exposed and private cases. Preserve exact
private bytes offline. Publish only aggregate counts and independent
attestation after authorization.

The [custody checker](custody.py) is for a later offline custodian only.
It takes a JSON array in work order and an independently frozen nonempty
JSON array of excluded SHA-256 identities. Extend each request with study
(unique ID), author, reviewer, date (ISO), split, disposition (accepted then
rejected), reason and every lowercase digest in PINS. Use independent
reference and negative receipts. This commission accepts validation only. It rejects reused subjects, reused
receipts, known development lineages and confirmation records. It cannot prove
completeness, reviewer identity, semantic distinctness or actual execution.
A passing ledger alone qualifies zero private assignments.

[Difficulty bands](../../../../agent-test-tasks/CONTRACT-STUDY.md#calibrating-difficulty)
remain a separate future test using first submissions of the no-feedback
baseline on disjoint development instances. Freeze actual tools, model
revision and tested per-assignment budgets before that test. Report losses
and clustered uncertainty before assigning any band. No difficulty labels,
human outcomes or live-model claims follow from this protocol.
