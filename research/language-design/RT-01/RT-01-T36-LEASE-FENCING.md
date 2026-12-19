# RT-01 T36 lease fencing

[T36](../../../agent-test-tasks/examples/T36-lease-fencing.md) requires the storage authority to evaluate expiry, holder and generation at the time of each delivered write. A worker can still possess a previous token after expiry. A valid owner can replay the first response for a key across lease generations, but a stale or mismatched lease must fail before any receipt lookup.

The production Toolchain verifies and publishes the scalar acquisition and live-token guards. The generator reads their exact Contract IR eligibility clauses and uses these predicates in the TLA+ model. The template defines a bounded authority clock, monotonically issued epochs, original grants, two immutable receipts and their conserved total. It stores each accepted receipt's action time and generation to check the deadline at the write itself. The independent reference enumerates both workers, every token from zero through the current epoch, both keys and both amounts. It computes replies as well as state changes.

```mermaid
flowchart LR
    A["Write reaches authority with worker and token"] --> F["Check live clock, worker and epoch"]
    F -->|Fenced| R["Reject without consulting the key"]
    F -->|Valid| K["Look up the stored key"]
    K -->|Identical or conflict| S["Replay saved result or reject conflict"]
    K -->|Fresh| C["Commit counter and first receipt together"]
```

The diagram shows the authority's check order. The finite TLA state graph represents distinct durable changes. Cached replies and rejected operations can stutter. The separate SQLite host fixture uses the same compiled eligibility predicates and reopens the actual authority database for independent observations.

## Findings

TLC and the finite reference agree on 13,528 reachable states and all 13,527 labeled transitions, including 4,436 acquisitions, 4,152 fresh additions and 4,939 clock ticks. The bound is two workers, time 0–5, three grants, two keys and two amounts. The independent reference also evaluates all 404,440 delivery and clock requests, including mismatched tokens, horizons, repeats and conflicts. These reply counts describe the reference's exploration. The transition comparison checks the projected state-changing subset.

Safety passes without fairness. Removing the deadline check produces an accepted stale effect recorded at or beyond its original deadline. The separate delivery model fixes a valid lease and a fresh key, stops logical ticks and checks eventual application under weak fairness of that specific delivery. Without that fairness, TLC finds a stuttering loop with the request still eligible and fresh. This progress result applies to the isolated delivery case.

The durable host replay checks 21 actions per optimization against the independent reference. It includes repeated acquisition without renewal, an action arriving at the expiry boundary, takeover by a different worker, and a later regrant to the original worker with a new token. Valid replays return the immutable first receipt. Invalid ownership or an expired generation fences the request even when the key exists with different units. A fresh connection independently observes the counter and receipts after each commit.

These are exact scalar guard and finite-state results plus bounded SQLite observations. The atomic state-update template is manually authored. General state-translation correspondence, real distributed transport faults, power-loss behavior and unbounded deployment progress remain open.

## Reproduction

Use Linux x86-64, CPython 3.12.14, SQLite 3.53.1, OpenJDK 21.0.13 and TLC 2.19 from TLA+ 1.7.4. Supply Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` and the [pinned verifier environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). TLC uses one worker, seed 5503 and fingerprint polynomial 0. The [runner](T36-LEASE-FENCING-01/run.py) records exact Contract IR, source and executable digests, graph comparisons, authority observations and TLC witnesses in the [receipt](T36-LEASE-FENCING-01/evidence.json). The [generated model and configurations](T36-LEASE-FENCING-01/generated/) remain directly runnable.

```sh
fixture=research/language-design/RT-01/T36-LEASE-FENCING-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$TLC_JAR" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The diagram was checked against the durable guard and receipt processing paths. Hosted rendering was not tested.
