# RT-01 — Bounded T08 order lifecycle with native stock and pricing providers

[T08](../../../agent-test-tasks/examples/T08-order-lifecycle.md) composes [T07 stock movement](../../../agent-test-tasks/examples/T07-stock-ledger.md) and [T05 shared pricing](../../../agent-test-tasks/examples/T05-shared-pricing-package.md) with order identity, status and immutable stored quotes. This public calibration fixture links the actual LLMLang stock and checkout artifacts from the [T07](RT-01-T07-NATIVE-STOCK-LEDGER.md) and [T05–T06](RT-01-T05-T06-PROVIDER-REPLAY.md) studies into a Rust order-map consumer. It independently checks every next command from every reachable state in the bounded matrix for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).

## Scope and method

The grid contains two products priced at 606 and 250 cents, two order IDs, initial stock 0–3 per product, quantities 1–3 and both membership flags. An order can be missing, held, cancelled or shipped. The 28 next commands comprise all 24 reserve combinations and `cancel` and `ship` for both order IDs. The host consumer uses exclusive native stock updates and lets the pricing artifact compute the quote for a successful reservation. The Toolchain report checks the checkout call's exact pricing implementation and contract pins. The base stock and pricing identities match the earlier receipts.

```mermaid
flowchart LR
    E["Enumerate reachable order maps from empty"] --> P["Derive stock by summing its held and shipped orders"]
    P --> N["Seed the native stock records and host order map"]
    N --> C["Exercise every next reservation, cancellation and shipment"]
    C --> V["Compare reply, both stock records and both full order records"]
    S["Exact LLMLang stock and T05 checkout providers"] --> C
```

The flow keeps independent state derivation separate from the incremental native updates. The Python oracle derives available stock as the original total minus held and shipped quantities from the current order map. It computes quotes independently using the public pricing formula and checks exact reply precedence. A successfully transferred order retains its original fields and quote after cancellation or shipment. The Rust host model and the two native providers produce the observed successor state. Seeding each exact bounded state isolates the transition under examination and lets one faulty command be compared without contaminating another case. The bundled public example is replayed through the resulting state-successor records.

An example-only test could miss a duplicated stock transfer that succeeds only when a second order holds sufficient stock for the same product. Comparing the full successor state also catches a reservation that returns the right failure tag while claiming the order ID. The host consumer is the candidate order implementation in this experiment. A typed LLMLang order-map implementation and its state contract require separate evidence.

## Results

The independent graph contains 5,936 reachable states across the 16 initial stock pairs. There are 166,208 comparisons per candidate per optimization, and 997,248 comparisons across the reference, two mutants and two optimization settings. All native streams agree byte for byte between the corresponding optimization settings.

| Candidate | Mismatches per optimization | First distinguishing behavior |
| --- | ---: | --- |
| Reference | 0 | All seven reply variants, both stocks and every stored order field match. |
| Claim ID on failed reservation | 3,968 | The empty stock returns `Shortage` on the first requested unit and the mutant writes a held order. |
| Debit stock twice when shipping | 192 | Two orders each hold one unit of the same product. The mutant ships one order and moves both held units to sold. |

The full matrix includes 135,168 duplicate replies, with precedence before stock lookup, 3,968 shortages and 3,328 successful reservations per build. The public example follows `Held(1111)`, `Shortage`, `Cancelled`, `Closed`, `Held(1112)`, `Shipped`. Product A ends with `(1,0,2)` and the order records retain both original quotes. The reference and both controls use the same exact pricing and stock providers. The two faults live in the host order code.

This is a public two-product, two-order calibration slice. It leaves the full public input bounds, a production LLMLang collection and wrapper proof, held-out cases and matched agent outcomes open. Comparing the complete order and stock projections after every command covers changes that a stock conservation check alone would miss.

## Reproduction

Use Linux x86-64, CPython 3.12.14, Rust 1.85.1, the locked Toolchain at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with LanguageVersion `2.5.8.1.1`, Boogie 3.5.5, Z3 4.13.3-1 and .NET 8.0.419. The [runner](T08-ORDER-COMPOSITION-01/run.py), [host consumer](T08-ORDER-COMPOSITION-01/drive.rs), [receipt](T08-ORDER-COMPOSITION-01/evidence.json) and [compressed input and result streams](T08-ORDER-COMPOSITION-01/generated/) retain exact pins, witnesses and counts. Input rows give the two totals, two stock triples, two order records and the command. An order record has phase, product, quantity, membership and quote, in that order. Output rows give the tag and returned quote, two stock triples and both order records. The cases have the same row order across candidates and builds. Seeds 37 and 91 reproduce the receipt and all streams. The diagram was inspected against the runner. Hosted rendering was not exercised.

```sh
fixture=research/language-design/RT-01/T08-ORDER-COMPOSITION-01
out=$(mktemp -d)
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```
