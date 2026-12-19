# RT-01 — Public assignment evidence roster

The [public assignment preflight](RT-01-PUBLIC-ASSIGNMENT-PREFLIGHT.md) checks package preparation and staged disclosure. Subsequent studies add executable or formal public development evidence for T01–T69. This roster pins those sources in one place so an organizer can identify a relevant reference, its receipt and its limits before scheduling a run. It addresses the public calibration part of [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).

## Reconciliation

The checker uses Git tree `ee936ebcaadc0e4cdb568e651bfc8b4a5eac1dd5`. It verifies the archived preflight hash of every assignment brief, the ordered ten-row public key roster per task, the primary report and its explicitly linked JSON evidence. Where a study covers several tasks, the roster records a shared report and counts it once. For T56–T69 it checks the exact frozen starter bytes against both archived roles and resolves each pair to one of the seven organizer oracles. For T41–T44 it separately matches the 40 row hashes and outcome identifiers from the dedicated control replays to the public key.

```mermaid
flowchart LR
    B["69 pinned assignment briefs and 73 public packets"] --> R["Match a primary public report and evidence receipt"]
    K["690 pinned public organizer row identities"] --> C["Confirm directly replayed case identities"]
    F["Seven unchanged starter projects"] --> P["Check both role bindings and their oracle"]
    R --> E["Public development evidence roster"]
    C --> E
    P --> E
```

The diagram distinguishes three links. A report supports a task in its declared scope. A dedicated case replay checks named public rows. A shared oracle evaluates requirements for both roles of a frozen project.

| Scope | Verified links or identities |
| --- | ---: |
| Assignment briefs | 69 |
| Public packets from the pinned preflight, including T30 releases | 73 |
| Distinct primary reports | 53 |
| Distinct explicitly named evidence receipts | 54 |
| Public key rows present and unique | 690 |
| Public rows with matched dedicated case-replay receipts for T41–T44 | 40 |
| Frozen author and auditor tasks associated with the seven public oracles | 14 |

The 690 count measures roster coverage. The 40 count measures the four named studies with dedicated row-level matches in this checker. Other studies can evaluate overlapping inputs or conditions. Their source-specific bounds and limitations remain in their individual reports. This reconciliation checks identity and navigation. It does not claim to have rerun all 54 receipts, or that public work fills the sealed roster. Matched live observations and privately commissioned variants remain separate work.

## Direct case checkpoint for T41–T55

The [later checkpoint](PUBLIC-CALIBRATION-ROSTER-01/continuation-ac80944f.json) pins the exact fifteen linked case reports and evidence receipts at `ac80944fd034a6af13d78cf57c7b33fd125286ce`. All 150 direct outcome identities match the corresponding rows of the unchanged 690-row public key. The wider checkpoint counts the same T41–T44 subset once and adds 110 outcomes from T45–T55. It matches row identities and verifies that each report names its receipt. It does not rerun the fifteen experiments. Each report documents its own execution, controls and model limits. Both checkpoint seeds reproduce identical JSON, and the historical roster above remains reproducible.

## Reproduce

Use Git 2.56.1 and CPython 3.12.14 with the pinned revision available. The [runner](PUBLIC-CALIBRATION-ROSTER-01/check.py) and [receipt](PUBLIC-CALIBRATION-ROSTER-01/evidence.json) record exact input hashes and all 69 row bindings. Hash seeds 37 and 91 give the same result. The diagram was inspected against the checker. Hosted rendering was not exercised.

```sh
study=research/language-design/RT-01/PUBLIC-CALIBRATION-ROSTER-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$study/check.py" > "$out"
cmp "$study/evidence.json" "$out"
```


```sh
study=research/language-design/RT-01/PUBLIC-CALIBRATION-ROSTER-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$study/check.py" --control-checkpoint ac80944f > "$out"
cmp "$study/continuation-ac80944f.json" "$out"
```
