# RT-38 OS-06 · A responsive worker can stop making progress

**os-recovery/c2 remains open.** The Linux supervisor recovered one pending
request in each of two interrupted cases. One worker exited successfully
without finishing the request. Another answered both heartbeat probes while
reporting zero progress. Neither exit status alone nor a responsive pipe
established completion. A candidate LLMLang supervisor would need a separate
completion signal to make this distinction.

## Registration and execution

I verified PR #1098 contained `0cdfd28466c85e5610f8a6063fdde0a8e67b38f2`
and ran the [registered command](protocol.md#single-execution-after-publication)
once in a clean detached checkout there. The initial checkout ran out of space
before execution. After relocating an older worktree I verified the entire
tree against the published commit. No protocol changes or extra attempts
were needed. Linux 6.18.64, UID 1000, /usr/bin/python3 3.13.5. Each
[raw trace](raw/attempts.jsonl) includes the revision, binary digest,
six input hashes, host monotonic timestamps, pipe exchanges, process
statuses and memory file readbacks.

## Observations

All three scheduled cases matched. Times below are nanoseconds. Watch time
runs from arming select to decision. Detection starts just before GO and
ends at the decision, including the first heartbeat for stall. Restoration
starts at that decision and ends at the first APPLIED readback. It includes
retirement, rejection of the delayed message and replacement startup.
Normal trigger to readback took 155,126 ns with no recovery. The final
worker cleanup occurs after readback.

| Case | Decision | Watch | Detection | Restoration | Child return codes in order | Reissues |
| --- | --- | ---: | ---: | ---: | --- | ---: |
| complete | DONE | 98,362 | — | — | 0 | 0 |
| exit | EOF | 4,658,227 | 4,672,028 | 18,800,435 | 0, 0 | 1 |
| stall | deadline | 50,172,297 | 50,262,151 | 27,939,952 | −15, 0 | 1 |

The diagram follows the stall trace. The configured 50 ms wait accounts
for most of detection. The second heartbeat occurred during restoration.

```mermaid
sequenceDiagram
    participant A as Worker 59
    participant S as Supervisor
    participant B as Worker 60
    participant L as Private ledger
    A->>S: Proposal 1 held
    S->>A: GO and PING
    A->>S: PONG 1 0
    Note over S: Watch expires, detection ends
    S->>A: PING
    A->>S: PONG 1 0
    S->>A: SIGTERM
    Note over S: Reap 59, advance generation, reject proposal 1
    L-->>S: Empty readback
    S->>B: Reissue 07 K
    B->>S: Proposal 2
    S->>B: GO
    B->>S: DONE
    S->>L: Apply proposal 2
    L-->>S: One line, restoration ends
```

Only fixture child 59 received SIGTERM. The supervisor reaped all five
children, found no unread output and observed EBADF on ten closed parent
pipe descriptors and three closed ledger descriptors. In both recoveries
the original proposal was refused against an empty ledger before successor
startup. This isolates generation checking from duplicate suppression.
The final readbacks each contained exactly one LF-terminated line,
`1 07:K` for normal completion and `2 07:K` for each replacement.

## Audit and limits

The [independent transcript checker](check.py) accepted the full roster
and rejected [18 of 18 mutations](raw/check.jsonl). [Host and checker](raw/exits.txt)
and [timeout wrapper](raw/timeout-exit.txt) returned zero with [empty stderr](raw/errors.txt).
I ran the checker alone on the copied archive in the same pinned checkout.
Its [output](raw/audit.jsonl) matched byte for byte with [exit zero](raw/audit.exit)
and [empty stderr](raw/audit.stderr). To verify, set RAW to the absolute path
of this report's raw directory. From the study directory at the protocol
commit in the matching environment run only the following.

```sh
export OS06_PROGRESS_PROTOCOL=0cdfd28466c85e5610f8a6063fdde0a8e67b38f2
/usr/bin/python3 -B check.py "$RAW/attempts.jsonl" > "$OUTSIDE_REPO/audit.jsonl" &&
cmp "$OUTSIDE_REPO/audit.jsonl" "$RAW/check.jsonl"
```

Use an existing writable temporary directory for OUTSIDE_REPO. The checker
reconstructs all times and expected bytes from supervisor records. It cannot
attest those records independently of the host. One observation per case
includes scheduling overhead and gives no latency distribution. The
supervisor was the sole writer. Delayed proposals exercise a local check
with cooperative workers and volatile memory. Independent writer fencing,
persistence, kernel behavior and LLMLang/seL4 integration remain untested.
Both c1 and c2 stay open. Next, exhaust the single reissue after an
uncertain effect and check the caller's ambiguity result against the ledger.
