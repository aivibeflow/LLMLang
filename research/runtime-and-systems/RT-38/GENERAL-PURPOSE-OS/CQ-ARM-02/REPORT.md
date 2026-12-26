# RT-38 OS-03 · Repeated waits across two generations

**CQ-ARM-02 · os-async-ipc · partial evidence for c1**

In four of six fixed histories the client returned from a wait with
an empty completion slot. It armed again and checked the slot before
sleeping. All six histories delivered one result for generation 7 and
one for generation 8, in order. Omitting the second check in the
rearm-gap control left a blocked client with a full slot. This supports
the [registered candidate](protocol.md) on these histories only.

## What crossed the generation boundary?

[CQ-ARM-01](../CQ-ARM-01/REPORT.md) stopped after one drain.
Here a trusted server reads the same 16 bytes of frame 3 twice under
successive leases, reusing request ID 101. The queue has one slot.
A signal samples the current armed flag. A pending bit carries no
generation. The client validates a published record before draining it.

| History | Bit sets | Merges | Direct wakes | Bits consumed | Empty inspections | Drains | Generation 8 |
|---|---:|---:|---:|---:|---:|---:|---|
| carry | 1 | 0 | 1 | 1 | 1 | 2 | 16 B success |
| late-direct | 0 | 0 | 2 | 0 | 1 | 2 | 16 B success |
| late-pending | 1 | 0 | 1 | 1 | 1 | 2 | cancelled, 0 B |
| coalesced | 1 | 1 | 0 | 1 | 0 | 2 | 16 B success |
| rearm-gap | 0 | 0 | 1 | 0 | 1 | 2 | 16 B success |
| quiet | 0 | 0 | 1 | 0 | 0 | 2 | 16 B success |

Each generation 7 result was a 16 B success. In carry, the old bit
survived the first drain. In late-direct and rearm-gap, a delayed
generation 7 signal woke an already blocked generation 8 waiter.
In late-pending the old signal set a bit before the wait. These four
returns triggered an empty inspection and a retry. In coalesced,
both signals shared a single bit and the second record was ready by
inspection. In quiet, the old signal found the client disarmed.

The late generation 7 cancellation in late-direct and quiet left the
new operation intact. Generation 8 cancellation preceded publication
in late-pending and followed it in coalesced. The published result
survived the latter request. Every ordinary lease remained held through
server access and until the matching drain.

```mermaid
sequenceDiagram
    participant C as Generation 8 client
    participant S as Server
    S->>C: Delayed signal for generation 7
    C->>C: Inspect empty slot and prepare retry
    S->>S: Publish generation 8 while disarmed
    S->>S: Skip signal
    C->>C: Arm again
    alt Recheck slot
        C->>C: Find generation 8 and drain
    else Omit recheck
        C->>C: Block with no further signal
    end
```

## Independent check and falsifiers

[Replay](replay.py) mutates queue state. The [checker](check.py)
uses preregistered event predictions and reconstructs ownership and
results from each input prefix. It shares [revision binding](pin.py)
with replay. The predictions are hand-authored for this roster.
The check covers every recorded post-state, subject, step, order
and verdict. Recounting events in the [raw histories](raw.jsonl)
agreed with the [checker counts](check.json).

All five additional fault histories reached their specified first
violation. Their retained prefixes show the following states.

| Fault | Witness |
|---|---|
| trust-bit | Inspection appended a second generation 7 result while generation 8 still had a reader. |
| match-id-only | C7 set cancellation for generation 8. The trace stops before its publication. |
| release-at-cancel | C8 cleared the lease while the reader remained active. |
| clear-before-wait | Discarding the merged bit left the client blocked with generation 8 ready. |
| omit-recheck | Blind waiting after rearming left the same full-slot failure in a different history. |

The checker rejected all seven evidence changes on separate copies
(omission, duplication, reordering, stale hash, changed terminal
generation, changed verdict and lost carried bit). All 11 attempts
were retained. There were no missing rows, crashes, timeouts or retries.

## Reproduction

The [inputs](cases.json), protocol and scripts were published together
at `7d288eb9e8705d4ed6e00b558a1975b579414767`. From a clean detached
worktree at this SHA, use Python 3.12.16 and run each command once.

```sh
cd research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/CQ-ARM-02
CQ_REV=7d288eb9e8705d4ed6e00b558a1975b579414767
timeout 10s python3 -B replay.py "$CQ_REV" > raw.jsonl
timeout 10s python3 -B check.py "$CQ_REV" raw.jsonl > check.json
sha256sum raw.jsonl check.json
```

The [receipt](receipt.json) records both commands, output digests,
zero exits and empty standard errors. The checker output and each
attempt bind the five registered file digests. The run used two local
invocations with a ten-second limit each and no paid runner.

## Decision boundary

Keep both [OS-03](../README.md#os-03-asynchronous-ipc) criteria open.
For c1, retain generation checking and reinspection in the candidate.
Next test two outstanding requests with reversed publications, full
capacity and wrap. Peer death, actual authority transfer and the
100-in-128 burst also remain open. The model assumes sequential
consistency and fixed permissions. It cannot establish general progress,
ADR-052 memory ordering or ADR-053 runtime cleanup. These selected
histories give exact counts without a workload sampling distribution.

For c2, OS-01 isolation and OS-02 lease evidence still precede the
synchronous stock seL4 control. No kernel, LLMLang binary, physical
IPC or timing measurements were collected. Matched comparisons of all
three transports on named hardware remain outstanding.
