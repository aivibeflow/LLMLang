# RT-38 OS-05 · Shared activation trace and interrupted control check

**os-namespace-routing/c1 remains open. The comparison is unresolved.**
The host completed six synthetic requests and reaped both children.
The checker accepted the original trace but stopped on the third of
13 required controls. This prevents a positive verdict even though
the host observations match the scheduled outcomes.

## Registration and run

Before execution, both fetched refs `refs/pull/1098/head` and
`refs/heads/research/registry-completion-wave-1` pointed to
`0627bb50de5e39eb856ea42f6c7add599d95adb6`. Both ancestry checks
succeeded. The detached checkout was clean at that exact commit,
tree `599811d0b59f837cabad3c2abb0d77b68f2de1aa`.
The [registered commands](protocol.md#execution-after-publication)
ran once with a 30 second limit under Python 3.12.16 on Linux 6.18.64,
UID 1000. No retry or protocol change followed.

The [serial model](../OS-05-C1/REPORT.md) assumed successful starts.
Here [two threads](host.py) could join one pending activation for a
synthetic service N. The [child](service.py) waited for input before
signalling readiness. The [fixture](fixture.json) forced the second
admission before release in the first two waves. Pipe exchanges were
serialized. This distinguishes sharing a pending activation from
reusing an active process.

## Observed host trace

| Record in [attempts.jsonl](raw/attempts.jsonl) | Admission and response | Resource observation |
|---|---|---|
| 1 | A and B entered generation 1 on threads 55 and 57. Both received EACTIVATE. | PID 56 returned no readiness line and exited 23 as injected. The binding was empty. |
| 2 | B and A entered generation 2 on threads 58 and 60. Both received their own N reply. | PID 59 reported READY and remained live. |
| 3 | Both admissions on thread 61 saw an already completed result. | Both replies named PID 59 and generation 2. No launch was recorded. |
| 4 | Shutdown after the final pair | PID 59 exited zero. |

```mermaid
flowchart LR
    P[Pending generation 1] -->|child exit 23| E[Empty binding]
    E -->|new pair| Q[Pending generation 2]
    Q -->|ready| A[Active generation 2]
    A -->|warm pair| A
    A -->|exit 0| S[Stopped]
```

Both wait receipts record closed parent pipe descriptors 4 and 5.
The host checked EBADF with fstat after each close. Descriptor numbers
were reused across generations. These snapshots cover the recorded
pipes only. The final pair provides no evidence of overlapping work.
The service label /net/socket is a string sent over a pipe.

## Why the controls stopped

The [checker output](raw/check.jsonl) contains clean acceptance and two
count rejections for omission and duplication. The order control swaps
waves 1 and 2. In [check.py](check.py) line 35 the ledger reads the first
row's cleanup receipt before validating its wave. The new first row
describes a live child and carries null cleanup. Indexing it at line 23
raises TypeError. The control loop handles ValueError only. The
[traceback](raw/errors.txt) identifies this path.

Of 13 controls, two were rejected as expected, one crashed the checker
and ten were never reached. The crash cannot count as rejection.
[Exit codes](raw/exits.txt) were 0 for the host and 1 for the checker.
The [wrapper returned 1](raw/timeout-exit.txt). No timeout occurred.

From this directory use `sha256sum -c archive.sha256` to check the
unaltered output files and frozen inputs. This checks preservation only.
The registered checker shares [metadata](pin.py) and host observations
with the producer. Its incomplete run leaves the independent check open.

## Next discriminating test

Publish a separate revision that checks wave identity and receipt shape
before indexing. Require an explicit rejection for swapped waves and
a missing cleanup receipt, then repeat the complete registered comparison
after publication. Preserve this failed run. The observations cover one
forced Python schedule. They establish no general cleanup guarantee,
resource confinement, LLMLang runtime semantics or seL4 implementation.
Real translator timing and cache invalidation remain open under c1.
