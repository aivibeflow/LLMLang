# OS-06-MATCHED-C1 · Six recovery policies for a counter and a terminal

**os-recovery/c1 · prospective private Linux comparison** at
`2a3720952fd8b85bb1027f64e72b0ab05c5c24f8`.

Can each policy recover the acknowledged service state, and what rollback
can a caller observe while actual effects remain? The [append](../OS-06-APPEND-C1/REPORT.md)
and [handoff](../OS-06-HANDOFF-C1/REPORT.md) studies used different
mechanisms. Exclude those results from all rows. Use one source, one
receiver implementation and the same acknowledged boundary per subject.
The LLMLang design question is which evidence a successor needs before
claiming a recovery point. This protocol leaves c1 open and preserves
the [separate c2 review](../OS-06-GAP-C2/C2-REVIEW.md).

## Frozen subjects and matched boundary

Use [fixture.json](fixture.json) in subject order, then policy order.
[host.py](host.py) creates fresh descriptors per cell. [worker.py](worker.py)
runs source v1 with a scalar state, and target v2 with a typed JSON object
containing unit and value. These are two fixture schemas in one revision.

1. **Counter.** Add 2, 5, 11 in order to an initially zero eight-byte
   unsigned little-endian register in a private Linux memfd. The primary
   reads and writes that register and tracks its local sum. Independently
   sample the register initially and after each ACK. Expect 0, 2, 7, 18.
2. **Character device.** Write AX, bravo and Z9! as three ASCII records,
   each terminated by LF, through the slave of a newly allocated Linux
   pseudoterminal. Verify a character device and terminal, set raw mode
   and require output processing off. Each successful write advances the
   local byte cursor. Drain the master after each ACK and before the next
   operation. Require the exact bytes and cumulative lengths 3, 9, 13.
   The receiving endpoint stores the bytes in a separate volatile memfd
   spool. A reconstruction can consult that spool. The PTY itself supplies
   no historical readback. Require no additional readable output at end.

The receiver spool mirrors the raw peer reads. The checker uses the peer
reads directly. For the counter it decodes the parent's register samples.
Neither series derives actual effects from ACKs. The two devices use
different units and must never be summed. Qualification inspected the
system Python APIs and raw mode flags on an unrelated empty PTY only.

## Policies and predictions

Stop input after three acknowledgements and three endpoint observations.
The first five arms request immediate source exit 41. Migration uses
cooperation at the same settled boundary. The diagram identifies the
state channels and the common publication gate.

```mermaid
flowchart TD
    S[Source v1] --> E[Counter register or PTY peer]
    E --> L[Parent observations]
    E --> A[Register or receiving spool]
    S --> R[Checkpoint or journal]
    S --> B[Live replica receives two deltas]
    S --> M[Reject v1 import, resume, convert and stage]
    A --> V[Target v2]
    R --> V
    B --> V
    M --> V
    C[Cold zero] --> V
    V --> P[Publish after source reaped]
    P --> Q[Read state and quote next value]
    L --> O[Independent prefix and rollback check]
    Q --> O
```

Each table entry in the last two columns is **retained / rolled back**
in its own units. Prefix is the number of complete operations retained.
These are required exact points, including deliberately lossy controls.
No loss of an external effect is permitted.

| Policy | Sole recovery input | Prefix | Counter | PTY bytes |
| --- | --- | ---: | ---: | ---: |
| cold | None | 0 | 0 / 18 | 0 / 13 |
| rebuild | Current register or complete receiver spool | 3 | 18 / 0 | 13 / 0 |
| checkpoint | V1 scalar captured after operation 1 | 1 | 2 / 16 | 3 / 10 |
| journal | Replay all three key and amount records in a separate log | 3 | 18 / 0 | 13 / 0 |
| replica | Live v2 standby applies deltas 1 and 2, withhold delta 3 | 2 | 7 / 11 | 9 / 4 |
| migration | Explicit schema conversion after resuming the old generation | 3 | 18 / 0 | 13 / 0 |

The checkpoint and journal use independent recovery files, sampled after
each operation. Journal entries follow the effect and precede its ACK.
The replica starts before any operations, confirms each delivered delta
and is promoted in place. The migration source quiesces and exports
v1:N. A strict JSON target must reject that input with INCOMPATIBLE and
exit 65 before publication. Require the resumed old source to return its
unchanged value, quiesce again and supply a fresh export. Convert to
typed JSON, require a second candidate to stage it, retire v1 with exit
zero and publish v2. No target publishes before source settlement.
Migration is a planned update. Its rejection tests rollback of control
to the source separately from loss of acknowledged state.

Each published target returns its typed state and computes a read-only
quote of value plus seven. Require exit zero. This tests service state
without replaying an effect. Require identical authority bytes at the
boundary and after the query and unchanged recovery stores. The new
target receives only the recovery input specified for its arm. Rebuild
inherits a writable descriptor but only reads it in the frozen code.

## Independent check and decision

[check.py](check.py) shares only [pin.py](pin.py) for provenance. It
enumerates the exact roster, requests and responses, validates bindings,
source records, grants, raw captures, statuses and cleanup. It derives
a prefix history from observed endpoint bytes, checks the target against
the designated prefix and recomputes rollback as the final observed
value minus retained value. Report missing operations as three minus
prefix, with raw units alongside. Compare all six policies within each
subject. Describe the two matched sets separately. One fixed schedule
per subject gives no sampling distribution or performance ranking.

Require all 12 traces and 29 explicit mutation rejections covering
omission, duplicate, reorder, revision, digest, unit, policy, counter,
device, translation, request, same-length corruption, extra output,
descriptor grants, acknowledgement, checkpoint, journal, replica,
incompatible admission and status, resumption, exit, verdict, quote,
authority, late effect, unread output, pipe and closure. Require no
trailing worker output and EBADF for all closed parent descriptors.
A contrary observed prefix, rollback, effect or lifecycle event falsifies
the corresponding prediction. Report every mismatch. Missing or invalid
evidence, failed controls, pin failure or timeout leave affected claims
unqualified. No exclusion or retry. Full support requires zero host,
checker and wrapper status and empty stderr.

## Single run after publication

Verify the exact protocol SHA reachable from PR #1098. Use a clean
detached checkout there. Run once from this directory under the pinned
Linux /usr/bin/python3 3.13.5. Budget 30 seconds total, 12 cells, 26
private children including two expected refusals, 36 operations, one
second per PTY readiness wait and two seconds per normal process wait.
No paid services or network in the experiment.

```sh
export OS06_MATCHED_PROTOCOL="$(git rev-parse HEAD)"
export OUT="$(mktemp -d /workspace/scratch/os06-matched.XXXXXXXX)"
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

Archive all OUT files including empty files, partial records, revision
and environment. Replay only check.py against archived attempts in the
same checkout and compare stdout, stderr and exit. The checker trusts
host capture. Endpoint snapshots cannot exclude transient writes.
The comparison covers serial process recovery with a surviving parent
and receiver. It cannot establish physical persistence, power failure
safety, real hardware behavior, concurrent fencing, crash atomicity,
full post-recovery device service or LLMLang/seL4 implementation.
