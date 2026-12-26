# RT-38 OS-05 · Concurrent activation and failed child cleanup

**os-namespace-routing/c1 · unmeasured protocol OS-05-ACT-C1**
Baseline `7d288eb9e8705d4ed6e00b558a1975b579414767`.
The [serial model](../OS-05-C1/REPORT.md) assumed successful one-time
starts. Can two clients share an unfinished activation, observe the same
failure and later reach a fresh service without retaining the failed
binding? A per-request launch could start two children. A cached failure
could block the next open. This tests one candidate LLMLang service
design in a Python host prototype.

## Fixed schedule

[host.py](host.py) holds a single future per binding. Threads A and B
request the synthetic path `/net/socket` at service N. A future is a
shared pending result. A second caller must acquire the same pending
result before the first caller releases the child via standard input.
[service.py](service.py) is a real disposable local child. Replies over
pipes include client, service, process ID and generation. The wire lock
serializes exchanges. Only admission overlaps by design.

```mermaid
sequenceDiagram
    participant A as First caller
    participant B as Second caller
    participant S as Child
    A->>S: Spawn with input gate closed
    B->>A: Join pending result and release gate
    A->>S: Send fail or go
    alt Injected failure
        S-->>A: EOF and exit 23
        A->>A: Reap, close pipes, clear binding
        A-->>B: Shared failure
    else Successful activation
        S-->>A: Ready with generation
        A-->>B: Share service
    end
```

Run [fixture.json](fixture.json) once in order. Exactly six logical
requests, two planned child starts and one final shutdown. The second
wave is a new request pair, not a rerun of the first experiment.

| Wave | Entry order | Required observations |
|---|---|---|
| 1 | A B | Distinct threads join pending generation 1. One owner. Child exits 23 before readiness. Both receive EACTIVATE. Both pipe descriptors are closed and the binding is empty. |
| 2 | B A | Distinct threads join pending generation 2. One owner. Both receive their own N response from the ready child. |
| 3 | A B | Both see an already completed result. No new launch. Both receive responses from generation 2. |
| Shutdown | Owner | Closing input settles the child with exit zero. Both pipe descriptors are closed. |

Rows contain admissions as client, native thread ID, generation, owner
flag and completion flag at entry. Launch records contain PID, generation
and the readiness line. Replies use submission order. Cleanup records
contain PID, wait status, two pipe numbers and two EBADF checks via fstat.
PID reuse across generations is permissible. Warm calls may share one
worker. No wall-clock order is inferred from the reply array.

## Decision and controls

[check.py](check.py) reconstructs an independent fixed schedule ledger
without importing the implementation. It binds host-assigned IDs by
first observation and checks the complete rows. Only [metadata](pin.py),
the Python runtime and recorded observations are shared with the host.
Require the clean trace accepted and all 13 single changes rejected.
These change omission, duplication, order, revision, subject, owner count,
early readiness, failure verdict, descriptor closure, residual binding,
generation, warm launch or shutdown exit. Any clean mismatch rejects
that prediction pending inspection. Missing observations, failed controls
or timeout leave the comparison unresolved. Retain all outputs on failure.

## Execution after publication

Verify ancestry on the fetched shared PR branch. Record both SHAs. Use
a clean detached checkout of the published protocol on Linux with
CPython 3.10 or newer. Run once from this directory. Admission and child
waits allow three seconds each, ticket waits five seconds. Total budget
30 seconds. No paid runners or retries. Archive the entire output folder.

```sh
export OS05_ACT_PROTOCOL="$(git rev-parse HEAD)"
export OUT="$(mktemp -d)"
timeout 30s sh -c '
  python3 -B host.py > "$OUT/attempts.jsonl"
  h=$?
  python3 -B check.py "$OUT/attempts.jsonl" > "$OUT/check.jsonl"
  c=$?
  echo "$h $c" > "$OUT/exits.txt"
  exit $((h || c))
' 2> "$OUT/errors.txt"
echo "$?" > "$OUT/timeout-exit.txt"
```

Keep c1 open. This forced interleaving cannot establish scheduling
coverage, resource confinement, real translator IPC timing, cache
invalidation, LLMLang runtime behavior or seL4 verification. A later
test should interrupt a caller during startup and check owner accounting.
