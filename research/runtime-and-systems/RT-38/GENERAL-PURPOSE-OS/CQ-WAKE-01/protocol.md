# CQ-WAKE-01 — Linux wait placement and a blocked 100-in-128 drain

Register under [OS-03](../README.md#os-03-asynchronous-ipc) os-async-ipc c1
at baseline b7eba3c1a84a2c17540e7b28f31fe77d6149cf5b.
Publish this protocol, [roster](cases.json), [binding](pin.py),
[producer and waiter](host.py) and [independent ledger](check.py)
together before either invocation. Keep both criteria open.

[CQ-EVENTFD-01](../CQ-EVENTFD-01/REPORT.md) read after producer exit.
[CQ-LEASE-01](../CQ-LEASE-01/REPORT.md) serialized the drain.
[CQ-ARM-02](../CQ-ARM-02/REPORT.md) modeled a rearm gap.
Here the consumer can sleep in a real Linux poll. Can it drain all
accepted records exactly once when publication straddles arming or
waiting, including after an empty wake? Reject the candidate on a
missed wake, stale delivery, incorrect order, signal residue after
cleanup or incomplete drain. A missing witness, incomplete roster,
timeout outside the live control, crash, failed control or environment
mismatch precludes a positive result.

## Fixed schedules

Each row uses a fresh private anonymous shared mapping, nonblocking
eventfd without semaphore mode, Unix sequenced-packet control socket
pair and one forked waiter. The parent reserves IDs 256 times the
one-based row number plus 1 through N before releasing the initial
empty inspection. A four-byte header holds tail, armed and two zeros.
Publish N four-byte little-endian IDs in descending order into the
128 slots, then write one unit per specified signal if armed.
The waiter inspects the tail after arming, waits only if still empty,
disarms and drains by tail. Capture all slots before and after.
All unused and consumed slots must be zero. Require zero child exit.
Socket gates specify placement. No outside traffic or other processes
are observed.

| Row | N | Publication and required result |
|---|---:|---|
| gap | 2 | Between empty inspection and arm. No signal. Recheck sees 2 and avoids poll. |
| armed | 4 | After arm before recheck. One write. Recheck sees 4. Skip poll and consume the pending 1 during cleanup. |
| pending | 7 | After empty recheck before poll. Three writes. One ready return and counter 3 drain seven records. |
| sleep | 100 | After witnessed sleep. Publish all 100 before one write. One ready return and counter 1 drain 100 records. |
| stale | 3 | Inject one empty signal before first poll. Require readiness, counter 1 and tail 0. Disarm, rearm, inspect empty again and witness the second sleep before publishing and signalling once. Require one ready return with 1 and all three records. |
| omit-recheck | 2 | Live negative paired with gap. Suppress recheck, require 100 ms poll timeout, EAGAIN and two stranded records with no delivery. |

The last row is an intentionally broken consumer. Unexpected rescue
invalidates the control. Each positive ready return requires exactly
POLLIN. After the drain take two nonblocking reads. Both must give
EAGAIN (encoded as -11) except the first cleanup read in armed.
The live negative must retain both slots and tail 2 until teardown.

For each required sleep the child acknowledges entry after the last
control receive. The only following wait before publication is a
single-eventfd poll. Within one second the parent must sample its
own child's /proc/PID/stat state S on both sides of /proc/PID/syscall
showing x86_64 poll (7) or ppoll (271) with nfds 1. Sample at 1 ms
intervals until the first match, recording only states, syscall number
and count. No access expansion, fallback or inferred sleep from a
ready message. This is a sampled sleep witness. It cannot count
scheduler wakeups or exclude transient rescheduling.

## Decision and controls

The checker has a separate literal schedule and derives ticket ranges
from row position. Require the header, six ordered rows, exact gate
occupancies, write positions, both sleep witnesses, all wait and cleanup
observations, admissions, terminal IDs, cursors and slot images. Report
per-row signal writes, ready returns, counter values, deliveries and
residual records. The unit is a fixed schedule, with no statistical or
latency inference. Compare the two gap rows by local ID.

After accepting the original, require 17 separate mutation receipts.
Only the named rejection counts. Unexpected exceptions fail qualification.

| Mutation | Required reason |
|---|---|
| omit | coverage |
| duplicate | order |
| revision | source |
| crash | child |
| short | admission |
| early | schedule |
| runnable, socket | sleep for each |
| skip | inspection |
| merged, lost, stale | wait for each |
| leftover | pending |
| unused | queue |
| double | delivery |
| rescue | cursor |
| dirty | storage |

## Execution only after publication

Metadata preflight found Linux 6.18.64 x86_64, /usr/bin/python3
3.13.5 with the digest in cases.json, descriptor limits 16,384,
fork, eventfd APIs, poll, shared mmap and SOCK_SEQPACKET. The
system headers define poll 7 and ppoll 271. Thread-self stat and
syscall paths advertised read access. Child sampling remains untested.
Require the pinned profile and at least 64 permitted descriptors.
Keep limits and protections unchanged.

Set CQ_REV to the full published SHA in a clean detached checkout
at that revision. Run from this directory once per command, locally,
without network, paid runners or retries. Allow 3 s per ordinary poll,
5 s per socket operation and 20 s per command. At most one child
is live. Expected output is under 64 KiB. Preserve both streams,
command lines, exits and SHA-256 digests even on partial execution.

```sh
timeout 20s /usr/bin/python3 -B host.py "$CQ_REV" > raw.jsonl 2> host.stderr
timeout 20s /usr/bin/python3 -B check.py "$CQ_REV" raw.jsonl > checks.jsonl 2> check.stderr
```

Linux eventfd accumulates units. seL4 notification badges can merge by
bitwise OR. The queue determines completion count in this test.
No stock endpoint, LLMLang code generation, release/acquire proof,
untrusted producer, simultaneous writers, CPU placement, SMP ordering,
buffer authority, transport comparison or physical measurements are
covered. The forced placements cannot exhaust concurrent interleavings.
