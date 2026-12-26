# RT-38 OS-06 · Recovery through a journal, standby or planned transfer

**os-recovery/c1 · partial evidence.** One journal intent corresponded
to two possible device states. The lagging standby missed a record even
after the source had acknowledged it. A cooperating source transferred
the exact settled prefix at all three planned pauses. Only that last
policy had a live source available to explain the state during handoff.

## Registration and execution

Before execution the fetched refs `refs/pull/1098/head` and
`refs/heads/research/registry-completion-wave-1` both resolved to
`f77edba14161241ce9e795c58141020c438a3796`. Both ancestry checks passed.
The detached checkout at that SHA was clean, tree
`9e66e04c192fba6780e43c676a932e54f1309bbf`.
The [registered commands](protocol.md#one-run-after-publication) ran
once on Linux 6.18.64 with /usr/bin/python3 3.13.5, UID 1000.
The [fixture](fixture.json) used nine cases and 18 child processes,
two seconds per explicit exit wait and 30 seconds overall. No retries,
unexpected exits or timeouts occurred.

The [parent](host.py) kept separate memory files for the synthetic
device and journal. It recorded pipe traffic, child identities, exit
codes and both byte sequences after each generation. The [workers](worker.py)
never consulted device contents. The successor received the same two
queries after source exit, exact replay 03:C then conflicting 03:X.

## Fresh observations

The [nine traces](raw/attempts.jsonl) are in policy and cut order.
Before means two records and two replies. After means three records
but only two replies. Replied means three records and three replies.
The journal and standby sources exited abruptly with statuses 41, 42
and 43 respectively by cut. All three planned transfers used a normal
source exit of zero. Every successor exited zero.

Rollback is the number of device records at source exit minus the
restored counter before replay. It measures missing state in the
successor. No existing device record disappeared.

| Policy | Cut | Restored | Rollback | 03:C | 03:X | Final device records |
|---|---|---:|---:|---|---|---:|
| Journal | Before | 2 | 0 | AMBIGUOUS | AMBIGUOUS | 2 |
| Journal | After | 2 | 1 | AMBIGUOUS | AMBIGUOUS | 3 |
| Journal | Replied | 3 | 0 | RETAINED | CONFLICT | 3 |
| Standby | Before | 2 | 0 | AMBIGUOUS | AMBIGUOUS | 2 |
| Standby | After | 2 | 1 | AMBIGUOUS | AMBIGUOUS | 3 |
| Standby | Replied | 2 | 1 | AMBIGUOUS | AMBIGUOUS | 3 |
| Planned migration | Before | 2 | 0 | APPLIED | CONFLICT | 3 |
| Planned migration | After | 3 | 0 | RETAINED | CONFLICT | 3 |
| Planned migration | Replied | 3 | 0 | RETAINED | CONFLICT | 3 |

Only the planned pause before the third append led to a new record
during replay. No final snapshot contained a duplicate ID or 03:X.
Five cases refused both queries. In two of those cases the restored
counter happened to equal the device count, yet the successor lacked
the information to decide whether the third operation had taken effect.

```mermaid
flowchart LR
    B[Before append · two records] --> J[Third intent without commit]
    A[After append · three records] --> J
    J --> U[Replay ambiguous]
    R[After third reply] --> C[Journal has third commit]
    R --> S[Standby has two staged records]
    C --> T[Replay retained]
    S --> U
```

The journal stored the same unfinished intent at the first two cuts.
The standby received the preceding operation only when the next began.
That deliberate lag explains why a published reply could outpace the
replica. An LLMLang service requiring standby recovery of acknowledged
effects would need a different acknowledgement policy or reconciliation
with the resource. Planned migration stopped the source and staged its
state before a normal exit. It gives no evidence for crash recovery
during transfer.

## Historical context only

The earlier [append archive](../OS-06-APPEND-C1/raw/attempts.jsonl)
at `69c5b10b0eddb4d1e8696b52f7fb1595e24cf2c1` used Python 3.12.16.
The offline audit verified its registered digest, policy and cut roster,
initial bytes and acknowledgements. Cells give restored count, rollback
and verdict for 03:C. These descriptive rows remain a separate series.

| Earlier policy | Before | After | Replied |
|---|---|---|---|
| Cold | 0 / 2 / AMBIGUOUS | 0 / 3 / AMBIGUOUS | 0 / 3 / AMBIGUOUS |
| Checkpoint | 1 / 1 / AMBIGUOUS | 1 / 2 / AMBIGUOUS | 1 / 2 / AMBIGUOUS |
| Device reconstruction | 2 / 0 / APPLIED | 3 / 0 / RETAINED | 3 / 0 / RETAINED |

The [earlier reconstruction](../OS-06-APPEND-C1/REPORT.md) could inspect
the device itself. The current policies used separate information.
No pooled estimate or timing comparison follows from these runs.

## Evidence checks and limits

The [independent ledger](check.py) accepted all nine ordered histories
and rejected [15 of 15 mutations](raw/check.jsonl) at their prescribed
positions. [Host and checker](raw/exits.txt) both exited zero, the
[wrapper](raw/timeout-exit.txt) returned zero and [stderr](raw/errors.txt)
was empty. The ledger shares [input identification](pin.py), Python
and the parent's observations with the producer.

From this directory use `sha256sum -c archive.sha256` and
`/usr/bin/python3 -B audit.py`. The [offline audit](audit.py) derives
known records from commits or staging receipts and recomputes decisions
and rollback against device snapshots. It agreed with the tables.
It cannot observe transient writes between snapshots.

Both criteria remain open. Device descriptors were inherited. Promotion
followed source exit by protocol, without resource-enforced fencing.
The parent retained the memory files. No physical persistence, power
loss, LLMLang implementation or seL4 proof was tested. Next test failed
migration before publication and rollback to a quiescent source, then
stale writers, stalls, restoration timing and resource settlement.
