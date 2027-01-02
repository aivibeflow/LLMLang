# RT-38 OS-06 · Acknowledgement and effect counts after one retry

**os-recovery/c2 remains open.** With the first reply withheld, both
retrying clients received confirmation on the second attempt. The service
with a key cache incremented the private Linux counter once. The blind
control incremented it twice. A caller that limits retries still needs a
way to distinguish acknowledgement from the number of effects.

## Execution and evidence

I verified `c0e67fbbdd0e0b950279cf42067fa94d5c251802` at the head
of PR #1098 and ran the [registered command](protocol.md#command-after-publication)
once in a clean detached checkout. The six ordered [inputs](fixture.json)
ran on Linux 6.18.64 under UID 1000 with system Python 3.13.5. The
[raw output](raw/attempts.jsonl) binds every trace to that revision,
the interpreter digest and six input hashes. There were no changes or
additional runs. The relay suppressed selected pipe messages locally.
No network fault was injected.

Each row used a new client, service and eventfd. Only the service child
inherited the counter. The parent read it after reaping both processes.
Each delivered operation requested an increment of one for key K7.
The first nonblocking read reports total increments, with EAGAIN denoting
zero. Every second read returned EAGAIN. This measures effects independently
of the ACK and the service's write or cache diagnostic.

## Six observed traces

The final number in each client result counts reissues. A request loss
prevents delivery. A reply loss hides the service response from the client.
Pass forwards the acknowledgement.

| Row | Policy | Relay sequence | Service responses | Client result | Effects |
| --- | --- | --- | --- | --- | ---: |
| 1 | refuse | reply loss | WROTE | AMBIGUOUS NO_REPLAY 0 | 1 |
| 2 | refuse | request loss | none | AMBIGUOUS NO_REPLAY 0 | 0 |
| 3 | keyed | reply loss, pass | WROTE, CACHED | CONFIRMED 1 | 1 |
| 4 | keyed | request loss, pass | WROTE | CONFIRMED 1 | 1 |
| 5 | keyed | reply loss twice | WROTE, CACHED | AMBIGUOUS EXHAUSTED 1 | 1 |
| 6 | blind | reply loss, pass | WROTE, WROTE | CONFIRMED 1 | 2 |

The diagram groups observed outcomes by what the client could report.
The same terminal result can correspond to different counter readings.

```mermaid
flowchart LR
  A[Ambiguous without replay] -->|Row 2| Z[Zero effects]
  A -->|Row 1| O[One effect]
  B[Ambiguous after retry] -->|Row 5| O
  C[Confirmed after retry] -->|Rows 3 and 4| O
  C -->|Row 6| D[Two effects]
```

Refusal avoided replay in rows 1 and 2 but left the lost request unserved
in row 2. Reissuing with the same key recovered the missing delivery in
row 4 and avoided a second write in row 3. Row 5 reached the retry limit
without a third call. The service had already written once, yet neither
reply reached the client. The duplicate in row 6 was the planned positive
control for detecting an extra effect.

## Settlement and archive audit

Ten client calls included four reissues. Eight calls reached a service.
All 12 children exited zero with no trailing output. The parent recorded
closed descriptors for all 24 pipe ends it owned and all six eventfds.
The [host and checker exits](raw/exits.txt) and [timeout exit](raw/timeout-exit.txt)
were zero with [empty combined stderr](raw/errors.txt).

The [independent ledger](check.py) accepted 6/6 traces and rejected 21/21
[mutations](raw/check.jsonl). Running only the checker against the copied
archive in the same checkout yielded [identical stdout](raw/audit.jsonl),
[empty stderr](raw/audit.stderr) and [exit zero](raw/audit.exit). For a
read-only evidence replay, set RAW to the absolute path of this report's
raw directory. From the study directory at the protocol revision in the
same environment run the following with a writable temporary directory.

```sh
export OS06_RETRY_PROTOCOL=c0e67fbbdd0e0b950279cf42067fa94d5c251802
OUT="$(mktemp -d)"
/usr/bin/python3 -B check.py "$RAW/attempts.jsonl" > "$OUT/check.jsonl" 2> "$OUT/stderr" &&
cmp "$OUT/check.jsonl" "$RAW/audit.jsonl" &&
cmp "$OUT/stderr" "$RAW/audit.stderr"
```

## Limits and next test

The checker trusts the host's recording. Each schedule ran once. The cache
survived for one serial service process, and the counter exposes only the
aggregate for a single key. These observations cannot establish durable
deduplication, independent writer fencing, kernel correctness or LLMLang
and seL4 integration. Both c1 and c2 remain open. A follow-up should
interrupt the service between increment and cache insertion, then check
whether a replacement reports unresolved state without blindly replaying.
