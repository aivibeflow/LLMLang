# OS-06-GAP-C2 · What survives a service exit between effect and cache insertion?

**Prospective test of os-recovery/c2** at baseline
`048eeec648449d1eecab1c3a95dacdfc5cdffb4d`.
The [retry comparison](../OS-06-RETRY-C2/REPORT.md) retained its service
cache. The [watchdog](../OS-06-PROGRESS-C2/REPORT.md) delayed the original
effect until completion. Here the original service writes directly to a
private pipe before updating its own cache. Can a replacement safely
resolve an uncertain operation and still perform new work?

## One service across all registered failure classes

Run [fixture.json](fixture.json) in order. [host.py](host.py) retains
the read end of an initially empty effect pipe. Only its write end is
passed to each [service](worker.py), in sequence. The supervisor never
writes ledger bytes or reads them before both children have settled.
A successful pipe write is the external effect itself. No separate key
record is introduced. A second write after the effect would leave the
very same unresolved interval under study.

Generation 1 echoes the original ADD 1 K7 before GO. Retain this line
for an actual stale request after replacement. Each effect is one LF
terminated record with key and generation. All four abrupt exits use
os._exit(41). The table specifies the expected ledger in order, the
primary event after GO and the supervisor's terminal result for K7.

| Cut | Primary boundary | Original outcome | Records |
| --- | --- | --- | --- |
| before | Exit before effect | AMBIGUOUS | B8@2 |
| gap | Exit after effect before cache insertion | AMBIGUOUS | K7@1, B8@2 |
| cached | Exit after local insertion before reply | AMBIGUOUS | K7@1, B8@2 |
| published | Flush ACK then exit | CONFIRMED | K7@1, B8@2 |
| blocked | Write effect, report BUSY and block before insertion | AMBIGUOUS | K7@1, B8@2 |

Publication means the supervisor receives ACK K7 before pipe EOF. For
blocked only, after BUSY require 100 ms of no readable progress and
SIGTERM only that fixture child (return −15). The old worker must be
reaped and its parent pipe ends closed before launching generation 2.

The diagram shows why identical missing replies can hide different
effects. Only the final auditor sees the difference between the first
two rows. Cache insertion is fixed by program order, with no independent
inspection of the dead process's memory.

```mermaid
flowchart TD
  A[GO] --> B{First generation}
  B -->|before| C[EOF without ACK]
  B -->|gap or cached| D[Write K7] --> C
  B -->|published| E[Write K7 and acknowledge] --> F[EOF with ACK]
  B -->|blocked| G[Write K7 and wait] --> H[Deadline and terminate]
  C --> I[Reap and replace]
  F --> I
  H --> I
  I --> J[Reject old generation]
  J -->|No ACK| K[Resolve once and report ambiguity]
  J -->|Prior ACK| L[Retain confirmation]
  K --> M[Write and acknowledge new B8]
  L --> M
  M --> N[Reap and drain separate ledger]
```

Generation 2 receives no cut, original outcome, exit status, cache or
read descriptor. Require STALE K7 on the delayed ADD 1 K7 even in the
before row. No ACK means one read-only recovery request RESOLVE 2 K7.
An empty cache cannot distinguish before from gap. Require AMBIGUOUS K7
and local refusal of a second resolution attempt at limit one. A prior
ACK suppresses both attempts. Never reissue the uncertain ADD under a
new generation. This tests a bounded resolution policy. The separate
retry study covers actual re-execution in a surviving process.

Require a new ADD 2 B8, ACK B8 and exactly one corresponding record in
every row. Readiness alone cannot establish restoration. Measure monotonic
nanoseconds from just before GO to EOF decision or deadline for detection
and from decision through the new ACK for restoration. The first interval
includes primary work, any ACK and the configured wait where applicable.
The second includes retirement, startup, stale rejection and any resolution.
Reaping the successor and final ledger collection follow the endpoint.
One schedule per cut permits no speed ranking or distribution estimate.

## Audit and decision rule

[check.py](check.py) independently enumerates the exact exchanges,
process bindings, ordered clocks, durations, statuses and effect strings.
Only [pin.py](pin.py) is shared for provenance. Require five intact rows,
zero stale admissions and duplicates, no K7 lost after a confirmed reply,
one unexecuted unresolved K7 in before, no surplus output, ten reaped
children and EBADF on all 20 parent control pipe ends and ten ledger ends.
Require 26 explicit mutation rejections covering omission, duplicate, swap,
revision, subject, original, false ACK, exit, lost reply, stale admission,
generation, verdict, limit, fresh reply, duplicate or missing original
effect, missing fresh effect, detection, restoration, clock, signal target,
control pipe, writer, reader, early deadline and excess request.

Any differing observed prediction falsifies that part. Missing evidence,
timeout, pin or control failure leaves the affected conclusion unqualified.
Preserve all partial files and errors. Require zero runner, checker and
wrapper exits and empty stderr. No excluded rows or replacement runs.

If all checks pass, assess the exact registered c2 obligations together
in this one Linux fixture. Retain ambiguity for an unconfirmed
non-idempotent effect across process replacement and require an
effect-coupled record before considering automatic replay. Any duplicate,
unjustified confirmation or stale admission disqualifies that policy.
A later verdict requires independent review of the complete scope.
Neither criterion changes here. This test cannot establish atomic
persistence, writer fencing against concurrent workers, device recovery,
production service guarantees or LLMLang/seL4 behavior.

## Execution only after publication

Verify the protocol commit is reachable from PR #1098. Use a clean
detached checkout at that exact revision. Run once from this directory
with the pinned Linux /usr/bin/python3 3.13.5. Budget 30 seconds total,
five pairs of private workers, two seconds per ordinary wait, four
resolution calls and four refused second attempts. No paid services.

```sh
export OS06_GAP_PROTOCOL="$(git rev-parse HEAD)"
export OUT="$(mktemp -d /workspace/scratch/os06-gap.XXXXXXXX)"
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

Archive every OUT file including empty files, environment and revision.
Replay only check.py against the copied attempts in the same checkout,
compare stdout, stderr and exit. The checker relies on honest host
recording and treats pipe bytes as a bounded independent ledger.
