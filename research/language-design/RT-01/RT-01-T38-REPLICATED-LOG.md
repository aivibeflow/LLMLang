# RT-01 T38 replicated log

[T38](../../../agent-test-tasks/examples/T38-replicated-log.md) separates follower durability, a recorded quorum at the leader, and application. The leader accepts at most two immutable keys. A follower's durable append alone cannot advance the leader's commit index. A delivered matching acknowledgment records that follower's largest known exact prefix. The leader applies each committed key in order and keeps the balance from that entry's original application.

The production Toolchain verifies exact scalar guards for appending the next index, advancing a follower's recorded acknowledgment, and applying below the committed index. Their Contract IR generates the modeled eligibility predicates. The finite TLA+ state template represents follower logs by prefix lengths of the immutable leader log. It separately keeps sent entries, sent acknowledgment prefixes, persisted acknowledgment maxima and the applied prefix. The runtime fixture uses actual exact ordered key/amount tuples when validating messages, including the predecessor of a new entry.

```mermaid
flowchart LR
    A["Leader durably appends original key"] --> S["Send entry with exact predecessor"]
    S --> F["Follower persists a matching next entry"]
    F --> K["Send current durable prefix acknowledgement"]
    K --> C["Leader records distinct site's maximum and computes quorum"]
    C --> P["Apply the next committed entry in order"]
    P --> R["Replay original credit and its application balance"]
```

The diagram shows the separate persistence and send steps. The state-changing model retains delayed messages through sent sets. A gap, an ignored shorter acknowledgment or a retry with no durable effect can stutter. The independent reference reconstructs every admissible change from the same bounded message alphabet.

## Findings

TLC and the independent enumerator agree on 1,213 states and 3,368 labeled transitions, including both put orders, separate commits and successive applications. Safety holds without fairness. After both leader requests are durable, progress holds under weak fairness of the individual missing send, replication and acknowledgment actions for A and B, and of in-order application. The other follower may make no progress.

Using log length for application yields a concrete credit before commitment. With acknowledgment delivery fairness removed, TLC produces a pending stutter after the required follower has persisted both entries and sent its latest acknowledgment. The independently decoded witness has no enabled retained replication, acknowledgment send or application action for the protected path. The application and delivery obligations are therefore distinct.

The three-store SQLite fixture observes 19 directed operations. It shows the second entry arriving first and returning Gap, two follower appends surviving fresh connections, and a cumulative acknowledgment of two on a duplicate first entry. The leader remains at commit zero until a valid acknowledgment is delivered. A malformed prefix, unknown sender and conflicting follower entry are separately refused. Delayed shorter B and C acknowledgments preserve commit two. Both keys remain Pending at that commit boundary. The sequential applications credit 2 and 3, and retesting X returns its original application balance of 2.

The formal case uses unit amounts, two immutable keys and a fixed leader. The SQLite fixture checks explicit prefix bytes and non-unit receipts on selected schedules. General SPG state-update generation, leader changes, real network delivery failures and a deployed replication refinement remain open.

## Reproduction

Use Linux x86-64, CPython 3.12.14, SQLite 3.53.1, OpenJDK 21.0.13 and TLC 2.19 from TLA+ 1.7.4. Use Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the [pinned verifier environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). TLC uses one worker, seed 5503 and fingerprint polynomial 0. The [runner](T38-REPLICATED-LOG-01/run.py) preserves Contract IR, exact source and model digests, graph comparison, normalized witnesses and SQLite observations in its [receipt](T38-REPLICATED-LOG-01/evidence.json). The [generated model and configurations](T38-REPLICATED-LOG-01/generated/) can also be replayed directly.

```sh
fixture=research/language-design/RT-01/T38-REPLICATED-LOG-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$TLC_JAR" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The diagram was checked against the finite state and runtime publication paths. Hosted rendering was not tested.
