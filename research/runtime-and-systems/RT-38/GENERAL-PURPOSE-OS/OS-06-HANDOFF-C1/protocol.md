# RT-38 OS-06 · Separate journal, live standby and planned migration

**os-recovery/c1 · prospective Linux process comparison.** Baseline
`0150672004c3eecd493ea88abc8270e2a2bf9769`. Which copy of a counter
and its operation IDs can distinguish a lost reply from a missing effect?
The [previous experiment](../OS-06-APPEND-C1/REPORT.md) reconstructed
from the device itself. Here neither worker reads the device. A parent
retains a private Linux memfd as an independent append ledger. Recovery
uses a separate journal, a living standby or a cooperating source.

## Frozen schedule

Run [fixture.json](fixture.json) in policy order, then cut order within
each policy. Each case starts with fresh empty memory files. A source
appends 01:A, 02:B and conditionally 03:C, each with LF. The first two
are acknowledged. Acknowledgement means flushed output received by the
parent. The cuts are before the third append, immediately after that
effect before any completion record or reply, and after its reply.
After source exit the successor receives 03:C then 03:X without the
cut, source exit code, device bytes or acknowledgements.

- Journal writes a separate P intent before each effect and a C commit
  after it and before replying. The source calls os._exit(41, 42 or 43
  respectively, one status per cut). Start a fresh successor after
  reaping the source. Count commits only. An unmatched intent makes
  absent identifiers uncertain. The device and journal have no joint
  transaction.
- Standby starts before the source. It stages each preceding operation
  through a pipe when the next operation begins. The source waits for
  staging before continuing. The last operation is deliberately never
  drained on crash. Use the same three abrupt exits. A promoted standby
  conservatively refuses unknown identifiers. The lag is a policy choice.
- Migration starts a candidate before the source. At the corresponding
  boundary the source stops processing, transfers its complete settled
  sequence, waits for staging and exits normally with status zero.
  These are planned pauses at matching effect and reply boundaries.
  They do not model a crash or a failed transfer.

```mermaid
flowchart LR
    A[Source] -->|append| D[Device memfd]
    A -->|intent and commit| J[Journal memfd]
    J --> N[Fresh successor]
    A -->|lagged deltas| S[Live standby]
    A -->|quiescent snapshot| M[Migration candidate]
    P[Parent] -->|sample after source and successor exits| D
    P -->|sample at the same boundaries| J
```

The [parent](host.py) records ordered pipe messages, PIDs, wait statuses
and actual device and journal bytes after both exits. Only after the
source has exited does it promote the successor. The [workers](worker.py)
share a file offset through descriptor inheritance. Access is serialized
by the protocol. There is no kernel-enforced writer fencing. The standby
and migration candidates hold the device descriptor while waiting.

## Independent predictions and decision

The [oracle](check.py) uses a separate table of recovery points, exact
byte prefixes, expected pipe order and responses. Shared dependencies
are Python, [input identification](pin.py) and parent observations.
Each cell gives restored count / rollback in records / exact replay.
Rollback equals original device lines minus the restored count before
either query. A means AMBIGUOUS, R RETAINED and P APPLIED.

| Policy | Before (2 effects, 2 replies) | After (3, 2) | Replied (3, 3) |
|---|---|---|---|
| Journal | 2 / 0 / A | 2 / 1 / A | 3 / 0 / R |
| Standby | 2 / 0 / A | 2 / 1 / A | 2 / 1 / A |
| Migration | 2 / 0 / P | 3 / 0 / R | 3 / 0 / R |

Require uncertainty exactly for A. Follow A with AMBIGUOUS for 03:X,
otherwise require CONFLICT. Only P may increase device length, by one
03:C. Require zero missing prior effects, duplicate IDs and 03:X effects.
All successors exit zero. Reconstruct these metrics per case from bytes
and messages. A complete disagreement falsifies the corresponding
prediction after review. Require all nine clean records and 15 evidence
mutations rejected at their specified positions, including missing and
duplicate rows, reordering, revision, policy, missing effect, invented
commit, wrong acknowledgement, stale replica, changed verdict, wrong
payload, duplicate append, lost transfer, wrong restoration and exit.
Unexpected errors, incomplete evidence or missed controls leave the
affected comparison unresolved. Preserve every failure.

For a descriptive six-policy table use the earlier [archive](../OS-06-APPEND-C1/raw/attempts.jsonl)
at commit `69c5b10b0eddb4d1e8696b52f7fb1595e24cf2c1`, SHA-256
`b30383e6ab8421b1a8887f2f3595bedb1c58aa251eeced05727e9572fab52c5c`.
Verify its digest, roster and initial effects and replies before pairing
by cut. Keep its three policies explicitly historical. Execution versions
differ. Do not pool runs or infer performance or population statistics.

## One run after publication

Record both the fetched PR tip and the published SHA, prove ancestry
and use a clean detached checkout of the published commit. From this
directory run once on Linux with /usr/bin/python3 CPython 3.13.5 and
memfd_create. The executable digest is pinned in pin.py. Two children
per case, eighteen total, two seconds for each explicit exit wait and
thirty seconds overall including the checker. No retries or paid resources.
Capture all files in the output directory including partial runs.

```sh
export OS06_HANDOFF_PROTOCOL="$(git rev-parse HEAD)"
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

Keep both criteria open pending review. This Linux prototype cannot
establish power-loss durability, real device recovery, failed migration
rollback, stale writer exclusion, LLMLang implementation or seL4 proof.
