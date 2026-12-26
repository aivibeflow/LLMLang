# OS-06 · Six recovery policies at one acknowledged boundary

**os-recovery/c1 remains open for review.** Reconstruction, journal
replay and planned migration recovered the full state on both subjects.
Cold restart lost all three operations from service state. The checkpoint
and lagging replica lost two and one respectively. The sampled register
and bytes already delivered to the terminal peer remained intact in
every case. For a future LLMLang service, using an older cursor as
permission to resend would risk repeating output the peer already saw.

## Registration and execution

I verified that `fadb5d2f63e0fc5f3f66b580fc969eb9fce96d03`
was the fetched head of PR #1098. I ran the [registered command](protocol.md#single-run-after-publication)
once in a clean detached checkout on Linux 6.18.64, UID 1000, system
Python 3.13.5. Each [raw row](raw/attempts.jsonl) records the revision,
binary and six input hashes, requests, replies, endpoint bytes, recovery
store snapshots, statuses and descriptor checks. All 12 cells used the
same [fixture](fixture.json) and [worker implementation](worker.py).
There were 36 source operations, 26 private children, two expected
incompatible imports, no exclusions or repeat runs and no paid runner.
Earlier unmatched studies contribute no observations to this comparison.

## Criterion-to-evidence mapping

The [registered c1 test](../../../../research-management/registry/stage-6.json)
reads “Compare cold restart, reconstruction, checkpoint, journal, replica
and planned migration on a counter and a device operation. Reconstruct
retained state and rollback from independent logs.”

The row pairs below refer to one-based lines of the raw archive. Each
cell stopped after three acknowledged operations and three corresponding
observations. The missing column counts operations absent from successor
state in **each** subject. The two subjects use separate units.

| Policy and raw rows | Counter retained | Counter rollback | PTY cursor retained (bytes) | PTY rollback (bytes) | Missing | Recovery evidence |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Cold restart 1, 7 | 0 | 18 | 0 | 13 | 3 | Target started without a recovery descriptor. |
| Reconstruction 2, 8 | 18 | 0 | 13 | 0 | 0 | Target read the final register or the receiver's complete spool. |
| Checkpoint 3, 9 | 2 | 16 | 3 | 10 | 2 | Store kept the first snapshot, v1:2 or v1:3. |
| Journal 4, 10 | 18 | 0 | 13 | 0 | 0 | The separate log contained ordered deltas 2, 5, 11 or 3, 6, 4. |
| Replica 5, 11 | 7 | 11 | 9 | 4 | 1 | The same live standby acknowledged two deltas. The supervisor withheld the third. |
| Planned migration 6, 12 | 18 | 0 | 13 | 0 | 0 | The source resumed after rejection and exported again before compatible staging. |

**Counter evidence.** The parent's four little-endian samples of each
eight-byte memfd register decode to 0, 2, 7 and 18. Both boundary and
final readbacks equal 18 in all six cells.

**Device evidence.** Each cell allocated a new private Linux
pseudoterminal. The slave passed the character-device and terminal checks
with output processing off. Reads from the master returned hex
`41580a`, `627261766f0a` and `5a39210a`. The cumulative byte positions
were 0, 3, 9 and 13. All six final spools matched the concatenated
bytes with no extra readable output at the final check. The surviving
receiver provided the spool. The PTY offered no historical replay.

**Independent reconstruction.** The [frozen checker](check.py) tested
each designated prefix against parent samples or peer bytes, validated
the target's typed ACTIVE record and checked its read-only NEXT reply.
A separate [post-run cross-check](derive.py) locates the observed ACTIVE
value in the measured history without a policy table or source ACKs.
Rollback equals the last observed value minus ACTIVE. The number of
subsequent entries gives missing operations. NEXT minus seven agreed
with ACTIVE in every row. See the [derived table](table.txt).

The diagram follows row 11. The final four bytes reached the receiver
even though the promoted standby held only the first nine.

```mermaid
flowchart LR
    A[Three PTY writes] --> B[Master reads 3 then 6 then 4 bytes]
    B --> C[Receiver retains 13 bytes]
    A --> D[Two deltas delivered to standby]
    D --> E[Promoted cursor 9]
    C --> F[Cursor rollback 4 bytes]
    E --> F
```

## Lifecycle and checks

Ten sources exited with status 41 at the settled boundary. In each
planned migration the first v2 candidate rejected a v1 scalar and exited
65. The old process resumed at 18 or 13, quiesced again and supplied the
same value. The supervisor converted that export to typed JSON. Only
after the next candidate staged it and the old source retired with zero
status did the supervisor publish the target. This checks return of
control to the old version during a planned update. All twelve published
targets exited zero. The archive records no unread worker output and
successful closure checks on 52 parent control ends and 36 further
parent descriptors.

The [original check](raw/check.jsonl) accepted 12/12 cells and rejected
29/29 mutations, including same-size PTY corruption and an altered
retained value. [Host and checker exits](raw/exits.txt) and the
[wrapper exit](raw/timeout-exit.txt) were zero with [empty stderr](raw/errors.txt).
The [archive-only check](raw/audit.jsonl) matched byte for byte with
[exit zero](raw/audit.exit) and [empty stderr](raw/audit.stderr).

For offline replay set REPORT to this report's absolute directory.
From the study directory at the protocol SHA in the matching environment
run the following without launching any service.

```sh
export OS06_MATCHED_PROTOCOL=fadb5d2f63e0fc5f3f66b580fc969eb9fce96d03
OUT="$(mktemp -d)"
/usr/bin/python3 -B check.py "$REPORT/raw/attempts.jsonl" > "$OUT/check" 2> "$OUT/err" &&
cmp "$OUT/check" "$REPORT/raw/audit.jsonl" &&
cmp "$OUT/err" "$REPORT/raw/audit.stderr" &&
/usr/bin/python3 -B "$REPORT/derive.py" | cmp - "$REPORT/table.txt"
```

## Review boundary

All six policies met their predeclared points on both subjects, including
the deliberately lossy policies. The comparison covers one schedule per
cell and two fixture schemas in one revision. No ranking over other cuts
or failure probabilities follows. The parent survived, and the checker
trusts its records. The reconstruction descriptor was writable. Snapshots
cannot exclude transient changes. The successor answered a query without
performing a fresh device write. Hardware, power-loss persistence,
concurrent fencing and LLMLang/seL4 behavior remain outside scope.
Independent review can now assess c1 at this boundary. The [c2 verdict](../OS-06-GAP-C2/C2-REVIEW.md)
is unchanged.
