# RT-38 OS-03 · Conditional signalling in a single-slot completion queue

**CQ-ARM-01 · os-async-ipc · partial model evidence for c1**

Across six fixed schedules the armed producer emitted three signals and
the unconditional producer emitted six. Each directly woke a blocked
client twice. Every ordinary attempt delivered exactly one matching result
and retained the buffer lease through the last server access. This supports
the [registered hypothesis](protocol.md) within the single-use model.
Both [OS-03](../README.md#os-03-asynchronous-ipc) criteria remain open.

## What changed when the producer sampled the armed bit?

The [fixture](cases.json) gives one trusted server read access to bytes
0–15 of frame 3 for request 101, generation 7. A reserved slot holds the
only reply. The client arms after observing an empty queue and checks
again before waiting. The producer publishes after ending read access.
The two policies differ only in whether emission requires an armed client.

| Schedule | Always signals | Armed signals | Direct wakes per arm | Result in each arm |
|---|---:|---:|---:|---|
| gap | 1 | 0 | 0 | success, 16 B |
| pending | 1 | 1 | 0 | success, 16 B |
| blocked | 1 | 1 | 1 | success, 16 B |
| cancel-first | 1 | 0 | 0 | cancelled, 0 B |
| reply-first | 1 | 1 | 1 | success, 16 B |
| split | 1 | 0 | 0 | success, 16 B |

In gap and cancel-first, publication and signalling precede arming.
In split, the client drains before the signal decision. In all three
cases the second read finds the record. Unconditional signalling leaves
a pending bit in each of these rows. The single-use assumption matters
because a second wait might encounter that bit. In pending, the client
consumes the bit without blocking. Only blocked and reply-first need a
direct wake. Cancellation after publication preserves the original result.

```mermaid
sequenceDiagram
    participant C as Client in gap
    participant P as Armed policy producer
    C->>C: Read empty
    P->>P: Publish record, observe unarmed, skip signal
    C->>C: Arm
    alt Recheck
        C->>C: Observe record, disarm, bypass wait and drain
    else Inject skip-recheck
        C->>C: Block with no pending signal and miss drain
    end
```

## Independent check and controls

[Replay](replay.py) updates mutable state. The [checker](check.py)
derives expected states from event positions at each prefix, including
the original key, access, reservation, lease, wait state, pending bit,
emissions, wakes and terminal records. It shares [input validation](provenance.py)
with replay. Both use the same explicit assumptions about atomicity
and cancellation. The checker compared each before/after pair and verdict
in the [ordered traces](raw.jsonl) against this reconstruction.

All 12 ordinary attempts matched. The armed count never exceeded its
pair and the total fell by three. These are exact counts over a purposive
roster. Sampling uncertainty and a workload-wide saving cannot be estimated.

| Injected fault | Observable discrepancy in the five additional armed rows |
|---|---|
| skip-recheck | gap blocked with the full slot undrained |
| drop-signal | blocked stayed asleep after publication |
| release-on-request | cancel-first returned the lease while read access was live |
| overwrite-reply | reply-first changed a published success into cancellation |
| settle-twice | split exposed two 16 B results |

All five discrepancies matched their registered classes. On separate
copies the checker rejected deletion, duplication, reordering, a stale
input hash, a changed operation ID and a flipped verdict. The
[checker output](check.json) retains the pair counts and control labels.
No attempts were missing, retried or discarded.

## Scope and next test

The [frame model](../../RT-38-COMPOSED-MAPPING-AND-IPC-2026-11-25.md)
motivates identity checks. [RT-26](../../../RT-26/RT-26-CANCELLATION-ACCOUNTING.md)
motivates retaining access accounting through cleanup. The sequentially
consistent model assumes a valid lease, fixed authority and atomic steps.
It supplies no emitted memory-order evidence under ADR-052, task runtime
validation under ADR-053, LLMLang binary result or decision on ADR-084.

For **c1**, next carry a late pending bit into a second generation and
check for stale delivery after rearming. Reordered replies, coalescing,
wrap, saturation, peer death, actual rights transfer and the 100-in-128
burst remain open. For **c2**, the synchronous stock seL4 control, readiness
and completion transports still require matched physical measurements.
The stock control depends on OS-01 isolation and OS-02 lease evidence.
No IPC, kernel, emulator or hardware run occurred. The signal difference
does not establish latency, throughput, CPU, memory or wakeup benefits.
Keep the synchronous control and the existing plan.

## Reproduction

Registration `b4f03d8d52800de5300c700cc951f979044e1d05` precedes the
implementation `db2db1917166a4021e05a36a525ec68df36b72dd`.
Use a clean detached worktree at that implementation with registration
history available. Both commands bind to HEAD and Python 3.12.16.
From the worktree root run each once.

```sh
cd research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/CQ-ARM-01
timeout 10s python3 -B replay.py cases.json > raw.jsonl
timeout 10s python3 -B check.py cases.json raw.jsonl > check.json
sha256sum cases.json protocol.md raw.jsonl check.json
```

Each trace records the SHA-256 digests of both inputs and all three
scripts. The [receipt](receipt.json) preserves output digests, commands,
limits, both zero exits and empty standard errors. The local study used
two command invocations and no paid runner. No elapsed-time sample was
collected.
