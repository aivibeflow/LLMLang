# RT-01 T18 currency settlement

[T18](../../../agent-test-tasks/examples/T18-currency-conversion.md) converts the paid amount of a shipped basket and freezes that decision for later refunds. The task separates the adapter's current rate from the settlement record. A later quotation must leave the original shipment and any past refund unchanged.

For source payments `pᵢ` and an exact rate `n/d`, the target total is the nearest integer to `sum(pᵢ) × n/d`. A midpoint chooses the even integer. Line amounts begin at the floors of `pᵢ × n/d`. The remainder units go to lines in descending order of their fractional remainders, then ascending original position. The conversion's fixed-arity scalar C ABI projection exposes the total at position 0 and the individual target amounts at positions 1–4. Target payments range from zero to 40,000,000 minor units. The bounded host represents the settlement as the source lines, a currency tag, the original numerator and denominator, and the target total and lines.

```mermaid
flowchart LR
    P["Frozen source payments and adapter rate"] --> R["Round the exact total to nearest even"]
    R --> L["Allocate fractional leftovers in position order"]
    L --> F["Freeze currency, rate, total and line payments"]
    F --> C["Refund from frozen target line and counters"]
    K["Request key and operation payload"] --> J["Replay original journal reply or handle a fresh request"]
    J --> F
    J --> C
```

The diagram shows the bounded host composition and the native arithmetic boundary. The initial fresh shipment reads the adapter. A fresh refund reads its stored target line and the T16 counters. A repeated key and identical payload returns the recorded reply with its original currency. The adapter reading is outside request identity.

## Findings

The oracle uses exact Python fractions, built-in rational nearest-even rounding and independent remainder sorting. The grid includes all baskets of one to four source payments in 0–3 cents, all rates with numerator and denominator in 1–8, and six additional exact input triples for published examples, maximum target payments and larger payments from [T17](RT-01-T17-DISCOUNT-ALLOCATION.md). It includes exact halves at both quotient parities and cases one numerator unit below and above those halves. Each variant and optimization setting checks 21,766 vectors and five native projections per vector, for 652,980 calls across three variants and two settings.

| Variant | Wrong totals per build | Wrong line vectors per build | Sum of lines differs from total |
| --- | ---: | ---: | ---: |
| Round total once and allocate | 0 | 0 | 0 |
| Round each line independently | 0 | 7,273 | 6,825 |
| Truncate the rate to two decimal digits | 183 | 183 | 0 |

Three one-cent lines at 1/2 settle to two X units, distributed as `[1, 1, 0]`. Five cents at the same rate settle to two units by the even midpoint rule. The three frozen T17 source payments of 366, 367 and 367 produce identical target values at 1/2 and 2/4. A 3/2 adapter reading after shipment leaves the three fresh refunds at 1, 1 and 0 X units. Replaying the original shipment returns two X units even when the adapter reports Y. Replaying the first refund leaves the counters unchanged with the original X credit. The current-rate mutation diverges on the third line's zero credit, and substituting the current currency diverges separately while the amount is still correct.

The converter reports `NO_OBLIGATIONS` for this finite native fixture. The production Toolchain verifies and publishes the original [T16 cumulative refund body](RT-01-T16-PARTIAL-REFUND.md) under the widened paid-amount bound of 40,000,000. Its native boundary at that maximum pays 38,000,000 and then 2,000,000 on a 20-unit line. Verification applies to the widened scalar refund contract. The currency tag, immutable settlement and journal flow belong to the host fixture. Production typed currency contracts, durable shipment integration, full rate-domain enumeration and sealed agent trials remain open.

## Reproduction

Use Linux x86-64, Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Boogie 3.5.5, Z3 4.13.3-1, .NET 8.0.419, Rust 1.85.1 and CPython 3.12.14. Configure the pinned verifier environment as in [T05–T06](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [runner](T18-CURRENCY-SETTLEMENT-01/run.py) records the exact source, implementation identities, widened verification result and host histories in the [receipt](T18-CURRENCY-SETTLEMENT-01/evidence.json). The [native streams](T18-CURRENCY-SETTLEMENT-01/generated/) give each input's source lines, exact rate and output vector in gzip JSON Lines. Each vector begins with the target total and continues with the original positions' amounts.

```sh
fixture=research/language-design/RT-01/T18-CURRENCY-SETTLEMENT-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The table presents categorical counts on the declared finite workload. The diagram was checked against the companion runner. Hosted rendering was not tested.
