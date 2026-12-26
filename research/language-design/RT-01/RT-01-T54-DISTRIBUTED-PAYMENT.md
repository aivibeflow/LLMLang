# RT-01 T54 escrow and distributed payment finality

The [T54 assignment](../../../agent-test-tasks/examples/T54-distributed-payments.md) asks what value remains in transit when a payment has two durable records and an unreliable channel. The bounded setting has one payment with an amount of 1–3 units, independent opening balances of 0–3 and a recipient cap of 4. The sender can cancel before dispatch. After dispatch, an immutable recipient verdict decides whether the sender clears escrow on credit or restores it on refusal. Re-delivery never moves money a second time.

The economic escrow is the recorded escrow while credit has yet to occur, and zero after durable credit. The sender can still report Pending after the bank has credited because the sender has not received the reply. Counting both the full recorded escrow and the credited balance would count the same units twice. Two exact production SPG guards verify whether the sender can hold its amount and whether the recipient cap allows the credit. Their Contract IR projects directly into the TLA+ model.

```mermaid
flowchart LR
    S["Sender checks balance"] --> H["Debit wallet and hold escrow"]
    H --> C["Cancel before dispatch and restore wallet"]
    H --> D["Persist dispatch obligation"]
    D --> I["Send or resend instruction"]
    I --> B["Bank durably records Credit or Refuse"]
    B --> R["Send or resend immutable reply"]
    R --> P["Sender settles once and exposes final status"]
```

The [Lean model](T54-DISTRIBUTED-PAYMENT-01/Settlement.lean) checks debit, refund before credit, capped credit, credit replay, clearing escrow after credit and immutability of the recipient decision. It checks that a refund while value is already credited would create money. The local arithmetic and frame theorems apply under the declared predicates. The send and delivery state updates are expressed separately in the model. The exact scalar contracts leave general production source-to-SQLite or model-to-runtime refinement open.

## Complete finite graphs and durable cuts

TLC and a separate transition enumerator agree on all 960 reachable states and 2,448 state-changing labeled transitions, across all 48 input triples. The raw graph contains 960 additional identity restart edges. Safety includes channel loss, duplicate delivery and restart stuttering. With a reliable suffix and weak fairness of the required dispatch, sends and deliveries, TLC checks finality after start. With reply delivery fairness removed it finds a cycle where the instruction is repeatedly sent and consumed, the bank has credited and the reply remains present while the sender stays pending. The refund-after-dispatch fault violates conservation with both a durable credit and a restored sender balance.

A private loss marker distinguishes a lost message from a duplicate delivery that consumes the same message and changes no durable row. The first fairness model identified losses only by that state update, which also excluded legitimate duplicate delivery from its reliable suffix. The checked model records whether the last step is a loss and requires a suffix with the marker clear. A restart preserves the modeled state. It can stutter and cannot block an action that remains continuously enabled under the stated weak fairness.

At each native optimization the runner checks all 12 hold inputs and 15 bank-credit inputs. Four directed histories use independent SQLite sender and recipient stores. Each contains a local transaction log. Fresh readers reconstruct each site independently and check the exact per-step model edge. Over 42 observations per optimization, the harness causes five child exits before local commit and eight after commit. Before-commit cuts preserve durable state and leave messages eligible for retry. After-commit exits preserve the committed row and leave the reply protocol able to continue.

| Scenario | Final client result | Sender, recipient, recorded escrow |
| --- | --- | --- |
| Cancel before dispatch | Cancelled | 3, 2, 0 |
| Bank credits and first reply is lost | Paid | 1, 4, 0 |
| Bank refuses and first reply is lost | Rejected | 3, 3, 0 |
| Sender starts below the required amount | Insufficient | 1, 0, 0 |

The credit history reads `(1,4,2)` with the client still Pending between the bank commit and sender settlement. The later cancellation is TooLate. Repeated instructions do not credit again and duplicate replies cannot settle again. The refusal history retains a single immutable bank verdict and one refund. Process exits exercise the stated local SQLite commit boundaries. Power-loss durability, multi-payment interference and independently verified production state updates remain open.

The [public organizer-control replay](RT-01-T54-ORGANIZER-CONTROLS.md) checks ten exact public two-store histories and verifies the row 10 cycle under matched TLC fairness assumptions.

## Reproduce

Use Linux x86-64, CPython 3.12.14, SQLite 3.53.1, Lean 4.36.0, OpenJDK 21.0.13 and TLC 2.19 from TLA+ 1.7.4. Use Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the [pinned verifier environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). TLC uses one worker, seed 5503 and fingerprint polynomial 0. The [runner](T54-DISTRIBUTED-PAYMENT-01/run.py), [model and configurations](T54-DISTRIBUTED-PAYMENT-01/generated/) and [receipt](T54-DISTRIBUTED-PAYMENT-01/evidence.json) contain tool and subject identities, axiom sets, complete graph counts, failure witnesses and per-step durable histories.

```sh
fixture=research/language-design/RT-01/T54-DISTRIBUTED-PAYMENT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$LEAN" "$TLC_JAR" \
    --generated "$out/generated-$seed" > "$out/evidence-$seed.json"
  cmp "$fixture/evidence.json" "$out/evidence-$seed.json"
  diff -r "$fixture/generated" "$out/generated-$seed"
done
```

Both seeds produced identical receipts and generated artifacts. The diagram was checked against the model and separately committed store changes. Hosted rendering was not tested.
