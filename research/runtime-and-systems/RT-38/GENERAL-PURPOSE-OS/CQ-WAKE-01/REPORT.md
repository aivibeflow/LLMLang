# CQ-WAKE-01 — Linux poll across arming, sleep and rearming

The [registered test](protocol.md) passed for the five fixed positive
schedules. A sleeping child drained 100 records from 128 slots after
one eventfd write and one ready poll return. In the paired gap schedules,
rechecking after arming delivered both records without waiting. Omitting
that check stranded both until teardown. [OS-03](../README.md#os-03-asynchronous-ipc)
remains partial with c1 and c2 open.

## Execution and evidence

One clean checkout of `26abe094646dd6d497e796943bb6be478c356d35` ran
the [host](host.py) and [independent ledger](check.py) once each on
Linux 6.18.64 x86_64 using /usr/bin/python3 3.13.5. Each command
exited 0 within its 20-second limit. All six children exited 0.
[Host stderr](host.stderr) and [checker stderr](check.stderr) are empty.
[Run metadata](run.json) preserves arguments, exits, descriptor limits
and SHA-256 digests of the original streams. There were no retries.

The [roster](cases.json) uses a fresh mapping and eventfd for each row.
The parent accepted local IDs 1 through N with a distinct epoch prefix
and published them in descending order. The child drained by queue tail.
The [raw stream](raw.jsonl) includes the [source binding](pin.py),
gate observations, every slot before and after the drain, and terminal IDs.

| Schedule | Unit writes | Ready poll returns | Counter reads at readiness | Delivered | Left in queue |
|---|---:|---:|---|---:|---:|
| gap | 0 | 0 | none | 2 | 0 |
| armed | 1 | 0 | none | 4 | 0 |
| pending | 3 | 1 | 3 | 7 | 0 |
| sleep | 1 | 1 | 1 | 100 | 0 |
| stale | 2 | 2 | 1 then 1 | 3 | 0 |
| omit-recheck (live negative) | 0 | 0 | none | 0 | 2 |

In armed, the recheck found four records before poll and cleanup consumed
the pending 1. Every other cleanup read returned EAGAIN. In pending,
three accumulated units covered seven records. Counting units as records
would have left four behind.

```mermaid
sequenceDiagram
    participant W as Waiter
    participant P as Parent
    W->>P: Armed and checked empty
    W->>P: Entering poll
    P->>P: Sample own sleeping child in poll
    P->>P: Publish all 100 records
    P->>W: Write one eventfd unit
    W->>W: POLLIN, read 1, drain 100
```

In sleep and the second wait of stale, the parent observed
`["S", 7, 1, "S"]` before publishing. The child's sleeping state
bracketed x86_64 poll on one descriptor after the control handshake.
The first stale signal produced readiness with tail zero. After the
waiter rearmed and rechecked, the second signal delivered three records.
This extends the [post-exit observation](../CQ-EVENTFD-01/REPORT.md)
to a waiter sampled asleep while the producer was still live.

## Controls and independent review

The gap and omit-recheck rows both published local IDs 2 and 1 while
unarmed. Only the deliberately broken consumer entered poll. Its
100 ms poll returned no events, the counter read returned EAGAIN,
and both slots remained populated. The gate named checked records
synchronization in this row. The actual inspection field is null.

The checker reconstructed the ticket ranges and compared every gate,
wait and slot against its separate schedule. All 17 [mutation receipts](checks.jsonl)
matched the reasons in the protocol, including the runnable child,
wrong syscall and false rescue controls. An additional read-only
recount verified source and stream digests, reconstructed each admission
range and compared reversed admissions to delivered IDs followed by
nonzero remaining slots. It found 116 deliveries across the five positive
rows and only the two expected stranded records in the negative row.

## Reproduction and limits

Use the [frozen commands](protocol.md#execution-only-after-publication)
from this directory at the execution revision above, with CQ_REV set
to that full SHA. For archive review, compare the four files against
run.json and read the six rows following the provenance header.

The sleep samples cannot count scheduler wakeups or rule out intermediate
rescheduling. Socket gates force these placements. They give no coverage
of arbitrary interleavings, SMP ordering or generated release/acquire
instructions. Linux eventfd adds units while seL4 notification badges
can merge by bitwise OR. These observations establish neither stock seL4
behavior nor LLMLang buffer authority, hardware performance or a
transport crossover.
