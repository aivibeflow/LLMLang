# OS-09-READ-C1 · Two positioned reads through a service replacement

**os-integrated-read/c1 · prospective host experiment** at
`dba7d562ae8caf2b4c150cd7dcb44d7a625b1cc6`.
Can clients retain a read-only open identity when the name is rebound
and the serving generation changes? This is the [OS-09 matrix](../README.md#os-09-integrated-read-across-replacement).
It combines outstanding reads, a live version change and server failure
in a single trace. Earlier routing or recovery results supply no cells.

## Clients and scope

Use [fixture.json](fixture.json) once, first the native API pair and
then the ELF pair. Each client is a single-threaded process that blocks
on its own request pipe. The native client calls a small broker API.
The second profile runs two instances of the same frozen direct-syscall
static x86-64 Linux executable under the instruction subset in
[client.py](client.py). This process interprets MOV and SYSCALL for this
one image and translates calls into broker requests. Neither client
receives the fault label. No FUSE mount, system interception or external
filesystem target is involved.

No prior OS-07 executable was present at the baseline. Freeze the
[OS-07 workload](../README.md#os-07-compatibility-environments) here
using [build.py](build.py) and [reader.hex](reader.hex). Decoded size
4,224 bytes, SHA-256
`6a6391b6c50705b5d1cdcb6d2c319577253fa1fe02fd638ebe7da7672a0a24d1`.
Before publication only build the bytes and inspect generic prerequisites.
After both matrices, run that exact image directly on Linux in a separate
no-fault pair. Only standard streams are inherited, so the first open
and dup must return 3 and 4. Both instances send a 32-byte open barrier
before receiving an eight-byte little-endian offset on stdin. Rebind
between the barriers and the offsets. Compare the direct output with
the same independently predicted binary transcript used for the normal
interpreted case. A mismatch disqualifies the ELF result.

The final 96 bytes contain eight buffer bytes (first read, positioned
read, next shared read, invalid read, three fresh bytes, zero padding)
and eleven signed little-endian 64-bit returns for openat, dup, read,
pread64, read, close, invalid read, close, openat, read and close.
The barrier is the first 32 bytes of this layout before pread64.
Require unchanged zeroed destinations on error. Direct Linux execution
covers normal rebinding only. Faults exercise the fixed interpreter and
real Linux worker processes. This test cannot qualify a general ABI,
native kernel syscall interception, an LLMLang client or the c2 target
and upstream comparison. Those profiles remain unavailable here.

## Frozen service schedule

Each cell creates a fresh private directory representing the root.
The relative path cloud/report denotes /cloud/report inside it. Two
distinct files contain exactly ABC and XYZ. Open ABC twice read-only
(objects 10, 11). The ELF duplicates each descriptor. Read A first,
then submit q0 at offset 0 and q1 at offset 2 for one byte, with shared
position 1. [host.py](host.py) admits both except at capacity one.
Wait for all admitted [server](server.py) queue acknowledgements at
generation 41 before replacing the path with XYZ. Check inode identity
within each cell. A retained hard link permits explicit purge by
truncating only the old private file. Revocation is broker policy.
Restoration failure uses a missing private route file.

The late schedule below distinguishes a real published reply from a
fresh completion containing the same byte. Both clients remain blocked
while the broker reaps the old worker and queues the requests again.

```mermaid
sequenceDiagram
    participant C as Client pair
    participant H as Broker
    participant A as Server 41
    participant B as Server 42
    C->>H: Two v1 opens and positioned requests
    H->>A: Queue both reads
    A-->>H: Both outstanding
    Note over H: Rebind to v2
    A->>H: Publish q0 into leased slot
    Note over H: Hold packet, crash and reap 41
    H->>B: Requeue both against original handles
    Note over H: Reject delayed 41 packet
    B->>H: Publish v1 bytes
    Note over H: Reap 42 and release slots
    H->>C: Settle each request once
    C->>H: Reopen v2
```

| Cell in each profile | Fixed variation | Required positioned result q0, q1 |
| --- | --- | --- |
| normal | Rebind only | A, C |
| early | Crash before publication, recover with retained v1 | A, C |
| late | Hold published q0 across restart, reject STALE | A, C |
| purge | Crash and remove v1 data | LOST, both −5 |
| revoke | Crash and withdraw broker read permission | REVOKED, both −5 |
| failed | Crash and fail route restoration with ENOENT | RESTORE_FAILED, both −5 |
| cancel | Cancel admitted q0 before delivery and discard its real reply | −125, C |
| full | Capacity one, refuse q1 without leasing a slot | A, −11 |
| reverse | Publish and settle q1 first | A, C |
| repeat | Crash before publication twice, exhaust one restart | EXHAUSTED, both −5 |

Errors are raw Linux EIO, ECANCELED and EAGAIN respectively. Preserve
the four different internal EIO causes. These reads have no ambiguous
external write effects. Record refused requests separately. Only the
generation with a pending matching token may complete a read. A slot is
a private one-byte memfd per accepted request. The server receives
read-only file handles and writable slots. It performs actual pread
and pwrite. The broker checks slot bytes before considering each packet.
Require return code 41 on injected crashes and zero on orderly exits.
No slot is released until all processes holding its writable grant have
exited. This is serial settlement, without concurrent fencing claims.

Require position 1 at settlement and a subsequent B on the same open
description, except after loss, revocation, failed restoration or
exhaustion where the follow-up must also fail with EIO. For ELF require
EBADF (−9) on the closed original. Both clients close old handles and
open new objects 20 and 21 through the broker. Require the new inode,
read-only access and XYZ in full. Require no trailing bytes, pending
entries, open handles, leased slots, unconsumed results, live children
or remaining temporary directory. Verify closed parent descriptors with
EBADF. Preserve all event timestamps from monotonic_ns. The direct
control records process barriers and raw stdout without broker leases.

## Decision, controls and budget

[check.py](check.py) shares only provenance from [pin.py](pin.py).
It uses its own literal byte store, roster and outcomes. It binds
request IDs, object identity, rights, offsets, ordered messages, raw
errors, exact data, dynamic PID and inode relationships, final store
contents and resource receipts. Require 20 complete matrix traces plus
one direct pair. Per profile expect 20 submissions, 19 admissions,
one refusal, ten returned bytes, eight EIO results and one cancellation.
Compare matched schedules by client outcome. No pooling, timing ranking
or statistical claim from one run per schedule.

Require 34 explicit rejections covering missing, duplicate, swapped and
misidentified evidence, clock, object, version, rights, offset, request,
data, position, loss, revocation, restoration, errno, stale admission,
cancellation, queue, order, limit, handle settlement, frame, exit,
descriptor, balance, cleanup, binary output, final store and double
settlement. A wrong byte, fallback by name, false admission, resource
leak or any contrary observation falsifies that prediction. A missing
profile, failed control, timeout or pin mismatch leaves affected claims
unqualified. Recommend retaining the original identity and checking
generation and pending status only if the entire matrix and direct
control pass. No criterion changes in this registration.

After verifying publication on PR #1098 use a clean detached checkout
of that exact SHA. Run once from this directory with the pinned Linux
x86-64 system Python 3.13.5. Budget 30 seconds, 40 client processes,
26 server processes, two direct ELF children and two seconds per normal
wait. No paid resources, seeds, extra attempts or exclusions.

```sh
export OS09_READ_PROTOCOL="$(git rev-parse HEAD)"
export OUT="$(mktemp -d /workspace/scratch/os09-read.XXXXXXXX)"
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

Require zero exits and empty stderr. Preserve all OUT files, including
partial evidence and failures. Replay only check.py on archived attempts
in the same pinned checkout and compare stdout, stderr and exit. Honest
host capture, scheduling and the fixed translator remain assumptions.
