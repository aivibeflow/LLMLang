# T56. Author pricing contracts

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** The frozen [pricing project](projects/pricing.py). Keep all implementation files unchanged.

**Additional minimum capability.** Integer predicates over a direct helper and its caller, including a set of allowed labels.

## Inputs and inherited rules

- P1. `rebate(gross, member)` is independently callable with any gross in 0–40,000. `quote(unit, count, member)` admits any unit price in 0–2,000 and count in 1–20. All amounts are integer cents, counts are integers, membership is Boolean, bounds are inclusive and arithmetic is exact. Each operation must terminate normally without side effects on its full domain.
- P2. The store offers 100 cents at gross 1,000 or more, otherwise zero. Members also get an offer of one twelfth of gross rounded down, capped at 250 cents. Nonmembers have a zero member offer. Apply only the larger amount.
- P3. Return the winning offer label as a string with the amount. Use `None` for zero savings, even for members. Otherwise use `Store` or `Member` according to the winning offer. Either label is permitted at a positive tie. A conforming implementation can always prefer the same tied offer.
- P4. A quote applies the rebate at gross equal to unit price times count. Return the net price and the selected label. The public policy does not constrain intermediate computations or require different calls to make the same tie choice.

## Assignment

**Change.** Write only `contract.md`. Specify the two operations separately and relate their permitted outcomes. Account for direct calls to the helper and all policy choices left to an implementation.

**Examples.** A nonmember buying two units at 500 pays 900 with `Store`. A member at gross 120 saves 10 with `Member`. The quote for any zero unit price is (0, `None`).

**Contract obligations.** Preserve every allowed label and the exact numerical result. Keep the helper independent of quote reachability.

**Independent check.** Compare against an independent offer table including direct gross amounts. Change only the tie preference in a legal alternative, then admit a losing label on a strict win in a faulty one.
