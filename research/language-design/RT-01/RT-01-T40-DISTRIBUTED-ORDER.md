# RT-01 T40 distributed order composition

The [T40 assignment](../../../agent-test-tasks/examples/T40-distributed-order-service.md) asks whether a checkout can coordinate independent stock, wallet, journal, lease and shipping authorities without a global transaction. A lost shipping response must not cause a second dispatch after a worker takeover. Settlement follows the journal decision and continues independently of the worker. Journal application may pause at membership change, but the applied prefix must survive.

The production Toolchain verifies a scalar shipment gate that requires Commit and two distinct settlement acknowledgments. The generator projects the positive case of the exact Contract IR into TLA+. A separately authored template supplies the state updates. It models one order with quantity and price both 1 and all four stock and wallet combinations in `{0,1}²`. It distinguishes durable prepares, applied votes, the decision, local settlements, applied acknowledgments, durable dispatch, receipt availability and application of the terminal record. Freeze and takeover are each optional and can occur at any enabled boundary. Resume abstracts the availability of a valid certificate. An unperformed delivery can stay pending indefinitely in the safety model. Duplicate deliveries without a new observable effect collapse to stuttering.

```mermaid
flowchart LR
    S["Apply Submit"] --> V["Prepare at each site and apply distinct votes"]
    S --> C["Apply cancellation before decision"]
    V --> D["Record Commit or Abort"]
    C --> D
    D --> A["Settle locally and apply both acknowledgments"]
    A -->|Abort| X["Apply Cancelled"]
    A -->|Commit| H["Current token dispatches once for K"]
    H --> R["Receipt remains available after takeover"]
    R --> F["Apply Fulfilled"]
    M["Freeze and resume on accepted membership certificate"] -. "pauses applied milestones" .-> A
    W["Atomic token replacement"] -. "changes eligible worker" .-> H
```

The diagram shows why a durable dispatch and a terminal checkout are separate observations. The authority can record shipment while the journal still reports pending. Both workers share the same dispatch key K. A retry adopts the old receipt only after verifying its current token. The worker-keyed alternative stores one dispatch per worker and can send twice.

## Finite checks and controls

TLC and an independently written Python successor oracle agree on all 2,427 reachable states and 5,980 labeled transitions. The safety invariant checks that Commit requires two yes votes, each acknowledgment follows settlement, dispatch requires Commit and both acknowledgments, and the terminal outcomes preserve their prerequisites. The model represents resource conservation by one-time site phase flags at unit quantity and price.

TLC verifies eventual terminal status after acceptance under weak fairness of each site's prepare, vote, settlement and acknowledgment, and of resume, request, dispatch, receipt availability and terminal application. With worker-scoped deduplication it finds a state with dispatches by both workers. With receipt application fairness removed it finds a stuttering execution where the receipt is available and the terminal record is absent. These are retained TLC witnesses. The early safety search for the worker-keyed control observed 2,406 states before stopping. That is a search prefix, not the size of its graph.

## Durable boundary replay

The runtime fixture uses the actual [T37](RT-01-T37-TWO-PHASE-COMMIT.md) settlement adapter and its separate SQLite coordinator and participant stores. It observes T36-style fencing at a separate shipping database and keeps a local applied journal. An exact archived ballot certificate from [T39](RT-01-T39-CONSENSUS-RECONFIGURATION.md) controls resumption. After freezing, the experiment interrupts decision handling after each local settlement commits and before its acknowledgment is sent. A same-site duplicate certificate is refused, preserving the frozen prefix. The archived joint certificate permits resumption. Each journal accepts exactly two distinct acknowledgments even as the transport delivers duplicates.

| Quantity | Unit price | Initial stock, funds | Terminal result | Final stock, funds | Dispatches |
| --- | --- | --- | --- | --- | --- |
| 2 | 3 | 2, 5 | Cancelled | 2, 5 | 0 |
| 2 | 3 | 2, 6 | Fulfilled(2,6) | 0, 0 | 1 |

The commit replay observes the first durable receipt before the journal records fulfillment. With that response withheld from the journal, token 1 is replaced by token 2. A late request under token 1 is fenced. The token-2 retry returns the same receipt and leads to the only terminal journal record.

The runtime matrix contains two directed histories. The applied SQLite log abstracts [T38](RT-01-T38-REPLICATED-LOG.md) journal application and the supplied T39 certificate comes from a prior run. The fixture does not run the full replication and reconfiguration adapters together. The model leaves payload conflicts, explicit message queues, general restarts and durable resource proofs outside this slice. The graph agreement validates the declared transition model, while native lowering and production correspondence remain open. This decomposition helps LLMLang identify which contract belongs to each durable authority and which cross-authority conditions need a separate composition proof.

## Reproduce

Use Linux x86-64, CPython 3.12.14, SQLite 3.53.1, OpenJDK 21.0.13 and TLC 2.19 from TLA+ 1.7.4. Use Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` and the [pinned verifier environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). TLC uses one worker, seed 5503 and fingerprint polynomial 0. The [runner](T40-DISTRIBUTED-ORDER-01/run.py) writes the [machine-readable receipt](T40-DISTRIBUTED-ORDER-01/evidence.json) containing source digests, exact Contract IR, labeled graph counts, TLC witnesses and SQLite observations. The [generated model and configurations](T40-DISTRIBUTED-ORDER-01/generated/) are directly runnable.

```sh
fixture=research/language-design/RT-01/T40-DISTRIBUTED-ORDER-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$TLC_JAR" \
    --generated "$out/generated-$seed" > "$out/evidence-$seed.json"
  cmp "$fixture/evidence.json" "$out/evidence-$seed.json"
  diff -r "$fixture/generated" "$out/generated-$seed"
done
```

Both seeds produced identical receipts and generated artifacts. The diagram was checked against the model and durable histories. Hosted rendering was not tested.
