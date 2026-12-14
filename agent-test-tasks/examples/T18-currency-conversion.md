# T18. Currency conversion

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** [T17](T17-discount-allocation.md) with a fixture supplying the settlement currency and rate at shipment.

**Additional minimum capability.** Exact rational calculations, nearest-even rounding, typed currency amounts and immutable settlement records.

## Inputs and inherited rules

All catalog prices, promotions and reservation replies remain in source cents. At shipment, the adapter supplies a target currency tag `Local`, `X` or `Y` and positive integers `n,d` in 1–1,000. One source cent buys `n/d` target minor units. Local uses 1/1. The 1–4 frozen source line payments `pᵢ` sum to at most 40,000 cents. A later adapter reading can differ.

## Assignment

**Change.** Convert the sum of line payments once, rounding to the nearest target minor unit. At exact halves choose the even integer. Begin each target line at `floor(pᵢ × n / d)`. Distribute the difference from the rounded total by descending fractional remainder, one unit per line, breaking ties by ascending original position. Store the original amounts, currency, rate, target total and target lines together on the first successful shipment.

Target payments can reach 40,000,000 minor units. Apply this bound in place of the source payment bound. All refund paths must use the frozen target line payments and [T16](T16-partial-refunds.md) cumulative rounding. Return each credit with its target currency. Keep the journal, error order and stock behavior. The external rate is outside command identity. A replay must retain the original shipment or credit.

**Examples.** Three one-cent lines converted to X at 1/2 give a total of 2 and target lines `[1, 1, 0]`. Five source cents at 1/2 also give 2. A later rate of 3/2 leaves a full refund of the first basket at 2 X units, including a successful zero credit on line three.

**Contract obligations.** Require the nearest-even total, exact line priority, currency preservation and cumulative credits bounded by each target line. No successful operation may replace the original rate.

**Independent check.** Compare exact fractions at both half-tie parities and one numerator unit on either side. Try equivalent rates and changed rates between refunds. Detect independent line rounding, intermediate decimal truncation, conversion of each refund at the current rate and incorrect currency tags.
