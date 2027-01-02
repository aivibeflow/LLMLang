# CQ-LEASE-01 — Linux descriptor transfer through wrap and peer exit

The [registered Linux test](protocol.md) passed its bounded decision rule.
Across 10,001 paired epochs, the delegated quota always moved the second
reservation from A2 to B3. Both policies settled every reservation exactly
once in the recorded ledger. Neither study changes status.

## Evidence and method

One local execution at `66b63ac0a36098bc3d57d8c5d7df3351cd68898e` used
Linux 6.18.64 x86_64, system CPython 3.13.5 and unchanged soft and hard
descriptor limits of 16,384. The [source binding](pin.py) and first
[raw record](raw.jsonl.gz) identify the [inputs](cases.json), interpreter,
protocol and programs. The [host](host.py) and [independent ledger](check.py)
each exited 0 under separate 45-second deadlines with empty
[host stderr](host.stderr) and [checker stderr](check.stderr).
There were no retries or excluded rows.

```mermaid
flowchart TD
  A[Five offers] --> B[Reserve two slots and transfer two readers]
  B --> C[Worker checks identity, marker and write denial]
  C --> D[Normal epoch]
  C --> E[Exit epoch]
  D --> F[Reverse completions and signal once]
  F --> G[Drain both slots and settle]
  E --> H[Observe EOF and exit 23]
  H --> I[Settle two peer-dead loans without publication]
```

Each policy used one long-lived worker. The parent created private memfds
after fork and sent readers over a Unix sequenced-packet socket. The
checker independently reconstructed admissions, physical ring bytes,
terminal order and costs in reservations from the fixed roster.
A separate count over the decompressed rows grouped decisions and terminal
labels by policy, counted cursor decreases and compared device/inode pairs
across each transfer. It agreed with both [policy summaries](checks.jsonl).

## Results

Counts include the extra exit epoch unless the row specifies normal epochs.

| Observation | Central | Delegated |
|---|---:|---:|
| Normal epochs | 10,000 | 10,000 |
| Exit epochs | 1 | 1 |
| Offers | 50,005 | 50,005 |
| Accepted | 20,002 | 20,002 |
| Duplicate refusals | 10,001 | 10,001 |
| Quota refusals | 0 | 10,001 |
| Full refusals | 20,002 | 10,001 |
| Failed constructions with EINVAL then EBADF | 10,001 | 10,001 |
| Matched readers with write denied | 20,002 | 20,002 |
| Successful terminals | 15,000 | 15,000 |
| Cancelled terminals | 5,000 | 5,000 |
| Late acknowledgements preserving success | 5,000 | 5,000 |
| Peer-dead terminals | 2 | 2 |
| Normal batches with counter 1 then EAGAIN | 10,000 | 10,000 |
| Cursor wraps per cursor | 79 | 79 |
| Retained ledger entries after settlement | 0 | 0 |

The duplicate A1 always failed first. Central accepted A2 and refused B3
and B4 for capacity. Delegated refused A2 by quota and accepted B3 before
refusing B4. The second accepted key completed first in every normal batch.
Odd epochs cancelled A1 before publication. Even epochs preserved both
successes. Late acknowledgements are a subset of successful outcomes.
Starting at 255, advancing 20,000 tickets left each cursor at 31.

In both exit epochs, the parent saw EOF and worker status 23, two EAGAIN
reads, an empty ring and unchanged cursors. It settled both loans in
admission order. Each parent's descriptor inventory returned to
`[0, 1, 2]`. Child handles at exit could not be probed afterwards.

All 14 [individual control receipts](checks.jsonl) matched the registered
reasons, including distinct order rejections for duplication and swapping.
These are mutations of evidence. They do not inject live kernel faults.

## Reproduction and limits

Use the two commands in the [execution section](protocol.md#execution-after-publication)
from this directory in a clean checkout of the recorded revision, setting
`CQ_REV` to that full SHA. Device and inode values may vary between runs.
For archive review, compare `sha256sum raw.jsonl.gz` and
`gzip -dc raw.jsonl.gz | sha256sum` against [run.json](run.json), which
also records command arguments, exits and hashes for all streams.
The 763,935-byte gzip archive decoded byte-for-byte to the original
9,265,001 bytes, including the header, 20,002 batches and two inventories.

These fixed pairs provide no estimate of latency or workload frequency.
The socket handshake orders the accesses. One batched eventfd write cannot
establish notification merging, a blocked wake or a sleep race.
[OS-03](../README.md#os-03-asynchronous-ipc) still needs its full
100-in-128 and race coverage, stock seL4 comparison and transport measures.
[OS-02](../README.md#os-02-components-and-resources) still lacks untyped,
kernel object, capability slot and physical frame reconciliation, forced
revocation and reuse evidence. Denial on the received reader does not
establish confinement. Fresh zero-filled files do not demonstrate
sanitization of reused frames. Both c1 and c2 remain open in each study.
