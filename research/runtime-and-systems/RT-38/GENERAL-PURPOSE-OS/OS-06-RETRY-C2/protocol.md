# RT-38 OS-06 · One retry after an uncertain effect

**OS-06-RETRY-C2 · os-recovery/c2 · prospective Linux process study**.
Base `7cce0f304209a3b5900b02e6612be2e217474a0d`.

Can a caller bound replay to one attempt and report uncertainty even
when the resource has already changed? The [watchdog](../OS-06-PROGRESS-C2/REPORT.md)
reissued before any effect. The [handoff study](../OS-06-HANDOFF-C1/REPORT.md)
changed process generations. Here both processes stay alive across
delivery loss. The LLMLang design question is whether retry safety needs
explicit support from a receiving service in addition to a caller budget.

## Frozen mechanism

[host.py](host.py) creates a fresh zero-valued nonblocking Linux eventfd
per row of [fixture.json](fixture.json). This kernel counter records the
external effect of adding one. Only the service child inherits the counter
from the parent. The parent reads it after both workers exit. The separate
client has only pipe messages for deciding the result. [worker.py](worker.py)
implements both roles. The service sees delivered requests only. The client
receives the fixed operation `ADD K7 1` and a policy with one retry available.
Neither sees the loss schedule. A keyed service caches K7 after a successful
write and answers a repeated request without writing. The blind control
writes on each call. The refusal policy stops on the first unknown result.

The relay simulates loss deterministically. A request cut suppresses
delivery. A reply cut consumes the real service response and withholds
it from the client. Both return UNKNOWN. Pass forwards ACK K7 without
the service diagnostic. The diagram shows the two lost replies case.
The client's uncertainty can persist even with a single effect.

```mermaid
sequenceDiagram
    participant C as Client
    participant R as Relay
    participant S as Service
    participant E as Kernel counter
    C->>R: ADD K7 1
    R->>S: ADD K7 1
    S->>E: Increment
    S->>R: WROTE ACK K7
    R->>C: UNKNOWN
    C->>R: ADD K7 1
    R->>S: ADD K7 1
    S->>R: CACHED ACK K7
    R->>C: UNKNOWN
    C->>R: RESULT AMBIGUOUS EXHAUSTED 1
    Note over R: Reap both workers
    E-->>R: Read 1 then EAGAIN
```

## Independent predictions

Read rows in order. Result suffix counts reissues. Zero effects means
the first read returns EAGAIN. Every second read must return EAGAIN.

| Policy | Cuts | Service actions | Client result | Effects |
| --- | --- | --- | --- | ---: |
| refuse | reply | write | AMBIGUOUS NO_REPLAY 0 | 1 |
| refuse | request | none | AMBIGUOUS NO_REPLAY 0 | 0 |
| keyed | reply, pass | write, cache hit | CONFIRMED 1 | 1 |
| keyed | request, pass | write | CONFIRMED 1 | 1 |
| keyed | reply, reply | write, cache hit | AMBIGUOUS EXHAUSTED 1 | 1 |
| blind | reply, pass | write twice | CONFIRMED 1 | 2 |

The last row is a deliberate duplicate on an isolated resource. It tests
whether the readback can expose an extra effect despite a successful ACK.
Compare rows 1, 3 and 6 under initial reply loss, rows 2 and 4 under request
loss and rows 3 and 5 for retry reply loss. One fixed trial each supports
no statistical or timing inference.

[check.py](check.py) specifies its own literal ledger without importing
either worker or runner. [pin.py](pin.py) supplies shared metadata only.
Require exact order, operation, process binding, actions, transmitted lines,
terminal outcomes, two zero child exits per case, empty trailing output,
closed parent pipes and closed counter (EBADF). Require acceptance of the
six intact rows and explicit rejection of all 21 mutations covering omission,
duplication, reorder, stale revision, changed subject, request, cut, retry key,
cache, reply, verdict, budget, lost and extra effects, masked duplicate,
residue, exit, pipe, unread output, counter closure and third call.

Any contrary observed effect, replay, terminal result or settlement falsifies
that prediction. Require complete traces, expected positive and negative
controls, zero exits and empty stderr for support. Mark missing or malformed
evidence, timeout or checker failure unqualified and retain partial records.
No replacement runs.

## Command after publication

Verify reachability on PR #1098 and use a clean detached checkout at the
published protocol SHA. From this directory run once. Budget 30 seconds
total, 12 child launches, 10 client calls including four planned reissues,
eight delivered calls, two seconds per normal wait. Use Linux system Python
3.13.5 with binary hash in pin.py. Only generic API and binary availability
were checked before registration.

```sh
export OS06_RETRY_PROTOCOL="$(git rev-parse HEAD)"
export OUT="$(mktemp -d /workspace/scratch/os06-retry.XXXXXXXX)"
timeout 30s sh -c '
  /usr/bin/python3 -B host.py > "$OUT/attempts.jsonl"
  h=$?
  /usr/bin/python3 -B check.py "$OUT/attempts.jsonl" > "$OUT/check.jsonl"
  c=$?
  echo "$h $c" > "$OUT/exits.txt"
  exit $((h || c))
' 2> "$OUT/errors.txt"
echo "$?" > "$OUT/timeout-exit.txt"
```

Archive every OUT file including empty stderr and the recorded provenance.
Replay only check.py on the archived attempts in the same pinned environment
and compare exit, stderr and stdout. The checker relies on honest host
recording. The counter measures the total for a single operation per case.

Both criteria remain open. The relay injects loss without network faults.
The cache is volatile and serial. This cannot establish durable deduplication,
atomicity across a crash between increment and cache insertion, fencing,
kernel correctness or LLMLang/seL4 integration. A further test would replace
the service at that gap and require an explicit unresolved outcome when
the replacement cannot determine whether the effect happened.
