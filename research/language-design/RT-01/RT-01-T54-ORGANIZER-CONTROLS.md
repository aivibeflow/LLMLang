# RT-01 T54 public organizer-control replay

**Status:** Bounded native, durable-store and model experiment for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).

The [T54 task](../../../agent-test-tasks/examples/T54-distributed-payments.md) uses one sender and one recipient with independent durable state. It asks which transactions remain valid if one party has committed and another has not received its message. The sender has recorded escrow until settlement. Economic escrow counts that balance only before the recipient credits it. Counting both recorded escrow and the bank's credit would count the transfer twice. This replay checks the ten [public organizer rows](../../../agent-test-tasks/secret.md#t54-distributed-payments) using the existing [typed native guards and two separate SQLite stores](RT-01-T54-DISTRIBUTED-PAYMENT.md).

The checker rebuilds the exact hold and credit guards at O0 and O3. It compares each observed step and separate event logs with the independent payment model. The first instruction delivery in an eligible row runs in a child that exits immediately after commit. Explicit restarts in this fixture reopen stores and reconstruct their state from fresh connections. The message set remains in the parent harness and is not a durable distributed transport.

```mermaid
flowchart LR
    H["Sender holds escrow"] --> D["Persist dispatch obligation"]
    H --> C["Cancel while held"]
    D --> I["Send or resend instruction"]
    I --> B["Persist one recipient verdict"]
    B --> E["Check economic value across both stores"]
    B --> R["Send or resend the immutable reply"]
    R --> S["Sender settles once"]
    R --> L["Delay delivery and check the fair liveness condition"]
```

The diagram shows distinct persistence and observation points. The final sender result can remain Pending after a bank credit, so the monitor checks the durable verdict and economic conservation before settlement as well as afterward.

## Results

| Public row | Observed result |
| --- | --- |
| T54.01 | The sender reopens with Insufficient and rejects cancellation as TooLate. Amounts stay (1,3,0). No recipient verdict or message appears. |
| T54.02 | Cancellation while held restores (3,3,0). Dispatch is disabled after reopening. |
| T54.03 | Dispatch persists before any send. Cancel is TooLate while Pending at (1,2,2). Reopening keeps the send obligation, and normal delivery settles Paid at (1,4,0). |
| T54.04 | The recipient retains Refuse after reply loss and reopening. Cancellation is TooLate while Pending at (0,3,2). Retrying the reply produces Rejected at (2,3,0) with one refund. |
| T54.05 | Three instruction deliveries produce one credit even though more credits would fit. Final Paid has (2,1,0). |
| T54.06 | The same Refuse verdict supports a duplicate reply after sender reopening. Rejected remains at (3,3,0), with one refund in the sender history. |
| T54.07 | A delayed duplicate instruction reaches the bank after Paid. The bank retains Credit and amounts stay (0,4,0), even though a new credit would exceed capacity. |
| T54.08 | Correct cancellation after durable credit is TooLate at (0,4,2) and economic total 4. A separate wrong local SQLite transaction restores escrow to the sender, yielding (2,4,0) and economic total 6. The cross-store monitor rejects it despite its local commit. |
| T54.09 | Reopening the correct bank retains Refuse at (0,2,3). A changed durable file discards its verdict while leaving its refusal log and the same balances. The specified post-restart observation distinguishes the two immediately. |
| T54.10 | Repeated instruction sends and deliveries keep the exact pending-credit state in a cycle at (1,2,1), with the one credited unit retained and the reply continuously present. TLC finds a nonfinal cycle after removing only reply-delivery fairness from the selected progress model. Full fairness excludes it. |

For row 10, both TLC runs start from the exact native-reached snapshot after the first reply send. The selected model permits the inherited send and delivery actions and excludes cancellation, loss and restart as prescribed by the suffix. The weakened witness alternates the same two channel states observed in the native replay. The reply remains present at both states, so full weak fairness of reply delivery rules out that cycle.

For LLMLang, a local atomic update cannot replace a cross-store conservation obligation, and checking only the eventual refund cannot establish durable verdict correspondence between commits. The result supports exact intermediate-state observation for a bounded single payment. It does not provide a production transport, power-loss guarantee, multi-payment composition proof, or sealed agent evidence. No payment rule is added to the language specification.

## Reproduction

Use the [locked Toolchain environment](RT-01-T54-DISTRIBUTED-PAYMENT.md#reproduce), CPython 3.12.14, SQLite 3.53.1, OpenJDK 21.0.13 and TLC 2.19 from TLA+ 1.7.4. The [checker](T54-ORGANIZER-CONTROLS-01/check.py), [selected TLA+ wrapper](T54-ORGANIZER-CONTROLS-01/Selected.tla) and [receipt](T54-ORGANIZER-CONTROLS-01/evidence.json) retain the archived tool and model identities, exact observations, and public-row hashes at `865b61b6a9ca6cb5e6e63b727b1c2fd07b166b1d`.

```sh
fixture=research/language-design/RT-01/T54-ORGANIZER-CONTROLS-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED="$seed" python3 -B "$fixture/check.py" \
        "$LLMLANG_SERVER_RESEARCH" "$TLC_JAR" > "$out/evidence-$seed.json" || exit
    cmp "$fixture/evidence.json" "$out/evidence-$seed.json" || exit
done
```

Both hash seeds produced byte-identical receipts. The diagram was inspected against the observed protocol. Hosted rendering was not tested.
