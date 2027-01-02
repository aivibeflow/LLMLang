# OS-06-GAP-C2 · Service restoration with an unresolved prior effect

**os-recovery/c2 remains open for independent review.** In all five
Linux process pairs the replacement acknowledged fresh work and the
separate ledger contained exactly one fresh record. In four pairs the
caller still had no conclusive answer about the original request. The
ledger showed that three of those four requests had taken effect.

## Execution

I verified that `ee32cc11b15fea20464b47e2c35fa6a02d0aafe0`
was the fetched head of PR #1098 and executed the [registered command](protocol.md#execution-only-after-publication)
once in a clean detached checkout. The [five ordered inputs](fixture.json)
ran under Linux 6.18.64, UID 1000, system Python 3.13.5. Each [raw row](raw/attempts.jsonl)
includes the revision, interpreter digest, six input hashes, process IDs,
monotonic timestamps, exchanges, return codes and pipe bytes. No amendment,
excluded case, replacement run, paid runner or human evaluation occurred.

## Direct observations

Each row used a fresh private pipe. K7@1 denotes the original operation
written by generation 1. B8@2 denotes new work written by generation 2.
Records are LF terminated. Only the supervisor held the read end. It
drained the pipe after reaping both workers and closing its writer.

| Row and cut | Primary / replacement status | K7 outcome | Full ledger order | Detection ns | Restoration ns |
| --- | --- | --- | --- | ---: | ---: |
| 1 before | 41 / 0 | AMBIGUOUS | B8@2 | 1,307,093 | 24,681,021 |
| 2 gap | 41 / 0 | AMBIGUOUS | K7@1, B8@2 | 2,728,309 | 34,948,561 |
| 3 cached | 41 / 0 | AMBIGUOUS | K7@1, B8@2 | 579,192 | 22,543,980 |
| 4 published | 41 / 0 | CONFIRMED | K7@1, B8@2 | 521,439 | 22,243,222 |
| 5 blocked | −15 / 0 | AMBIGUOUS | K7@1, B8@2 | 100,449,546 | 27,692,791 |

The diagram follows rows 1 and 2. The successor saw identical requests
and had no access to the differing ledger contents. Refusing to replay
avoided a duplicate in row 2 and left K7 unexecuted in row 1.

```mermaid
flowchart LR
    A[Exit before write] -->|No K7| C[EOF without ACK]
    B[Write then exit before cache] -->|One K7| C
    C --> D[Reap and replace]
    D --> E[Reject stale ADD]
    E --> F[Report K7 ambiguous]
    F --> G[Write and confirm B8]
    G --> H[Drain original and fresh effects]
```

Detection spans the trigger before GO through the EOF or deadline decision.
It includes work before exit and any reply. Restoration spans that decision
through receipt of ACK B8, including retirement, replacement startup,
stale rejection and any resolution query. Final settlement and readback
followed the endpoint. One schedule per cut gives no latency distribution
or ranking. The blocked interval includes a configured 100 ms wait.

## Criterion-to-evidence review

The registered test in [stage 6](../../../../research-management/registry/stage-6.json)
is “Inject failures before and after effects and replies, stalled progress
and stale generations. Check retry limits, ambiguous outcomes, service
recovery time and resource settlement against a separate effect ledger.”

The following map uses one-based rows and event positions in
[attempts.jsonl](raw/attempts.jsonl). The [checker](check.py) verifies
each transcript and independently reconstructs intervals and ledger bytes.

| Obligation | Evidence and bounded conclusion |
| --- | --- |
| Effect and reply boundaries | Rows 1–3 event 6 is EOF. Event 21 records no K7 in row 1 and one K7 in rows 2–3. Row 4 events 6–7 show ACK K7 then EOF, and event 19 preserves K7. The gap and cached cuts follow [worker program order](worker.py). No postmortem memory inspection was made. |
| Stalled progress | Row 5 events 6–10 show BUSY, arming, deadline after 100,332,155 ns, SIGTERM to fixture PID 63 only and return −15. Event 23 includes the original effect. |
| Stale generation | The primary echoed ADD 1 K7 at event 3. After reaping it the supervisor submitted that line to generation 2. Rows 1–3 event 12, row 4 event 13 and row 5 event 14 return STALE. Zero stale admissions, zero K7@2 writes and zero duplicate records within a case. |
| Retry limits and uncertainty | Rows 1–3 events 13–16 and row 5 events 15–18 show one read-only RESOLVE, AMBIGUOUS and a local limit of one. Four second queries were withheld. Row 4 event 14 retains confirmation with zero queries. No uncertain ADD was retried as a new generation. Actual re-execution under a surviving cache is separate [retry evidence](../OS-06-RETRY-C2/REPORT.md). |
| Recovery time and effect | Subtract trigger from decision and decision from ACK B8 at events 18, 18, 18, 16 and 20 respectively. All five fresh acknowledgements have exactly one B8@2 in their row. No acknowledged effect was missing. |
| Resource settlement | Each row has two settled events with empty residual output and both parent pipe descriptors closed. Ten children reaped, 20 control ends and ten ledger ends checked closed via EBADF. Every old worker settled before the next start. |

These traces cover the listed obligations for the registered serial host
fixture. The scope question for review is whether bounded resolution plus
the separate actual retry evidence suffices for the retry clause. The
experiments do not share a process lifetime or a timing sample. Both
criteria remain open. For an LLMLang service with only volatile knowledge,
preserve uncertainty across replacement. Automatic replay would need
stronger evidence coupling the operation key to its effect.

## Archive verification and limits

The [checker output](raw/check.jsonl) accepted 5/5 traces and explicitly
rejected 26/26 mutations. [Host and checker](raw/exits.txt) and
[timeout wrapper](raw/timeout-exit.txt) exited zero with [empty stderr](raw/errors.txt).
Running only the checker on the copied archive produced [byte-identical output](raw/audit.jsonl),
[empty stderr](raw/audit.stderr) and [exit zero](raw/audit.exit).
For verification set RAW to the absolute path of this report's raw
directory. From the study directory at the protocol commit with matching
environment run only the following.

```sh
export OS06_GAP_PROTOCOL=ee32cc11b15fea20464b47e2c35fa6a02d0aafe0
OUT="$(mktemp -d)"
/usr/bin/python3 -B check.py "$RAW/attempts.jsonl" > "$OUT/check.jsonl" 2> "$OUT/stderr" &&
cmp "$OUT/check.jsonl" "$RAW/audit.jsonl" &&
cmp "$OUT/stderr" "$RAW/audit.stderr"
```

The host supplies the observations. The pipe write itself is the effect.
No persistent device, concurrent writer fencing, LLMLang runtime or seL4
kernel guarantee follows. Any broader replay claim needs a separate test
of an effect-coupled key across replacement.
