# RT-38 OS-05 · Two client roots and translator launches

**Stage 6 · os-namespace-routing/c1 · partial evidence.** In a serial
lookup model, both policies returned the same target and object for all
48 paired opens. The delegated path took one extra message in every pair.
Its reply travels through the root by construction. This isolates a design
choice for LLMLang services. Test a direct reply before using this count
to choose a namespace architecture.

## Registration and scope

The [protocol](protocol.md) and four scripts were published together at
`f402292ef26a8a681434d7b13546ff98e23e8df5`. Before execution, both
`refs/pull/1098/head` and `research/registry-completion-wave-1` resolved to
`db2db1917166a4021e05a36a525ec68df36b72dd`. The command
`git merge-base --is-ancestor f402292ef26a8a681434d7b13546ff98e23e8df5 db2db1917166a4021e05a36a525ec68df36b72dd`
succeeded. The study files were unchanged between these revisions.
The single run used the clean detached protocol commit, Python 3.12.16,
the [registered shell commands](protocol.md#reproduction-after-publication)
and a 30 second limit. No retries or paid runners. The earlier design
baseline in the protocol predates registration.

The central policy indexes full paths by root. Delegated lookup splits
the prefix and sends the remaining name to the selected server.
Each arrow below costs one modeled message. A dormant server also needs
a request and acknowledgement before forwarding.

```mermaid
flowchart LR
  C[Client] -->|full path| V[VFS] -->|leaf| T[Target]
  T -->|direct reply| C
  D[Client] -->|full path| R[Root] -->|suffix| S[Target]
  S -->|object| R -->|relayed reply| D
```

## Observations

Every profile has six first opens and six repeat opens per policy.
Counts below sum messages within each group. Launches are per policy.
The [ordered traces](raw/attempts.jsonl) include requests, credentials,
rights, replies, server identities, revision and input hashes.

| A overrides | Central cold | Central warm | Delegated cold | Delegated warm | Cold launches | Warm launches |
|---|---:|---:|---:|---:|---:|---:|
| None | 20 | 18 | 26 | 24 | 1 | 0 |
| Interpreter | 20 | 18 | 26 | 24 | 1 | 0 |
| Socket | 22 | 18 | 28 | 24 | 2 | 0 |
| Both | 22 | 18 | 28 | 24 | 2 | 0 |
| Total | 84 | 72 | 108 | 96 | 6 | 0 |

A read of the name `/data/report` selected ABC in RA and XYZ in RB.
Only A selected custom or filtered when the respective override was
enabled. B always retained stock and direct. The active interpreter
change never required a launch. Without a socket override, A launched N
and B's first open reused it. With the override A launched F and B still
had to launch N. A cold client can therefore reach an already live server.
For example, compare central opens 9–10 and 33–34.

Central used 156 messages for 48 opens and delegated used 204 for 48.
The [paired differences](raw/check.json) are all +1 in the direction
delegated minus central. Six launches per policy each added two messages.
These are exact counts over the frozen roster. No population inference,
elapsed lookup time or execution cost on a kernel follows from them.

## Checks and remaining work

The [registered checker](check.py) derives expected rows from a separate
full-path table and first occurrence per target. It accepted the intact
trace. All [ten controls](raw/controls.jsonl) from [mutate.py](mutate.py)
were rejected, including the changed verdict with fixed inputs.
The [three exits](raw/exits.txt) and [timeout wrapper](raw/timeout-exit.txt)
were zero and [stderr](raw/errors.txt) was empty.

From this directory run `python3 -B audit.py` to check the archive without
running the experiment. This [post-run audit](audit.py) rebuilds ordered
node paths and payloads from the roster, tracks live targets, counts
launcher destinations and message list lengths, and compares the paired
differences and control log with the archived outputs. It agreed on every
row. It shares the written fixture assumptions and Python runtime.
The registered checker also shares [input identification](pin.py) with
the producer. A changed count control tests evidence rejection only.

**c1 remains open.** No route cache, concurrent launch, actual IPC,
activation failure, cleanup or invalidation was exercised. Next, race
two first opens of N on separate clients, inject one failed launch,
check cleanup and time cold, warm and invalidated opens on live servers.
**c2 remains open.** No descriptor survives an open in this model.
Rebind RA with a retained handle and compare old and new reads and rights
before testing cycles, traversal, symlinks and denial. The message tags
do not enforce authority. No result establishes an OS implementation,
seL4 integration, isolation or any proof under proposed ADR-084.
