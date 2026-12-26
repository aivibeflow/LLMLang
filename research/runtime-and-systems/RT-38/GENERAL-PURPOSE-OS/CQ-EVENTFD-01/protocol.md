# CQ-EVENTFD-01 — Can a counted doorbell safely drive a wrapped completion ring?

Registration for [OS-03](../README.md#os-03-asynchronous-ipc),
`os-async-ipc` c1 subset, baseline `09b69a2d2ae624291a752261186da19ae03383a7`.
Publish this protocol, [profiles](cases.json), [Linux host](host.py),
[reference ledger](check.py) and [revision check](pin.py) in one reachable
commit before observations. Both criteria stay open.

## Question and scope

[CQ-ARM-02](../CQ-ARM-02/REPORT.md) used a modeled sticky bit with a
single slot. Can two Linux processes use a real eventfd as a readiness
hint while delivering every admitted completion in publication order
through counter wrap, reversed replies and full reservation pressure?
Does treating the returned counter as queue depth strand a reply?

Linux [eventfd(2)](https://github.com/mkerrisk/man-pages/blob/man-pages-5.13/man2/eventfd.2)
adds writes to a counter. Without EFD_SEMAPHORE one successful read
returns the accumulated value and clears it. The stock seL4
[notification manual](https://github.com/seL4/seL4/blob/62e345c240a15671484530b4e6e069ce266c28d7/manual/parts/notifications.tex)
describes bitwise OR of badges into a pending word. Two unit writes
before a read predict two on Linux. Repeating badge 1 on an active
notification predicts word 1 under that documented rule. The latter
is a documentary comparison only. Queue occupancy must come from the
published records and cursors.

## Host boundary

Use Python 3.12 on Linux, one private anonymous MAP_SHARED mapping and
one zero-initialized, nonblocking close-on-exec eventfd per profile or
fault. Only the parent and its forked producer share these resources.
No named service, files for IPC, network or paid runner. The parent
offers IDs from 1 in order and reserves at most one completion per
available slot before fork. Record all refusals. A logical lease holds
an immutable 16-byte payload (ID and generation as alternating bytes)
until validation and drain. Fork gives the child a copy of these inputs.
The mapping carries the actual reply bytes.

```mermaid
sequenceDiagram
    participant P as Parent
    participant C as Forked producer
    participant Q as Shared ring
    participant E as Linux eventfd
    P->>P: Reserve slots and verify empty counter
    P->>C: Fork with admitted requests
    C->>Q: Write reversed records and advance tail
    C->>E: Write one per record or one per batch
    C->>P: Exit and join via waitpid
    P->>E: Poll, read, poll and read again
    P->>Q: Drain by cursor distance and validate payloads
```

The first byte stores the producer tail. The parent keeps its head
locally. Both start at 255 and advance modulo 256. Slot index is cursor
modulo capacity. Each slot holds little-endian unsigned 16-bit ID and
generation followed by 16 payload bytes. Zero consumed slots. The child
publishes in descending ID order. Under each, write one after each tail
advance. Under once, write one after the entire batch. All accesses are
serialized across processes by fork and waitpid. No concurrent reads
during publication, lock-free claim or blocked-wait measurement.

## Frozen cases and decision

Run profiles in file order. Batch and each use two slots, three offers
and two generations on the same resources. Require refusal of ID 3,
two reversed results per generation, wrapped head and tail, and complete
slot reuse. Burst accepts 100 of 100 offers in 128 slots with one signal.
Every ordinary row must show empty initial and reset polls with EAGAIN
reads, child exit zero, POLLIN and exactly the prescribed write sum,
matching raw bytes before publication, after publication and after
drain, exactly one terminal per admitted key and no retained leases.
Check all five ordinary rows. The matched unit is a generation within
the same fixed profile pair. Report counts per row without timing or
statistical generalization.

Then start four fresh fault profiles, each stopping at its first failed
generation. Require the following exact witnesses.

| Fault | Required discrepancy |
|---|---|
| count-as-depth | One credit drains only ID 2. ID 1 remains leased in the ring. |
| stale-generation | First reply carries generation zero. Retain both leases. |
| omit-signal | Two records are present, poll is empty and read returns EAGAIN. Retain both. |
| duplicate-record | ID 2 appears twice. Accept it once and retain ID 1. |

The independent checker uses absolute admission tickets and separate
little-endian encoding to reconstruct every physical slot and the
remaining lease set. It shares only provenance code with the producer.
Require rejection of nine separate evidence changes (row omission,
duplication, swap, stale source hash, wrong epoch, flipped verdict,
credit, payload and refusal). Reject the candidate on an ordinary
delivery or ownership counterexample. Missing evidence, host errors,
timeouts, control failures or unexplained disagreements preclude a
positive finding. Preserve all partial data and errors without retries.

## Reproduction after publication

Use the full published SHA as CQ_REV in a clean checkout at that SHA.
From this directory execute each command once. Bound each to ten
seconds. Preserve stdout, stderr, exits, command arguments, Python and
kernel versions, architecture and file digests. The second command
includes the nine evidence mutations.

```sh
timeout 10s python3 -B host.py "$CQ_REV" > raw.jsonl
timeout 10s python3 -B check.py "$CQ_REV" raw.jsonl > check.json
```

This is userspace evidence for a serialized Linux transport. The
100-record case tests one pending signal and one successful read.
Actual scheduler wakes remain unmeasured. Cancellation, peer death,
hostile descriptors, kernel-mediated rights transfer, ADR-052 acquire
and release lowering and ADR-053 cleanup require separate tests.
OS-01 isolation and OS-02 lease evidence precede the synchronous
stock seL4 control. No LLMLang kernel, hardware performance or c2
comparison is inferred.
