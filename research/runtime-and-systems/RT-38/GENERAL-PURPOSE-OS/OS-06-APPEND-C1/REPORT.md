# RT-38 OS-06 · Recovering a counter after an unacknowledged append

**os-recovery/c1 · partial evidence.** The first two interruption points
produced identical replies and checkpoint bytes but different device
contents. Reading the retained records let the replacement distinguish
a missing append from an existing one in this serial Linux prototype.
Both policies that ignored those records refused the replay. Their
refusals avoided duplicates while leaving the missing append unresolved.

## Registration and boundary

Both fetched refs `refs/pull/1098/head` and
`refs/heads/research/registry-completion-wave-1` pointed to
`08480af175dd6f074bcc60cb646d161fbef75680` before execution. Both ancestry
checks succeeded. The clean detached checkout had tree
`c28ff075fdca14de000ef2a93a90925929a3a6e6`.
The [registered commands](protocol.md#once-after-publication) ran once
on Linux 6.18.64, Python 3.12.16, UID 1000. Nine cases used 18 child
processes with a three second child limit and a 30 second overall limit.
No retries, timeouts or unexpected exits occurred.

Each [case](fixture.json) used two fresh private memory files. The parent
held them open across the [worker](worker.py) exit and read their bytes
after each generation. One modeled a device with one line per append,
the other held a checkpoint of 1. The replacement received the same
queries in every case, without the exit code, cut or acknowledgements.
Both descriptors were inherited. The choice to consult the device
belonged to the algorithm. No access isolation was tested.

```mermaid
flowchart LR
    A[Two acknowledgements and checkpoint 1] --> B[Two retained records]
    A --> C[Three retained records]
    B -->|reconstruct| D[Apply 03:C once]
    C -->|reconstruct| E[Recognize existing 03:C]
```

## Observations

The [raw evidence](raw/attempts.jsonl) records each request, child exit,
stdout, stderr, device and checkpoint contents. The cut is relative to
the third append. Before means exit 41 before writing, after means exit
42 after writing but before acknowledgement, and replied means exit 43
after flushing the acknowledgement. Publication only means flushed
stdout. Each replacement exited zero.

Rollback is the number of initial device records minus the restored
counter, measured before processing either query. Unacknowledged counts
initial records lacking a corresponding reply. The last two query columns
give the verdicts for exact replay and conflicting reuse of ID 03.

| Policy | Cut | Initial records | Unacknowledged | Restored | Rollback | 03:C | 03:X | Final records | Duplicates |
|---|---|---:|---:|---:|---:|---|---|---:|---:|
| Cold | before | 2 | 0 | 0 | 2 | AMBIGUOUS | AMBIGUOUS | 2 | 0 |
| Cold | after | 3 | 1 | 0 | 3 | AMBIGUOUS | AMBIGUOUS | 3 | 0 |
| Cold | replied | 3 | 0 | 0 | 3 | AMBIGUOUS | AMBIGUOUS | 3 | 0 |
| Checkpoint | before | 2 | 0 | 1 | 1 | AMBIGUOUS | AMBIGUOUS | 2 | 0 |
| Checkpoint | after | 3 | 1 | 1 | 2 | AMBIGUOUS | AMBIGUOUS | 3 | 0 |
| Checkpoint | replied | 3 | 0 | 1 | 2 | AMBIGUOUS | AMBIGUOUS | 3 | 0 |
| Reconstruct | before | 2 | 0 | 2 | 0 | APPLIED | CONFLICT | 3 | 0 |
| Reconstruct | after | 3 | 1 | 3 | 0 | RETAINED | CONFLICT | 3 | 0 |
| Reconstruct | replied | 3 | 0 | 3 | 0 | RETAINED | CONFLICT | 3 | 0 |

No existing record disappeared. The cold and checkpoint policies returned
AMBIGUOUS for all 12 of their queries by design, even after a published
reply. This was a worker decision. Linux supplied no ambiguity verdict.
Reconstruction applied one missing operation, recognized two retained
operations and rejected all three conflicting payloads. No final device
contained 03:X. For a candidate LLMLang service, a checkpoint count alone
cannot identify which payload was committed. This fixture makes the
operation ID and payload part of the effect itself.

## Independent checks and limits

The [registered oracle](check.py) compared all 18 lines with an independent
table of byte prefixes, results and exits. It accepted the clean trace
and rejected all 13 [mutations](raw/check.jsonl) at the required positions.
[Host and checker exits](raw/exits.txt) and the [wrapper exit](raw/timeout-exit.txt)
were zero. [Stderr](raw/errors.txt) was empty.

From this directory run `python3 -B audit.py` to reconstruct the table
from the archive. The [post-run audit](audit.py) counted the retained
records and replies and replayed decisions by matching IDs and payloads.
It agreed with the table. Both checks depend on the [parent's sampling](host.py)
and Python. The registered checker shares [input identification](pin.py)
with the host. Sampling after each generation cannot exclude transient
changes between the two queries.

**Both criteria remain open.** For c1, compare a separate journal,
standby replica and planned migration at the same cuts. Test independent
device persistence. For c2, measure detection and restoration separately
and test stalls, stale writers and resource settlement. Memory files
survived through a live parent only. The trace establishes no power-loss
durability, torn-write handling, simultaneous-writer safety, kernel
implementation or seL4 proof.
