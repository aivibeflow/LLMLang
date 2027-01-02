# RT-01 — Public T11 expiration, retry ordering and native stock release

[T11](../../../agent-test-tasks/examples/T11-expiring-reservations.md) requires expiration at or before a supplied logical tick, with ordered notifications before any journal lookup. This public fixture uses the already checked [T08 native order composition](RT-01-T08-ORDER-COMPOSITION.md), the retry behavior of [T09](RT-01-T09-IDEMPOTENT-COMPOSITION.md), and the singleton case of the [T10 basket profile](RT-01-T10-BASKET-COMPOSITION.md). It supplies calibration observations for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).

## Scope and method

The fixture starts with two units of A and zero of B. It uses singleton reservations for one unit and keeps the public five-tick duration. The generator crosses two insertion orders with start ticks 0, 4, 995, 996 and 1000, and separately exercises offsets 0, 1, 4, 5 and 6 when the input tick stays within 1000. At the tested ticks it starts with an advance, exact retry, conflicting retry or fresh shipment. Saved payloads omit the tick. Two standalone cases cover the public paired expiration example and the first-operation-at-expiry retry. The run reads no wall clock.

```mermaid
sequenceDiagram
    participant R as Input operation
    participant T as Host expiry phase
    participant N as Native stock and order providers
    participant J as Request journal
    R->>T: Supply logical tick and optional submission
    T->>T: Find due Held orders in ascending ID order
    T->>N: Release each due order in that order
    T->>T: Mark Expired and record the ordered notifications
    T->>J: Look up payload after expiration
    J-->>R: Return stored reply, Conflict or fresh command result
```

The diagram depicts cutoff and sequencing in the host fixture. The independent model changes the phases of the due orders and derives stock from the entire order map. The candidate explicitly releases the held units through the exact native T08 cancellation path and then marks the order Expired. It retains the original deadline and quote. Ordinary commands run through the same pinned T07 stock and T05 checkout providers linked into that native path. Comparison uses tick, ordered event list, complete reply, both stock projections, both order records, deadlines and the full journal after each operation.

## Results

The 666 histories contain 3,041 operations per variant and optimization, for 30,410 comparisons over the reference and four faults at O0 and O3. Exact streams agree across the two optimization settings, and the reference matches the full independent model. The first-operation-at-expiry case returns the original saved `Held(606)`, emits one event and returns the held unit. Repeating at the same tick emits no second event. The paired example holds order 2 before order 1 at tick 4, observes both held at tick 8, then emits `[Expired(1), Expired(2)]` at tick 9 before the new shipment returns `Closed`. A subsequent exact key replay still returns its original reply. The largest retained deadline is 1005 for a new hold at tick 1000.

| Host variant | Mismatches per optimization | Detectable behavior |
| --- | ---: | --- |
| Reference | 0 | Exact reply and ordered notifications agree at every checked step. |
| Expire only when the deadline is strictly less than the tick | 388 | At the deadline the order can remain held, and a fresh command can observe the wrong state. |
| Emit expirations in descending ID order | 215 | Both units can be correctly released with the two notifications in the wrong order. |
| Skip expiration when a journal key already exists | 182 | The replay or conflict can return its expected response while leaving a due order held. |
| Extend the deadline on retry | 410 | The hold survives past its original deadline or stores a changed deadline on an otherwise exact replay. |

The ordered event check detects the reverse-order fault even though aggregate stock and order records can agree. Evaluation of the full stock, order and journal state detects premature or missing releases that a correct cached response cannot establish. This is a public singleton-order calibration slice. Wider basket expiry, arbitrary order IDs and tick histories, persistent or concurrent publication and a production LLMLang timing proof remain outside the evidence. No sealed or live agent trials were run.

## Reproduction

Use Linux x86-64, CPython 3.12.14, Rust 1.85.1, LanguageVersion `2.5.8.1.1`, Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Boogie 3.5.5, Z3 4.13.3-1 and .NET 8.0.419. The [runner](T11-EXPIRY-COMPOSITION-01/run.py), [receipt](T11-EXPIRY-COMPOSITION-01/evidence.json) and [compressed traces and observations](T11-EXPIRY-COMPOSITION-01/generated/) define the exact logical inputs and verify provider identities. The input archive has one array per trace. Each observation file has a JSON history per line in the same order. Hash seeds 37 and 91 reproduce the same outputs. The diagram was checked against the ordering and observations. Hosted rendering was not exercised.

```sh
fixture=research/language-design/RT-01/T11-EXPIRY-COMPOSITION-01
out=$(mktemp -d)
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```
