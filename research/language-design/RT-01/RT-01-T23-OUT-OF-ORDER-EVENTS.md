# RT-01 T23 out-of-order events

[T23](../../../agent-test-tasks/examples/T23-out-of-order-events.md) maintains independent sequence cursors for two inventory correction streams and an observation log ordered by actual application. Gaps can suspend one stream while the other advances. The first payload at a sequence key remains authoritative whether its event is buffered or already applied.

The SQLite candidate uses a primary key on the stream and sequence, one total and next-sequence row per stream, and an ordered application log. One transaction checks whether a payload is new, stores the first payload, walks the newly connected prefix, and appends each running total before committing. A separate connection reads the full projections after each call. The independent oracle recomputes the earliest payload at each key from the entire arrival history, then recomputes each maximal gap-free prefix and the newly reachable log suffix.

```mermaid
flowchart LR
    A["Deliver order, sequence and delta"] --> K["Look up first payload for this key"]
    K -->|Same or conflicting payload| R["Return Duplicate or Conflict"]
    K -->|Fresh payload| S["Insert into the correct stream"]
    S --> W["Walk consecutive entries from this stream's cursor"]
    W --> L["Append each new running total"]
    L --> C["Commit stream and log together"]
    R --> O["Observe both streams and shared log"]
    C --> O
```

The cursor advances only on applied events. A gap leaves pending entries visible without consuming them. A zero delta still has a position in the log and advances the cursor when applied. The shared log keeps prior rows and their original running totals.

## Findings

The public grid covers all 120 permutations of five stream/sequence keys across three signed payload families and five repeat/conflict insertion positions. Three additional histories cover the assignment example, an unfinished gap, and a 32-call history with both maximum sequences and applied repeats. There are 1,803 histories and 16,242 calls per variant, or 64,968 comparisons in all.

| Candidate | Divergent observations | What the oracle detects |
| --- | ---: | --- |
| Reference | 0 | Both totals, both cursors, pending rows, replies and complete logs agree. |
| One global cursor | 9,793 | Advancing one stream strands entries or skips required observations in the other. |
| Overwrite a conflicting buffered payload | 3,543 | The buffered value, later running total or eventual replay breaks first-payload identity. |
| Use the final total for every row in a batch | 7,008 | The log differs despite matching final totals and replies. |

The example buffers A's second event, applies B's first event, refuses A's conflicting payload, applies two entries when A's first event arrives, and replays A's original second payload as a duplicate. The log remains `[(B,1,4),(A,1,-2),(A,2,3)]`. The final-total control demonstrates why final sums alone can't qualify ordered application.

These are finite observations of a sequential SQLite fixture with an independent replay oracle. Applicability remains open for concurrent deliveries, storage recovery, production LLMLang state verification and sealed agent trials.

## Reproduction

Use CPython 3.12.14 and SQLite 3.53.1. The [runner](T23-OUT-OF-ORDER-EVENTS-01/run.py) writes exact source identities, counts and first failing prefixes to the [receipt](T23-OUT-OF-ORDER-EVENTS-01/evidence.json). The [gzip input and output streams](T23-OUT-OF-ORDER-EVENTS-01/generated/) retain all inputs in order and one full observation history per result line. Each observation stores the reply, both totals, both next sequence numbers, pending entries and the complete global log.

```sh
fixture=research/language-design/RT-01/T23-OUT-OF-ORDER-EVENTS-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The table reports categorical counts with the declared workload. Mermaid source was checked against the transaction and reader paths. Hosted rendering was not tested.
