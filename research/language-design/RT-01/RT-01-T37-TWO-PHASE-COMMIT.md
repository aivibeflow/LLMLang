# RT-01 T37 cancellation in two-phase commit

[T37](../../../agent-test-tasks/examples/T37-two-phase-commit.md) extends [T24 distributed reservations](RT-01-T24-DISTRIBUTED-RESERVATIONS.md) with cancellation and an abort marker at an untouched warehouse. A coordinator can persist Abort before either vote. A warehouse that receives abort before prepare must remain closed even if the previously sent prepare arrives later. The cancellation reply is separate from the final reservation status.

The production Toolchain verifies two exact scalar predicates, for a fresh participant prepare and a coordinator commit after two Yes votes. Their Contract IR clauses generate the matching TLA+ guards. A separately authored finite state template records each local vote, hold, settlement and coordinator acknowledgment. Distinct sent bits for preparations, votes, decisions and acknowledgments represent messages that may later be replayed. Delivery can read a sent bit any number of times; ignored deliveries and restarts can stutter. Persisting a transition and recording its outgoing bit are separate operations, so a restart between them can be followed by a retry.

```mermaid
flowchart TD
    P["Coordinator has durable request"] --> V["Collect distinct durable votes"]
    P -->|Cancel before decision| A["Persist Abort"]
    V -->|Second vote| D["Persist unique decision"]
    A --> S["Retry decisions at both warehouses"]
    D --> S
    S --> M["Persist settlement or untouched-site abort marker"]
    M --> K["Return matching acknowledgement"]
    K --> F["Expose final result after both acknowledgements"]
```

The diagram separates the decision from client finality. A delayed prepare at an untouched site with an abort marker returns Closed. A prepared site can still return its original vote; the coordinator ignores it after a decision. Replaying either settlement preserves durable inventory.

## Findings

TLC and the independent enumerator agree on all 2,596 reachable states and 5,656 labeled edges, including 96 cancellations, 2,480 durable deliveries and 3,080 send-bit additions. The model covers both sites, 0 or 1 initial unit at each site and unit demand. Safety passes without fairness. Under weak fairness for each eligible retry and delivery, the model eventually records both acknowledgments. Removing delivery fairness produces a stuttering witness with one missing acknowledgment after all possible retained send-bit additions. The independent checker confirms the remaining retry fairness allows that state. Omitting the abort guard produces a late provisional hold at a site already marked aborted.

Three directed tests use actual SQLite stores and synchronous durable writes with connection restarts at selected post-persistence, pre-send cuts.

| Directed order | Cancellation reply | Final after drain |
| --- | --- | --- |
| Cancel and receive abort before delayed prepare at the untouched site | Accepted | Abort; the late prepare returns Closed and stock is restored. |
| Cancel, then receive prepare before receiving abort at that site | Accepted | Abort; the coordinator ignores the resulting late vote and the site releases its hold. |
| Both distinct Yes votes reach the coordinator before cancellation | TooLate | Commit; both sites convert their holds and acknowledge the persisted decision. |

The model checks complete reachable durable states within its finite bounds. The directed SQLite tests observe selected durable and resend boundaries. The production SPG projection generates prepare and commit predicates; the rest of the protocol update and storage refinement remain separately authored. Real network and power failures, arbitrary repeated transactions and production protocol contracts remain open.

## Reproduction

Use Linux x86-64, CPython 3.12.14, SQLite 3.53.1, OpenJDK 21.0.13 and TLC 2.19 from TLA+ 1.7.4. Use Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` configured as in [T05–T06](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). TLC uses one worker, seed 5503 and fingerprint polynomial 0. The [runner](T37-TWO-PHASE-COMMIT-01/run.py) saves the exact Contract IR, state counts, durable histories and witnesses in the [receipt](T37-TWO-PHASE-COMMIT-01/evidence.json). The [generated model and configurations](T37-TWO-PHASE-COMMIT-01/generated/) are directly runnable.

```sh
fixture=research/language-design/RT-01/T37-TWO-PHASE-COMMIT-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$TLC_JAR" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The diagram was checked against both the finite model and the durable replay paths. Hosted rendering was not tested.
