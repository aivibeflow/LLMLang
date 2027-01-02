# RT-38 OS-05 · Activation after a shared startup failure

**os-namespace-routing/c1 · partial evidence.** In one forced Linux
schedule two callers received the same startup failure. A later pair
obtained replies from one fresh process, and the next pair reused it.
The amended checker accepted the old trace and the new trace separately.
The [original checker failure](../OS-05-ACT-C1/REPORT.md) remains recorded.

## Registration and scope

Both fetched refs `refs/pull/1098/head` and
`refs/heads/research/registry-completion-wave-1` resolved before execution
to `7dea0beb2aabc5b3dac47f3de8520a7b591391c7`. Both ancestry checks
passed. The clean detached checkout used that commit, tree
`66c0f488c74b9822d81d84052e6548784f1f2069`. The two [registered blocks](protocol.md#once-after-publication)
ran once each under Linux 6.18.64, Python 3.12.16 and UID 1000.
The archive check had 10 seconds and the fresh host/checker pair had
30 seconds. No timeout or retry occurred.

[host.py](host.py) assigns one pending result to a synthetic service
binding. It gates [child](service.py) readiness on admission of the second
caller. This makes a duplicated launch, a retained failure or a premature
readiness claim distinguishable in the [fixed schedule](fixture.json).
The service name is a message payload. Communication uses local pipes.

## Archive recheck

The [original trace](../OS-05-ACT-C1/raw/attempts.jsonl) came from
`0627bb50de5e39eb856ea42f6c7add599d95adb6` and was archived at
`51d4a6868becc1c27311fae98bdf4ff6f9f9b444`.
Its SHA-256 remained
`30bad8ba45d2f8c4b0a7bad3ee273ba30743b1a5c5fe4a0cfb6223793b683db2`.
The [new archive receipt](raw/archive/check.jsonl) records acceptance
and 14 of 14 required rejections. The [exit](raw/archive/exit.txt) was
zero and [stderr](raw/archive/errors.txt) empty. This step launched no
service. The old checker still has its original [TypeError](../OS-05-ACT-C1/raw/errors.txt)
and only two successful mutation rejections.

## Fresh host observation

The [fresh trace](raw/fresh/attempts.jsonl) has SHA-256
`70ae0970667346ad87e49e6779a58ad90430a13329ef6f5222901318274a36ab`.
Six requests yielded two injected failure responses and four successful
replies. The two launches belong to sequential generations.

| Wave | Admission evidence | Outcome |
|---|---|---|
| 1 | A and B on threads 81 and 83, one owner, pending generation 1 | PID 82 exited 23 before readiness. Both received EACTIVATE. The binding cleared. |
| 2 | B and A on threads 84 and 86, one owner, pending generation 2 | PID 85 announced readiness and replied to each client with its own label. |
| 3 | A and B on threads 87 and 88, completed generation 2 | Both received replies from PID 85 with no new launch. |

```mermaid
flowchart LR
    First[Two pending requests] -->|exit 23| Empty[Binding cleared]
    Empty -->|new pair| Ready[PID 85 ready]
    Ready -->|warm pair| Reuse[PID 85 reused]
    Reuse -->|exit 0| Closed[Shutdown]
```

Both child waits completed. At each cleanup the host recorded EBADF
for parent pipe descriptors 4 and 5 after closing them. Descriptor
numbers were reused. This checks the two reported descriptors only.
The [fresh checker receipt](raw/fresh/check.jsonl) records acceptance
and 14 of 14 required rejections. Both [program exits](raw/fresh/exits.txt)
and the [wrapper exit](raw/fresh/timeout-exit.txt) were zero.
[Stderr](raw/fresh/errors.txt) was empty.

## Independent checks and limits

The [amended ledger](check.py) validates wave identity before inspecting
receipts. In each check the swapped waves produced `wave-order` and
the deleted receipt produced `cleanup-shape`. Both ordered lists matched
all prescribed reasons. These are evidence mutations, not additional
host trials. The checker shares [input identification](pin.py) and the
Python runtime with the producer.

From this directory run `sha256sum -c archive.sha256` and
`python3 -B audit.py` to inspect stored evidence without launching a child.
The [post-run audit](audit.py) reconstructs ownership and expected replies
from binding state and the fixture, checks the transitions against the two
traces and verifies the logged verdicts and exits. It uses the recorded
events and cannot independently observe kernel operations.

**c1 remains open.** The forced admission order and serialized pipe
exchanges do not establish general concurrency behavior or latency.
The next test should cancel the owner before readiness and account for
the waiting client, child and pipe lifetime. Owner limits, invalidation
and real translator timing remain untested. This provides no LLMLang
runtime, seL4 implementation or kernel proof. c2 is unchanged.
