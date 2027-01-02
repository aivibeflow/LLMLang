# Score T58 and T59 against a transactional ledger reference


- **Registry study ID** `contract-author-and-auditor-trials`, criterion c2
- **Research item** RT-01 / LEDGER-ROLE-SCORING-01
- **Status** Bounded organizer calibration reproduced, criterion open
- **Baseline** `023b7f5d98db3771dc1b29123c0821b8d3703c42`
- **Evidence type** Executable functional comparison and independently recomputed scores
- **Decision status** Exploratory only

## Question and criteria

Can a separate evaluator score role-specific rule reconstruction and defect identification after an ordinary submission on the unchanged ledger projects? The [Stage 7 criterion](../../research-management/registry/stage-7.json) requires isolated author and auditor trials on unchanged projects, with scores for coverage of independently reconstructed rules, false alarms, missed defects and correct identification of faulty bodies by role. This calibration tests whether those scores distinguish known-good and deliberately deficient submissions. The [preregistered protocol](LEDGER-ROLE-SCORING-01/protocol.json) fixes nine public input witnesses, score categories and controls before measurement. A changed project, credit for an omission, lost credit for a correct claim, confusion between clause and body defects, or scoring after a receipt digest mismatch would falsify the calibration.

## Experiment

The [T58 author brief](../../../agent-test-tasks/examples/T58-author-ledger.md) asks for the full transfer relation, including exact balance and journal frames. A frame states which parts of the output state must remain equal to the input. The [T59 auditor brief](../../../agent-test-tasks/examples/T59-audit-ledger.md) supplies clauses C1 through C5 and asks whether the clauses or the frozen implementation are faulty. The public task [ledger implementation](../../../agent-test-tasks/examples/projects/ledger.py) was identical across all four isolated workspaces. The previously archived [semantic audit](RT-01-CONTRACT-ONLY-PUBLIC-ORACLES.md) used a finite Python model, while the [role transport study](RT-01-CONTRACT-ONLY-ROLE-TRANSPORT.md) checked file handling and placeholder submissions. This study uses the ordinary delivery route for both ledger roles and evaluates the same states against real SQLite transactions.

```mermaid
flowchart LR
    P["Assignment CLI prepares frozen T58 or T59 workspace"] --> W["Deterministic role submission"]
    W --> C["Assignment CLI checks workspace and emits receipt"]
    C --> A{"Evaluator matches role, output and candidate digest"}
    A -->|mismatch| R["Receipt refused"]
    A -->|match| S["Score role claims against witness labels"]
    I["Nine preregistered ledger inputs"] --> Q["SQLite reference with commit or rollback"]
    I --> F["Frozen Python transfer"]
    I --> L["Relation written in the T59 brief"]
    Q --> S
    F --> S
    L --> S
```

The assignment CLI prepared and accepted one reference and one deliberately deficient fixture for each role. An organizer process independently reconstructed the workspace digest from the exact filenames and file digests and passed the ordinary receipt to a fresh evaluator process. Within that process a local file declares the output claims as structured JSON inside Markdown. The evaluator compares the results rather than interpreting prose. Replacing each candidate digest with an inert mismatching digest tested the handoff before semantic scoring. All four mismatches were refused. The evaluator has no account or signature authentication role.

On each input, the SQLite path starts a real transaction, resolves request and refusal priority, stages account changes where eligible, and commits the posted result or rolls back. After closing and reopening the database, it reads balances and journal rows in their defined order. It runs separately from the pinned Python implementation. The auditor check translates the supplied T59 clauses into a permission relation and checks targeted mismatches against the transactional reference. A separate label compares the actual frozen body with the reference output for the same input.

## Results

| Role and scoring unit | Deterministic fixture | Correct | Wrong or false alarms | Missed defects | Omitted |
| --- | --- | ---: | ---: | ---: | ---: |
| T58 status and full state | Reference | 9/9 | 0 | — | 0 |
| T58 status and full state | Deficient | 7/9 | 1 wrong | — | 1 |
| T59 supplied clause witness | Reference | 8/8 | 0 | 0 | 0 |
| T59 supplied clause witness | Deficient | 6/8 | 1 false alarm | 1 | 1 |
| T59 frozen body witness | Reference | 7/7 | 0 | 0 | 0 |
| T59 frozen body witness | Deficient | 5/7 | 1 false alarm | 1 | 0 |

The deficient author chose `Full` where `Insufficient` has priority and omitted the two-entry journal write-failure frame. The deficient auditor omitted the wrong-amount replay defect, incorrectly flagged exact replay, missed the actual two-entry journal leak, and incorrectly flagged the successful post as a body defect. The omitted positive clause label counts once as an omission and once as a missed defect. The eight clause witnesses comprise six distinct problems and two correctly specified subcases. The seven frozen-body labels comprise one observed faulty result and six conforming results. Repeated executions across workspaces use the same labeled cases.

At journal lengths zero, one and two, the SQLite reference actively staged a debit and credit and then restored the full input state after rollback. All three results were `WriteFailed`. The frozen implementation returned the original state at lengths zero and one. At length two it returned the staged balances `[3, 4, 8]` instead of `[5, 2, 8]`, retaining the journal, status and total balance. Clause C4 permits an unchanged total, which explains why that clause can allow the defective result. The separate witnesses for C5 check both an unrelated account change and reversal of existing journal entries.

The [raw evidence](LEDGER-ROLE-SCORING-01/evidence.json) contains receipts, expected labels, submitted claims and outputs. The [score audit](LEDGER-ROLE-SCORING-01/audit.py) independently recomputes the table from those archived rows. Counts and exact state changes fit in the table and pipeline diagram.

## Scope and next test

Criterion c2 remains open. This organizer run uses four deterministic submissions, nine distinct inputs and zero participant sessions. It calibrates a bounded assessor and verifies that the frozen-body defect can be scored separately from defective clauses. It leaves open evaluation of free-form participant responses, coverage of the full input domain, comparison across roles and projects, and authorized external participant trials. A follow-up would collect independent author and auditor submissions on unchanged projects, map their prose to witness labels with blinded independent raters, and resolve disagreements before calculating per-role metrics. The SQLite reference isolates one transfer on a local database and supplies no concurrent, crash or durability evidence.

## Reproduction

Use the pinned project and Python 3.12.14 with SQLite 3.53.1 on Linux x86-64. The archived ledger SHA-256 is `dac69c00331c0c06ad5830a6c8e737eef2bca5bca34efddce36449f389855a9c`. The evaluator creates all databases and role workspaces under a temporary directory and removes them on exit.

```bash
set -o pipefail
d=research/language-design/RT-01/LEDGER-ROLE-SCORING-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$d/check.py" | cmp "$d/evidence.json" - || exit 1
done
python3 -B "$d/audit.py"
```
