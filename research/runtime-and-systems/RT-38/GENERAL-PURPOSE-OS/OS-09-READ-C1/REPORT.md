# OS-09 · Versioned reads through rebinding and replacement

**os-integrated-read/c1 remains open for review.** The native broker API
and the interpreted static ELF agreed on both positioned results in
each of ten schedules. Neither returned a v2 byte on a v1 handle. In the
late case the old and new replies carried the same byte. Generation
identity was necessary to tell which completion the broker could admit.

## Execution and scope

I verified `425112ab53dcfe9a1e5e3cc9166adb43a869c7e9` at the
fetched head of PR #1098 and ran the [registered command](protocol.md#decision-controls-and-budget)
once in a clean detached checkout. Linux 6.18.64 x86-64, UID 1000,
system Python 3.13.5. The [raw archive](raw/attempts.jsonl) retains
monotonic timestamps, provenance, inputs by digest, object and process
identifiers, exchanges, raw errno values, frame bytes and cleanup.
No retries of the experiment, exclusions, paid runners or human trials.

Rows 1–10 use two single-threaded Python clients of the native broker
API. Rows 11–20 use two single-threaded processes interpreting the
[frozen ELF](reader.hex) with the [fixed instruction subset](client.py).
Both use private Linux files, pipes, real server processes and memfd
slots. The [broker](host.py) implements the fault and authority policies.
For example, purge truncates the old private inode and revocation
withdraws broker permission. Linux did not revoke those open descriptors.

Row 21 alone runs two copies of the unchanged 4,224-byte ELF directly
on Linux. Its SHA-256 is
`6a6391b6c50705b5d1cdcb6d2c319577253fa1fe02fd638ebe7da7672a0a24d1`.
Only the new private temporary executable received mode 0700. This pair
tests normal rebinding, without fault injection or syscall interception.
No direct Linux fault matrix or general binary compatibility follows.

## Criterion-to-evidence mapping

The [registered test](../../../../research-management/registry/stage-6.json)
requires the versioned read matrix for both clients against a separate
reference store. The [independent checker](check.py) specifies literal
v1 and v2 bytes, the accepted request set and allowed outcomes without
importing the clients, server or broker. Row numbers are one-based.
The [client-side reconstruction](clients.txt) confirms the following
positioned results in both profiles.

| Native / ELF | Schedule | q0 at 0 | q1 at 2 | Trace evidence |
| --- | --- | --- | --- | --- |
| 1 / 11 | Normal | A | C | Both queued before rebinding |
| 2 / 12 | Early exit | A | C | Generation 41 exited before publication, 42 completed |
| 3 / 13 | Late reply | A | C | Generation 41 q0 dropped as STALE |
| 4 / 14 | Purge | −5 | −5 | LOST, v1 size zero |
| 5 / 15 | Revocation | −5 | −5 | REVOKED, read permission withdrawn |
| 6 / 16 | Failed restoration | −5 | −5 | Missing route errno 2, RESTORE_FAILED |
| 7 / 17 | Cancellation | −125 | C | Accepted q0 cancelled, subsequent packet dropped |
| 8 / 18 | Full queue | A | −11 | q1 refused before any slot grant |
| 9 / 19 | Reverse | A | C | q1 published and settled before q0 |
| 10 / 20 | Repeated exit | −5 | −5 | Both generations exited, one restart exhausted |

**Identity, rights and position.** In each matrix trace the two old
read-only opens had IDs 10 and 11 on one v1 inode. Requests bound q0
and q1 to those IDs, version 1, right R, length one and explicit offsets
0 and 2. Submission and disposition positions stayed at 1 after reading
A. The following sequential read returned B or the registered −EIO
when service was lost. New read-only opens 20 and 21 used the different
v2 inode and read XYZ. The ELF duplicate shared the original position
and a read after closing the original returned −EBADF (−9).

**Late data and cancellation.** Row 13 illustrates why checking data
alone would miss a stale completion. Events 15–16 queued both requests,
17 changed the binding, and 18 captured A from generation 41. Events
22–24 requeued both on 42 and dropped the old packet. The new server
published A and C at events 25 and 27. Only those packets were accepted.

```mermaid
sequenceDiagram
    participant S as Server 41
    participant H as Broker
    participant R as Server 42
    participant C as Clients
    S->>H: q0 A held after rebinding
    Note over H: Reap 41 and requeue q0 and q1
    H->>R: Original v1 requests
    Note over H: Drop held q0 as stale
    R->>H: q0 A and q1 C
    Note over H: Reap 42 and release both slots
    H->>C: One settlement each
```

**Admission and settlement.** Per profile, 19 of 20 submissions were
admitted. Ten returned one byte, eight returned −EIO and one returned
−ECANCELED. The separate −EAGAIN refusal consumed no frame. Across both
profiles, 24 publications yielded 20 admitted packets and four discarded
packets, two stale and two cancelled. All 38 leased slots were released
after their server processes exited. Every matrix balance recorded zero
pending entries, slots, unconsumed results and live client handles.
All 21 cleanup receipts show temporary directory removal, zero owned
descriptors and zero live children. Of 68 children, 14 injected server
exits returned 41 and the remaining 54 returned zero.

**Direct Linux control.** Both 32-byte barriers preceded rebinding.
The final 96-byte records matched the interpreted normal case byte for
byte. Their first eight bytes were hex `4141420058595a00` and
`4143420058595a00`. Both signed return vectors were
`3 4 1 1 1 0 -9 0 3 3 0` in [protocol order](protocol.md#clients-and-scope).

## Audit and decision

The [frozen check](raw/check.jsonl) accepted 21/21 traces and rejected
34/34 mutations. [Host and checker](raw/exits.txt) and [wrapper](raw/timeout-exit.txt)
exited zero with [empty stderr](raw/errors.txt). Replaying only the
checker on the copied archive returned [zero](raw/audit.exit) with
[empty stderr](raw/audit.stderr) and [byte-identical output](raw/audit.jsonl).
The post-run [decoder](derive.py) separately compared the native replies,
ELF buffers and signed returns, broker dispositions and frame IDs.

Set REPORT to this report's absolute directory. In the matching
environment from the protocol checkout's study directory run only the
following to reproduce the archive checks.

```sh
export OS09_READ_PROTOCOL=425112ab53dcfe9a1e5e3cc9166adb43a869c7e9
OUT="$(mktemp -d)"
/usr/bin/python3 -B check.py "$REPORT/raw/attempts.jsonl" > "$OUT/check" 2> "$OUT/err" &&
cmp "$OUT/check" "$REPORT/raw/audit.jsonl" &&
cmp "$OUT/err" "$REPORT/raw/audit.stderr" &&
/usr/bin/python3 -B "$REPORT/derive.py" | cmp - "$REPORT/clients.txt"
```

All registered host predictions held. Retain the original open identity
and check generation and pending status before accepting a reply in
this design. One execution per schedule provides no timing ranking.
The checker trusts host recording. The interpreter and broker are part
of the tested implementation. Review must decide whether this client
scope suffices for c1. The admitted LLMLang kernel and upstream control,
change costs and independent revalidation remain unavailable under c2.
