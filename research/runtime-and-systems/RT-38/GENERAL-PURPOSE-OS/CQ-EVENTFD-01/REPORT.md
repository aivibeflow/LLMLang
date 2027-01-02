# RT-38 OS-03 · A Linux eventfd read can cover 100 completions

**CQ-EVENTFD-01 · os-async-ipc · partial host evidence for c1**

One successful eventfd read returned 1 after a child process published
100 replies in 128 shared slots. The parent drained all 100 by cursor
distance. In a two-slot negative control, using that same counter value
as queue depth stranded the second reply. Keep readiness and completion
accounting separate in the proposed LLMLang service.

## Question and execution boundary

[CQ-ARM-02](../CQ-ARM-02/REPORT.md) modeled one slot and a sticky bit.
The [registered Linux experiment](protocol.md) asked whether a counted
notification could support reversed publication, full reservations,
cursor wrap and reuse. A parent reserved capacity and forked a child.
The child inherited immutable inputs and wrote actual 20-byte records
(ID, generation and 16 payload bytes) into an anonymous shared mapping.
The parent waited for child exit before polling the nonblocking eventfd,
reading its counter and validating the records. Each batch used a new
child. Each two-generation profile reused the mapping and descriptor.

```mermaid
sequenceDiagram
    participant C as Child
    participant Q as Shared ring
    participant E as Linux eventfd
    participant P as Parent
    C->>Q: Publish IDs 100 down to 1
    C->>E: Add one
    C->>P: Exit observed by waitpid
    P->>E: Poll readable and read 1
    P->>Q: Drain 100 records from cursor 255 to 99
```

## Ordinary observations

The [raw stream](raw.jsonl) contains all five ordinary rows followed
by four fault rows. Each ordinary poll reported POLLIN. The initial
and post-read probes found no readiness and returned EAGAIN on read.
Each matched pair uses the same generation, offers, payloads and
publication order. Counter values count accumulated units.

| Profile | Generation | Offered | Refused | Delivered | Counter | Head before → after |
|---|---:|---:|---:|---:|---:|---|
| batch | 1 | 3 | 1 | 2 | 1 | 255 → 1 |
| batch | 2 | 3 | 1 | 2 | 1 | 1 → 3 |
| each | 1 | 3 | 1 | 2 | 2 | 255 → 1 |
| each | 2 | 3 | 1 | 2 | 2 | 1 → 3 |
| burst | 1 | 100 | 0 | 100 | 1 | 255 → 99 |

The parent accepted 108 of 112 offers across these five rows. All
108 accepted keys completed once in reverse admission order within
their batch. All ordinary leases were released and all slots cleared.
ID 3 was refused at admission in each two-slot row. In both generations,
one write per reply increased the read value from 1 to 2 while the
same two replies drained. The 8-bit cursor wrapped in generation 1.
The burst occupied physical slot 127 and slots 0 through 98.

Linux [eventfd semantics](https://github.com/mkerrisk/man-pages/blob/man-pages-5.13/man2/eventfd.2)
explain the summed units. The [stock seL4 manual](https://github.com/seL4/seL4/blob/62e345c240a15671484530b4e6e069ce266c28d7/manual/parts/notifications.tex)
describes OR accumulation of pending badges. Repeating badge 1 while
active would preserve 1 under that rule. Only Linux was exercised.
Neither the number of writes nor the read value measures scheduler wakes.

## Faults and independent check

The [negative rows](negative.jsonl) copy lines 6–9 of the original
stream byte for byte. Each fresh profile stopped after its first fault.

| Fault | Observed outcome | Retained IDs |
|---|---|---|
| count-as-depth | Read 1, delivered ID 2 and stopped at head 0 with tail 1 | 1 |
| stale-generation | Read 2, rejected generation 0 before delivery | 1, 2 |
| omit-signal | Two records present, empty poll and EAGAIN (11) | 1, 2 |
| duplicate-record | Read 2, accepted ID 2 once and rejected its duplicate | 1 |

The [checker](check.py) reconstructed all nine rows from absolute
tickets and a separate little-endian encoder, including every physical
slot before publication, after child exit and after drain. It shares
[revision binding](pin.py) with the [host](host.py). All nine children
exited zero. All four discrepancies matched the preregistered outcomes.
The [checker output](check.json) records rejection of nine independently
altered copies covering omission, duplication, swap, source hash,
generation, verdict, counter, payload and refusal. The frozen checker
records mutation labels and constructs the copies in memory. It emits
no separate mutated streams. A further read of the saved bytes confirmed
ordinary payloads, key order and cleared slots.

## Reproduction and limits

The [fixture](cases.json), protocol and scripts were published together
at `7dea0beb2aabc5b3dac47f3de8520a7b591391c7`. Use a clean detached
checkout at that revision. The observed host reported Linux 6.18.64,
x86_64 and Python 3.12.16. From the repository root run once per command.

```sh
cd research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/CQ-EVENTFD-01
CQ_REV=7dea0beb2aabc5b3dac47f3de8520a7b591391c7
timeout 10s python3 -B host.py "$CQ_REV" > raw.jsonl 2> host.py.stderr
timeout 10s python3 -B check.py "$CQ_REV" raw.jsonl > check.json 2> check.py.stderr
tail -n 4 raw.jsonl > negative.jsonl
sha256sum raw.jsonl check.json host.py.stderr check.py.stderr
```

The [receipt](receipt.json) preserves both commands, zero exits and
output hashes. [Host stderr](host.py.stderr) and [checker stderr](check.py.stderr)
were empty. All nine rows were retained without retries or paid runners.
These are fixed functional cases without a workload sampling distribution.

Both [OS-03](../README.md#os-03-asynchronous-ipc) criteria remain open.
For c1, waitpid serializes publication and consumption. The leases are
userspace bookkeeping over inherited inputs. The test covers neither
authority transfer nor concurrent frame reclamation. Next interrupt a
producer between publication and signalling and check supervised recovery,
cancellation and lease settlement. ADR-052 memory ordering and ADR-053
cleanup still need implementation evidence. For c2, OS-01 isolation
and OS-02 lease controls precede the synchronous stock seL4 comparison.
No LLMLang kernel, binary proof, latency, throughput, CPU, memory or
physical wakeup comparison follows from this run.
