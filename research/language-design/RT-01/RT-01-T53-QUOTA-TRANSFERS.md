# RT-01 T53 hierarchical quota transfers

The [T53 assignment](../../../agent-test-tasks/examples/T53-hierarchical-quota-transfers.md) extends the [T25 hierarchical quota](RT-01-T25-HIERARCHICAL-QUOTAS.md) fixture to two jobs transferring unspent reservation across sibling groups. A group charge is its remaining open reservations plus its permanent spending. The root charge is the sum of its children's charges. Moving a reservation changes both groups without changing the shared root. Each of the six preassigned command IDs can record one reply. Replaying it returns that reply even if the job later changed groups or closed.

The production Toolchain verifies scalar SPG guards for destination capacity and acceptable usage, and separate typed functions for receipt priority and path deltas. The generated TLA+ model uses the exact corresponding guard IR. The rest of each atomic state update is declared in the model template. The job state includes current group, remaining reservation and settlement status. Spending also records the group of first successful use, independently of the current group. The Lean model checks zero moves, additive sibling deltas, unchanged root on move, conversion of reserved work to permanent spending, and replay preceding the closed-job check. It proves those properties for the explicit transition components. A checked mapping of the complete production state update to the Lean and TLA+ models remains open.

```mermaid
flowchart LR
    A["Read immutable receipt for the command ID"] --> C{"Receipt exists?"}
    C -->|Yes| R["Return original reply without a write"]
    C -->|No| O{"Job open?"}
    O -->|No| X["Record Closed"]
    O -->|Yes| U["Use converts remaining reservation to local spending"]
    O -->|Yes| M["Move transfers only remaining reservation"]
    O -->|Yes| F["Close releases the remaining reservation"]
    U --> J["Publish decision and first reply atomically"]
    M --> J
    F --> J
    X --> J
```

TLC checks 156,832 distinct states from 1,296 initial placements, sizes, caps, costs and outcomes. The independent event-ledger oracle reaches the same number, with 352,000 first transitions and 588,992 exact replay stutters. A separate pinned public sample matches all 280 TLC states, 529 state-changing edges and 1,151 replay stutters. The full graph comparison checks cardinality and action totals, while exact graph equality is checked on the sample. Both group charges must match reconstruction from immutable spending origins and live reservations even when the root total is unchanged.

Weak fairness of both first close actions makes both jobs settle. Removing fairness for X yields a valid stuttering trace with X open and Y closed. The two retained searches chose different valid prefixes and stopped after 74,647 and 50,905 states. The fault that moves past spending violates reconstruction while preserving root additivity. A correctly summed root therefore cannot substitute for the group-level invariant.

The native host uses the compiled guards and path deltas inside one critical section. Both scheduled arrival orders of competing moves to a group with room for only one are exercised by overlapping threads. The first move succeeds, the second is denied and the root remains three. A close and a move of the same job also run in both orders, with the earlier use at A retained after either history. Replaying the use still returns Used without applying new charges. The host validates each reply and every node against the independent immutable event ledger. The races are atomic host observations with a lock, without a durability or lock-free implementation claim.

The [public organizer-control replay](RT-01-T53-ORGANIZER-CONTROLS.md) exercises exact named races, both hierarchy accounting faults and the row 10 replay-only counterexample with Y close fairness removed.

## Reproduce

Use Linux x86-64, CPython 3.12.14, Lean 4.36.0, OpenJDK 21.0.13 and TLC 2.19 from TLA+ 1.7.4. Use Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the [pinned verifier environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). TLC uses one worker, seed 5503 and fingerprint polynomial 0. The [runner](T53-QUOTA-TRANSFERS-01/run.py), [Lean component proofs](T53-QUOTA-TRANSFERS-01/Accounting.lean), [generated models](T53-QUOTA-TRANSFERS-01/generated/) and [machine receipt](T53-QUOTA-TRANSFERS-01/evidence.json) retain sources, typed subjects, axioms, exact counts and observations. The alternate liveness signals and witnesses are retained in [search replays](T53-QUOTA-TRANSFERS-01/liveness-replays.json).

```sh
fixture=research/language-design/RT-01/T53-QUOTA-TRANSFERS-01
out=$(mktemp -d)
normalize='del(.tlc.no_close_x.distinct,.tlc.no_close_x.generated,.tlc.no_close_x.pending,.tlc.no_close_x.witness)'
jq -S "$normalize" "$fixture/evidence.json" > "$out/reference.json"
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$LEAN" "$TLC_JAR" \
    --generated "$out/generated-$seed" > "$out/evidence-$seed.json"
  jq -S "$normalize" "$out/evidence-$seed.json" > "$out/normalized-$seed.json"
  cmp "$out/reference.json" "$out/normalized-$seed.json"
  diff -r "$fixture/generated" "$out/generated-$seed"
done
```

Each replay checks the omitted liveness witness's violated property and final open/closed phases before comparison. The diagram was checked against the command and receipt paths. Hosted rendering was not tested.
