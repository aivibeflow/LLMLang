# RT-01 T24 distributed reservations

[T24](../../../agent-test-tasks/examples/T24-distributed-reservations.md) separates the durable coordination decision from the final client reply. Two warehouses temporarily reserve stock and settle the same immutable reservation. Messages can be duplicated, lost or delivered after a node reconnects. The protocol may temporarily show different local settlement phases while the coordinator reports Pending.

The fixture uses three separate on-disk SQLite stores and one deterministic in-process queue. The coordinator first commits the request with an immutable ID and two demands. Each participant commits its stable vote and provisional hold together before sending the vote. The coordinator keys votes by participant, decides only after both distinct votes, and commits its decision before sending settlement messages. A participant commits its settlement and inventory delta together. It resends the original vote on repeated prepare and repeats the acknowledgement on duplicate settlement. The coordinator keys acknowledgements by participant and exposes the final result only when both are present. Resend consults durable rows and repeats only the unmet coordinator obligations. Node restarts close and reopen the actual SQLite connection without altering the transport queue.

```mermaid
sequenceDiagram
    participant K as Coordinator
    participant W as Each warehouse
    K->>K: Persist request
    K->>W: Prepare with the original demand
    W->>W: Persist vote and provisional hold
    W-->>K: Send stable vote
    K->>K: Persist decision after two distinct votes
    K->>W: Retry decision until acknowledged
    W->>W: Persist settlement and inventory effect
    W-->>K: Repeat matching acknowledgement when asked
    K->>K: Expose final result after two acknowledgements
```

The diagram shows persist-before-send at each relevant step for two instances of the participant role. The simulator can interrupt delivery after the receiving node's commit and before its reply is sent. It also drops or duplicates queued messages and replays prepares after settlement. The independent check uses the initial stocks and original demands as a centralized decision oracle. For each durable snapshot it checks conservation, phase-specific stock, stable votes, a single decision and exact acknowledgement matching.

## Findings

The reference runs all 900 combinations of initial stocks 0–5 and demands 1–5 at both warehouses without a disruptive prefix. It also runs 116 fault histories across four capacity cases. The fault histories use 24 length-32 pseudorandom prefixes and five explicit schedules per capacity case. The reference matches the capacity oracle across 1,016 drained histories and 14,036 observed actions, yielding 283 committed and 733 aborted reservations. All four message types are dropped, duplicated and delivered through a simulated restart boundary in the reference. It handles 28 stale prepares after the participant has already settled.

| Control | Divergent histories out of 116 |
| --- | ---: |
| Count repeated votes as different participants | 20 |
| Signal the final outcome on decision persistence | 116 |
| Record abort while leaving an earlier provisional hold in stock | 29 |

The abort example returns held stock to `(3,1)` with demand `(2,2)`; a stale prepare for A still retrieves the original Yes vote with no new hold. The commit example at `(3,2)` restarts A after its settlement and before the coordinator receives its acknowledgement. The drained views have available stock `(1,0)` and confirmed stock `(2,2)`. No reference drain takes more than 13 actions with a limit of 48. The drain reliably processes queued work and resends if the queue empties while the result is pending.

The experiment isolates one reservation and covers the stated delivery, persistence and restart simulation. Closing and reopening a node connection reads the committed SQLite file. Real network partitions, process or power failure, multiple overlapping reservations, production contracts and unbounded progress remain open. Compatible intermediate settlement and all observed drain completions apply to the specified simulator.

## Reproduction

Use CPython 3.12.14 and SQLite 3.53.1. The [runner](T24-DISTRIBUTED-RESERVATIONS-01/run.py) records seed 19, the exact source identities, detailed fault counts and first divergences in the [receipt](T24-DISTRIBUTED-RESERVATIONS-01/evidence.json). The [gzip streams](T24-DISTRIBUTED-RESERVATIONS-01/generated/) retain the original stock, demand and fault prefix along with each action and its subsequent durable snapshot.

```sh
fixture=research/language-design/RT-01/T24-DISTRIBUTED-RESERVATIONS-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The table reports exact counts for the selected workload. The diagram was checked against the durable writes and simulator message transitions. Hosted rendering was not tested.
