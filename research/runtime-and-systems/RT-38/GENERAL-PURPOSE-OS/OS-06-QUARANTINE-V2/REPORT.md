# RT-38 OS-06 · Counter recovery on sealed incomplete and duplicate histories

**os-recovery/c1 · partial evidence.** Reversing two conflicting values
for ID 02 reversed which request the original worker treated as retained.
The strict reader refused both orders and published no counter. It also
refused both incomplete tails and the identical duplicate. Both readers
agreed on the one complete history with unique IDs.

## Registration and prerequisites

Both fetched refs `refs/pull/1098/head` and
`refs/heads/research/registry-completion-wave-1` pointed to
`7bc01268716bf3555260a1fdbe21a3c91ffe85c6` before execution. Both ancestry
checks succeeded. The clean detached checkout used tree
`4dd3300ff3cc2f1c2a6841a754f46141fc5ae9aa`. The [registered commands](protocol.md#independent-check-and-decision)
ran once with /usr/bin/python3, CPython 3.13.5 on Linux 6.18.64 x86_64,
UID 1000. Each child had two seconds within a 30 second total limit.
No retry, timeout or change to the [first setup failure](../OS-06-QUARANTINE-C1/REPORT.md)
occurred.

The [prerequisite receipt](raw/errors.txt) matched the [qualified environment](qualification.json).
The empty memory file stayed empty and its seal mask went from 0 to 15
with return code zero. This receipt was the only wrapper stderr.
The [host](host.py) sealed each of six private inputs before either
child ran. All twelve records show mask 15 and the same bytes before
and after each child. The host and checker [exited 0 and 0](raw/exits.txt).
The [wrapper exited 0](raw/timeout-exit.txt). Every child stderr was empty.

## Paired outcomes

The [ordered traces](raw/attempts.jsonl) include both replies per child,
input hashes, bytes and exit status. R means RETAINED and C means
CONFLICT for queries 02:B then 02:X. An incomplete tail either lacked
only the final LF or ended immediately after the colon.

| Fixture | Original count | Original replies | Strict status | Strict count | Original / strict exits |
|---|---:|---|---|---:|---|
| clean | 2 | R, C | CLEAN | 2 | 0 / 0 |
| missing-lf | 2 | R, C | INCOMPLETE | withheld | 0 / 20 |
| partial | 2 | C, C | INCOMPLETE | withheld | 0 / 20 |
| conflict-bx | 3 | C, R | CONFLICTING_ID | withheld | 0 / 20 |
| conflict-xb | 3 | R, C | CONFLICTING_ID | withheld | 0 / 20 |
| identical | 3 | R, C | DUPLICATE | withheld | 0 / 20 |

The strict clean replies were R and C. Every withheld count was null
with QUARANTINE for both queries, ten refusals across five files.
Exit 20 was the registered refusal code.

```mermaid
flowchart LR
    BX[02 B then X] -->|original| X[Retain X]
    XB[02 X then B] -->|original| B[Retain B]
    BX -->|strict| Q[Withhold counter]
    XB -->|strict| Q
```

The [original worker](../OS-06-APPEND-C1/worker.py) counts physical lines
and constructs a map with one value per ID. The duplicate histories
therefore yielded count 3 for two distinct IDs. On the missing-LF
fixture its replies matched the clean case. An LLMLang service requiring
unique IDs and complete records would need to validate both properties
before relying on that map. The [strict reader](strict.py) also sacrifices
availability on an identical duplicate. Whether such duplicates can be
collapsed safely depends on the effect contract.

## Checks and remaining work

The [registered oracle](check.py) accepted 12 ordered records and
rejected [all 12 evidence mutations](raw/check.jsonl) at the required
positions. These were edits to evidence in memory. The [offline audit](audit.py)
reconstructed the value history for each ID from the [fixtures](fixture.json),
checked framing by fixed record width for this roster and matched replies,
pins, exits, seal receipts and mutation results. It agreed on every pair.
Both checks rely on the host's observations. Run
`sha256sum -c archive.sha256` and `/usr/bin/python3 -B audit.py` here
to verify the archive without repeating the experiment.

Both criteria remain open. The fixtures were preconstructed. All queries
targeted an existing ID and the files were sealed independently of reader
policy. No observation establishes how a writable service would behave,
how often physical writes tear, or whether persistent recovery works.
For c1 compare journal, replica and planned migration under matched exit
points. For c2 test stalled progress, stale generations and settlement.
These results cover no LLMLang implementation, physical device or seL4 proof.
