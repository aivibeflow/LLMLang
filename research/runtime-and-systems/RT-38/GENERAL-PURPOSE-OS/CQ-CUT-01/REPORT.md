# RT-38 OS-03 · Recovery after publishing replies without signalling

**CQ-CUT-01 · os-async-ipc/c1 · 2026-12-26**

**Both executions preserved all committed replies.** When the worker
exited after 65 of 128 publications and before any signal, the consumer
delivered the cancellation and 64 successes from the ring. It retired
only the other 63 requests as peer-dead. The registered comparison passed.
Keep c1 open pending independent review. The c2 hardware comparison remains
open. No architecture decision follows.

## Registration and method

The fetched PR #1098 head before collection was
`e986e0fe942b59acb555893887de955902fc86b4`. The [protocol](protocol.md),
[cases](cases.json), [host](host.py) and [independent ledger](audit.py)
matched the prepared patch ID `2d68ad78fd15db2f757e4d56b3e91138bc38f543`.
Two clean detached worktrees ran that revision with the pinned
/usr/bin/python3 3.13.5 on Linux 6.18.64 x86_64. No amendments, retries,
exclusions or missing rows. Each row used a fresh child, a private Unix
socket pair, anonymous shared ring, eventfd and one memfd per admission.
No unrelated process or host permissions were changed.

The parent reserved capacity before transferring readers. At the gate
the worker had published a specified descending prefix and closed those
readers. The parent observed the live worker, empty bell, pending readers
and full reservation ledger. It then let the worker signal or exit with
code 23. A socket EOF and matching waitpid status permitted recovery of
the unpublished complement. The earlier [lease study](../CQ-LEASE-01/REPORT.md)
covered death with an empty ring. The [wake study](../CQ-WAKE-01/REPORT.md)
covered sleep placement and the omitted recheck control.

## Paired observations

The [first](raw/first.jsonl) and [clean](raw/clean.jsonl) runs agreed on
every row. Counts below are **per run**. The line ranges refer to both
JSONL files. Within each range the records are offers, acknowledgment,
cut, wake, settlement and final inventory.

| Row and lines | Admitted | Published | Bell value | Success | Cancelled | Peer-dead | Final cursor |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| burst 2–7 | 100 | 100 | 1 | 99 | 1 | 0 | 98 |
| coalesce 8–13 | 128 | 128 | 3 | 127 | 1 | 0 | 126 |
| before 14–19 | 128 | 0 | empty | 0 | 0 | 128 | 254 |
| one 20–25 | 128 | 1 | empty | 0 | 1 | 127 | 255 |
| split 26–31 | 128 | 65 | empty | 64 | 1 | 63 | 63 |
| all 32–37 | 128 | 128 | empty | 127 | 1 | 0 | 126 |
| Total | 740 | 422 | | 417 | 5 | 318 | |

## Exact c1 evidence

> Replay reordered replies, coalesced notifications, wraparound, queue saturation, cancellation and peer death against a separate operation model. Check terminal outcomes, authority transfer and buffer lifetime.

- **Reordering and wraparound.** Published IDs descended from N.
  The ledger reconstructed every physical slot from rank, starting at
  slot 126 with cursor 254. Both byte cursors wrapped in four rows.
  All six rings finished with zeroed slots and equal head and tail.
- **Coalescing and saturation.** In lines 10–12 three eventfd writes
  yielded one read of 3 followed by EAGAIN. The consumer drained 128
  slots. In lines 4–6 one signal covered 100 records. Each run refused
  all six duplicate offers and all 15 expected full-queue offers, five
  at admission, five after the cancellation acknowledgment and five
  after publication. The coalesce and all rows filled every physical slot.
- **Cancellation.** The first cancellation in each batch retained all
  credits at acknowledgment. The five published early cancellations
  survived settlement. In the before row no reply had been published,
  so the acknowledged request ended peer-dead. All four late cancellations
  preserved the existing successful result.
- **Peer death and terminal outcomes.** Each of four interrupted rows
  observed peer mask 17, EOF, raw wait status 5888 for the matching PID
  and two EAGAIN reads. Each live worker exited 0 after settlement.
  In [first](raw/first.jsonl#L30) and [clean](raw/clean.jsonl#L30)
  split settlement, IDs 128 through 64 came from the ring and IDs
  1 through 63 from recovery. Every admission settled once. All six
  stale-generation and six duplicate settlement attempts were ignored.
- **Authority and lifetime.** All 740 SCM_RIGHTS grants per run matched
  the original device, inode, size and marker. The worker observed
  O_RDONLY and EBADF on attempted writes. All sender copies closed.
  For the 422 publications the worker checked the marker and closed
  the reader before publishing. The 318 uncommitted readers remained
  observable at the cuts and were retired through process exit.
  The supervisor rewrote and read back every owner marker at settlement,
  then closed it. Each batch restored the original descriptor inventory
  of 0, 1 and 2.

## Independent check, cost and limits

The ledger constructs the expected images and outcomes from the frozen
roster using absolute slot positions and sets of published and remaining
IDs. It imports no host logic. The [audit result](raw/audit.json)
records both stream hashes and 20 rejected first-trace mutations covering
roster, identity, authorization, refund, occupancy, cancellation, ring,
notification, peer termination, verdict, reuse and cleanup. A separate
read-only tally of raw offers and terminal labels agreed with the table.
This is a fixed schedule comparison without a sampling or speed claim.

| Receipt | Exit | Elapsed seconds | Budget seconds |
| --- | ---: | ---: | ---: |
| [First](raw/first-invocation.json) | 0 | 0.455403848 | 45 |
| [Clean](raw/clean-invocation.json) | 0 | 0.260486124 | 45 |
| [Audit](raw/audit-invocation.json) | 0 | 0.445004758 | 30 |

Total command time was 1.160894730 seconds. All three stderr streams
were empty. Each receipt includes arguments, checkout and output hashes.
For archive review from this directory compare the following output
with [audit.json](raw/audit.json). For live reproduction follow the
[registered commands](protocol.md#execution-after-publication).

```sh
/usr/bin/python3 -B audit.py e986e0fe942b59acb555893887de955902fc86b4 raw/first.jsonl raw/clean.jsonl
```

The result depends on Linux descriptor and exit semantics, the gated
cooperative child, trusted host capture and the exact schedules. Publication
order is supported by source and gate observations, not a continuous kernel
trace. The counter accumulated units before polling. This does not establish
a scheduler wake count, arbitrary concurrent delivery, seL4 badge merging,
hostile-peer confinement, physical frame reclamation, DMA quiescence,
LLMLang execution or a kernel proof. The separate hardware study still
needs synchronous, readiness and completion transports under matched load.
