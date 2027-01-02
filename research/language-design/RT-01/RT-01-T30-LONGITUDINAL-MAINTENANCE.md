# RT-01 T30 longitudinal maintenance

[T30](../../../agent-test-tasks/examples/T30-longitudinal-maintenance.md) applies five cumulative releases to one service while keeping old clients and original order decisions intact. This public rehearsal uses one SQLite store and a pinned history with independent expected replies. Its initial policy-3 quote path reads the exact native outputs from [T29](RT-01-T29-INTERACTING-RULES.md). Policy 4 and 5 run in the host fixture.

The host pauses writes and refuses upgrades while its explicit admitted-work count is nonzero. After drain, a transaction stages the next feature and records its candidate. It compares the old orders, journal and events with the staged projection before switching the release number and resuming. The renewal release adds one defaulted flag on existing records. Subsequent releases keep that flag and the latest deadline. Before accepting the read-only query release, the fixture checks that the proposed observation leaves the complete durable store unchanged.

```mermaid
flowchart LR
    A["Prior release and surviving store"] --> P["Pause and check drained state"]
    P --> S["Stage one frozen release and feature"]
    S --> V["Compare previous history and new-view behavior"]
    V -->|Mismatch| R["Roll back and retain prior release"]
    R --> S
    V -->|Match| C["Commit and reopen the accepted store"]
    C --> T["Check cumulative history and frozen clients"]
    T --> A
```

The diagram shows the gate for this bounded development rehearsal. Candidate records are retained in the result history, including refused attempts. The accepted release and its durable data survive a fresh connection. Old checkout and accounting receipt behavior is checked on copies of the accepted database, along with reserve, cancel and ship calls.

## Findings

The pinned sequence accepts five releases in eight attempts. The main cumulative history records 24 public commands and reads. Ten additional regression histories exercise the old client operations on isolated copies after the five separate cold reopens. All five upgrades first refuse when the admitted-work flag is set.

| Release | Checked outcome and attempt |
| --- | --- |
| 1 | The previous 1,600-cent order keeps a total of 1,530 cents. The new policy-4 order at the same gross costs 1,450. |
| 2 | Member order 2 renews to deadline 11. Further calls return AlreadyRenewed, Closed and Missing on their respective paths. |
| 3 | A candidate that loses a renewal is refused while retaining release 2. The next candidate reports the stored tuple `(4,1650,11,Held)`. |
| 4 | A retrospective deadline edit is refused. The accepted release gives a fresh positive-tie policy-5 order the eight-tick duration and preserves the five-tick duration for zero ties. |
| 5 | A query that advances time is refused. The accepted read orders ties by ID at the same deadline and preserves the complete store. At tick 11 a replay returns `Renewed(11)` after expiring order 2. The next due query omits that order. The final horizon renewal reaches 1,010. |

The fixture stages and compares actual committed rows. Its drain uses a controlled admission flag, and it starts with a limited stock and pricing model. The sequence is public and all proposals come from the fixture. It gives no independent participant, blind evaluation, time budget or longitudinal agent acceptance measurement. Production LLMLang upgrade and concurrency guarantees remain open.

## Reproduction

Use CPython 3.12.14 and SQLite 3.53.1. The [runner](T30-LONGITUDINAL-MAINTENANCE-01/run.py) records exact source and T29 data identities in its [receipt](T30-LONGITUDINAL-MAINTENANCE-01/evidence.json). The [gzip history](T30-LONGITUDINAL-MAINTENANCE-01/generated/history.json.gz) preserves all eight release attempts, the command and read observations with complete store snapshots, and the ten client regressions.

```sh
fixture=research/language-design/RT-01/T30-LONGITUDINAL-MAINTENANCE-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The diagram was checked against the actual upgrade loop and replay fixture. Hosted rendering was not tested.
