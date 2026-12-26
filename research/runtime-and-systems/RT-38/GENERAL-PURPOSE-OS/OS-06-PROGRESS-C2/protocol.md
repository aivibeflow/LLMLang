# RT-38 OS-06 · Detecting lost progress and retiring a generation

**OS-06-PROGRESS-C2 · os-recovery/c2 · prospective Linux process experiment**
based on `ce4f74b378f355216d1d2548b205bd44de9e17a9`.

Can a supervisor distinguish a finished request from an orderly exit with
unfinished work and from a responsive worker that stops making progress?
Can it settle its local resources and recover one pending request without
accepting an old message? The [handoff study](../OS-06-HANDOFF-C1/REPORT.md)
waited for exit. An exit-only policy would wait indefinitely for this stalled
worker. A deadline can also replace a slow healthy worker. This matters for
a proposed LLMLang service supervisor deciding when to reissue work.

## Frozen inputs and predictions

Run [fixture.json](fixture.json) once in order. [host.py](host.py) alone
owns a fresh volatile Linux memory file (memfd) per case. Each [worker.py](worker.py)
uses pipes and returns a generation-tagged proposal for operation `07:K`.
The supervisor holds that actual line before sending GO. DONE is permission
to submit a proposal, never a client acknowledgement. The broker checks
only generation equality. There is no duplicate filter.

```mermaid
flowchart TD
  A[Hold proposal 1 and send GO] --> B{Watch outcome}
  B -->|DONE| C[Apply proposal 1 and reap]
  B -->|EOF| D[Reap and close pipes]
  B -->|Deadline| E[Check heartbeat again and send SIGTERM]
  E --> D
  D --> F[Advance to generation 2]
  F --> G[Submit old proposal against empty ledger]
  G -->|STALE| H[Reissue once and apply proposal 2 on DONE]
  H --> I[Reap and close pipes]
  C --> J[Read final ledger and close]
  I --> J
```

The diagram predicts the old message will be refused **before** any new
writer can commit. Each row below has one primary worker. A replacement
must finish normally with status zero.

| Case | Primary after GO | Expected decision and settlement | Sole ledger line, LF terminated |
| --- | --- | --- | --- |
| complete | DONE | done, exit 0, no reissue | `1 07:K` |
| exit | voluntary exit 0 without DONE | EOF, reap status 0, one reissue | `2 07:K` |
| stall | answers PING with zero progress before and after watch | deadline, still live, SIGTERM, return code −15, one reissue | `2 07:K` |

## Endpoints and decision

Use host monotonic nanoseconds. Record the trigger immediately before GO.
Arm select for 50 ms after GO and, for stall only, after the first heartbeat.
Record decision after reading the line or EOF, or on timeout. Only the
deadline requires at least 50 ms from arming. Report watch duration for
all three. For exit and stall, detection spans trigger to decision.
Restoration spans decision to the first APPLIED ledger readback, including
any second heartbeat, retirement, stale submission and successor startup.
Report trigger to readback separately for normal completion. Final cleanup
is checked separately. One fixed schedule per case includes scheduler and
instrumentation overhead. Make no speed ranking or population estimate.

[check.py](check.py) shares only [pin.py](pin.py) for provenance. It
independently specifies every exchange, binds process IDs through settlement,
checks ordered clocks and reconstructs durations, retries and expected
bytes at each submission and after settlement. Require no unread output,
both parent pipe descriptors closed per worker and the final memfd closed
(EBADF). Require the intact roster including normal completion and reject
all 18 mutations covering omission, duplication, swap, revision, premature
deadline, request, clock, heartbeat, generation, verdict, early effect,
duplicate effect, exit status, pipe, detection, restoration, retry and
ledger closure. Only explicit rejection counts.

Support requires all three exact traces, all controls, clean stderr and
zero exits. Any incorrect observed decision, effect, retry or settlement
falsifies the corresponding prediction. Missing traces, timeout, pin or
checker failure leave the affected evidence unqualified. Preserve partial
outputs and exceptions without rerunning.

## Single execution after publication

Verify the exact published protocol SHA is reachable from PR #1098 and
use a clean detached checkout at that SHA. From this directory run the
following once. Budget 30 seconds total, five child launches, two planned
reissues across the study, two seconds per normal wait, no other retries.
The qualified interpreter is Linux /usr/bin/python3 3.13.5 with binary
digest in pin.py. Only generic platform capabilities were inspected
before publication.

```sh
export OS06_PROGRESS_PROTOCOL="$(git rev-parse HEAD)"
export OUT="$(mktemp -d)"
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

Archive every OUT file including empty files, the source SHA and environment.
Replay only check.py on the archived attempts in the same pinned checkout
and environment for independent verification. The supervisor supplies the
observations. The checker cannot attest the host or detect a forged trace.

Both recovery criteria stay open. This exercises a cooperative heartbeat,
a single trusted writer and an artificially delayed pre-effect message.
It cannot establish fencing of independent writers, persistence, recovery
after ambiguous replies, repeated replacement failure, kernel behavior or
LLMLang/seL4 integration. A separate test should exhaust the retry budget
after an uncertain effect and check whether the caller gets an explicit
ambiguous result.
