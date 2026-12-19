# RT-04 matched issuer trust and revocation schedules

The [Linux and Cortex-M3 issuer replay](RT-04-PLATFORM-ISSUER-REPLAY.md) compared use-time policies under one assumed issuer identity. The [SQLite revocation study](RT-04-CONCURRENT-GRANT-REVOCATION-2026-11-25.md) held its root issuer fixed while changing how the effect validates ancestry. The [Stage 1 issuer criterion](../../research-management/registry/stage-1.json) asks what changes when the issuing authority and independent trust assumptions vary. This study keeps exact current ancestry validation and compares two local issuer processes under three different trust rosters.

## Fixture and matched trust choices

Each fresh SQLite WAL store starts with two live issuer records at revision 1. Its trust roster is fixed before the schedule. Authority A has a red lane, authority B has a blue lane, and the shared lane is explicitly authorized when the trust roster permits it. The lane names are logical string-component prefixes, with no interpretation as operating system paths. The holder receives a parent grant and can delegate only a narrower scope to the receiver. Grant records bind the issuer and generation. The child also binds the exact parent grant revision. The receiver can insert one synthetic completion marker only in the same transaction that validates issuer, parent and child. The experiment reuses the earlier SQLite candidate's connection and prefix rules.

| Trust roster | Authority A may grant | Authority B may grant |
| --- | --- | --- |
| Pinned A | Red and shared lanes | No lane |
| Both scoped roots | Red and shared lanes | Blue and shared lanes |
| Split lanes | Red lane | Blue lane |

The [preregistered schedules](MATCHED-ISSUERS-01/preregister.json) cross both issuing authorities and all three rosters with 13 identical phases relative to the chosen authority. Each schedules the grant, transfer and effect, even if an earlier step failed. Controls vary requested scope, place issuer withdrawal before different phases, reissue the same issuer name, revoke parent or child, or change the other issuer. A late withdrawal is ordered after the completed effect.

```mermaid
sequenceDiagram
    participant I as Assigned issuer process
    participant H as Holder process
    participant R as Receiver process
    participant S as Local SQLite store
    I->>S: Issue parent under the frozen trust roster
    H->>S: Transfer an attenuated child
    Note over I,S: The controller schedules one authority or grant update at a phase barrier
    R->>S: Check exact live ancestry and insert marker atomically
    S-->>R: Permit or refuse
    Note over R,S: After both issuers and both actors settle, inspect through a fresh reader
```

The four child processes stay live through the schedule. The two issuer roles act through distinct local channels and may only request updates for their own records in the fixture. Scope evaluation and local transactions are exercised in actual CPython and SQLite processes. The harness assigns identities and trusts the participants. It does not provide isolation among processes sharing SQLite or authenticate a production issuer. The accepted [affine-resource decision](../../../draft/adr/065-affine-resource-contracts.md) motivates explicit current authority and transfer. No production trust policy or credential type is adopted here.

## Results

All 234 decisions in 78 fresh SQLite stores match an independent finite trust and phase table. Fresh connections after actor shutdown confirm the expected authority generations and live flags, the exact transferred grant chain and all 18 expected durable markers.

| Issuer and trust roster | Grant permitted / 13 | Transfer permitted / 13 | Effect permitted / 13 |
| --- | ---: | ---: | ---: |
| A, pinned A | 11 | 9 | 4 |
| B, pinned A | 0 | 0 | 0 |
| A, both scoped roots | 11 | 9 | 4 |
| B, both scoped roots | 11 | 9 | 4 |
| A, split lanes | 10 | 8 | 3 |
| B, split lanes | 10 | 8 | 3 |

In the shared-lane control both scoped authorities complete all three operations. Pinned A allows those operations for A and refuses B at issuance. Split lanes refuses the shared request for either authority while permitting the ordinary red and blue requests through their respective issuers. All three policies refuse a grant to the other authority's exclusive lane. A valid parent can still be refused at transfer if the proposed child scope is wider, or at the marker if the target is outside the child scope.

For an admitted root, a withdrawal before transfer denies transfer, and a withdrawal after transfer but before the effect denies the effect. Reissuing the same authority name increments its revision and keeps the old issued generation in the grant records. That later authority state cannot restore the old grant. Revoking the recorded parent or child blocks the corresponding effect. Changing the other issuer permits a still-valid transfer chain to complete. Revoking the issuing root after a committed marker leaves that marker visible.

The comparison distinguishes a proposed trust roster from a live ancestry rule. A roster can deny at issue even when all paths are currently live. A current-generation check can deny later use without altering the original trust policy. These observations concern explicit barrier order and one transactional marker. An effect outside the database, simultaneous uncooperative writers, distributed trust and independent issuer authentication need separate evidence. No timing or empirical throughput is reported.

## Reproduce

Use Linux, CPython 3.12.14 and SQLite 3.53.1. The [runner](MATCHED-ISSUERS-01/check.py) checks the reused candidate at `2093c13d05c6b7728b8cc2cbdf0071aefbb1274f`. The [receipt](MATCHED-ISSUERS-01/evidence.json) retains each phase, permit/refuse decision, independent label and fresh database observation. Hash seeds 37 and 91 yield byte-identical receipts. The Mermaid source was inspected against the process and transaction order. Hosted rendering was outside local validation.

```sh
study=research/language-design/RT-04/MATCHED-ISSUERS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/issuers-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/issuers-$seed.json" || exit 1
done
```
