# RT-01 T19 expiring points

[T19](../../../agent-test-tasks/examples/T19-expiring-points.md) adds a separate points ledger to [T11](RT-01-T11-EXPIRY-COMPOSITION.md). An order holds specific points without changing its cash quote. Available points become unusable at the original lot deadline. Held points remain reserved until cancellation, order expiry or shipment. This experiment compares a count-based host ledger with an independently enumerated labeled-point model while preserving the exact T11 stock and pricing path.

The fixture has one customer, two order slots and two units of one product. It uses one to four lots with distinct IDs and accepts explicit point counts up to 400. A matching key with a changed count yields a conflict. A normal reservation proceeds through the existing duplicate and stock checks first, then checks aggregate available points. The candidate withholds an in-memory stock update if the point check fails. A successful reservation advances stock and points together at the observable request boundary. Point debits use earliest expiry and then lowest lot ID, preserving the exact order-to-lot split.

```mermaid
flowchart TD
    A["Read the logical tick"] --> B["Expire available points from due lots"]
    B --> C["Expire due reservations and release their held points"]
    C --> D["Look up the original request key and payload"]
    D -->|Replay or conflict| E["Return the recorded reply or conflict"]
    D -->|Fresh| F["Run the native order decision"]
    F -->|Reservation accepted| G["Check available points and commit stock with exact split"]
    F -->|Cancel or ship| H["Release or consume the original split"]
    F -->|Other reply| I["Save the fresh reply"]
    G --> I
    H --> I
```

The diagram shows the priority of expiration and request processing in the fixture. Points released to a still-valid lot become available again. Points returned at or after their lot deadline become expired in that same lot. A shipment consumes even held points from a past-deadline lot. Only order expiration emits events.

## Findings

The independent oracle labels each point by its original lot and serial number. It derives counted states and active splits from those individual assignments after every operation. The native candidate tracks the four counters and active splits directly. The workload includes time before, at and after lot or order deadlines, equal-expiry lots, exact retry and conflicting points, availability shortages and a four-lot 400-point boundary. Each variant and optimization setting covers 903 histories and 6,309 observations, for 50,472 comparisons across the four variants and O0/O3.

| Candidate | Divergent observations per build | First visible distinction |
| --- | ---: | --- |
| Counted reference | 0 | All replies, events, stock, orders, deadlines, lot counts, splits and journal entries agree. |
| Restore expired points into a fresh lot | 993 | The original lot loses points and the fresh lot gains them. |
| Credit a released split twice | 1,823 | Per-lot counts exceed the original amount when a held split is released. |
| Skip timer processing on a repeated key | 910 | The cached reply can remain correct while an event and the associated stock and points transitions are missing. |

The assignment example holds three points from lot 1 and two from lot 2 for a 606-cent reservation at tick 2. Cancellation at tick 5 leaves three expired and four available, with no order-expiry event. In the separate retry example, the first operation at tick 7 expires the order once and returns the original 606-cent reply. The next retry returns the same reply and emits no further event. The 400-point example consumes four original 100-point splits on shipment. The reference checks nonnegative counts, per-lot conservation, exact alignment between held counts and active splits, and zero available points at or after each lot deadline.

The native stock and checkout identities match the T11 receipt. The new points ledger, logical clock and combined in-memory update belong to the host fixture. The recorded equality covers the listed finite histories. Production point-state verification, persistence, concurrent access, wider catalogs and sealed agent trials remain open.

## Reproduction

Use Linux x86-64, Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Boogie 3.5.5, Z3 4.13.3-1, .NET 8.0.419, Rust 1.85.1 and CPython 3.12.14. Configure the Toolchain and pinned verifier environment as in [T05–T06](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [runner](T19-EXPIRING-POINTS-01/run.py) records exact package identities, counts and three example histories in its [receipt](T19-EXPIRING-POINTS-01/evidence.json).

```sh
fixture=research/language-design/RT-01/T19-EXPIRING-POINTS-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The [archive](T19-EXPIRING-POINTS-01/generated/) contains input lots and timestamped request traces as gzip JSON. Each result stream is gzip JSON Lines with one complete observation history per line. The table shows exact categorical counts for the declared workload. The diagram was checked against both implementations' processing paths. Hosted rendering was not tested.
