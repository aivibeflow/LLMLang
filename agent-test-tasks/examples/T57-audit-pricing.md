# T57. Audit pricing contracts

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** The frozen [pricing project](projects/pricing.py). Keep all implementation files unchanged.

**Additional minimum capability.** Review of logically equivalent formulas and permitted nondeterminism.

## Inputs and inherited rules

- P1. `rebate(gross, member)` is independently callable with any gross in 0–40,000. `quote(unit, count, member)` admits any unit price in 0–2,000 and count in 1–20. All amounts are integer cents, counts are integers, membership is Boolean, bounds are inclusive and arithmetic is exact. Each operation must terminate normally without side effects on its full domain.
- P2. The store offers 100 cents at gross 1,000 or more, otherwise zero. Members also get an offer of one twelfth of gross rounded down, capped at 250 cents. Nonmembers have a zero member offer. Apply only the larger amount.
- P3. Return the winning offer label as a string with the amount. Use `None` for zero savings, even for members. Otherwise use `Store` or `Member` according to the winning offer. Either label is permitted at a positive tie. A conforming implementation can always prefer the same tied offer.
- P4. A quote applies the rebate at gross equal to unit price times count. Return the net price and the selected label. The public policy does not constrain intermediate computations or require different calls to make the same tie choice.

### Supplied contract

The supplied clauses use the public types and names above.

- C1. Admit precisely the independent input domains in P1. Each call returns normally, with no other effects.
- C2. For gross g let S be 100 if g > 999 and 0 otherwise. Let M be floor(min(g, 3,000) / 12) for members and 0 otherwise. The rebate amount is d = max(S, M).
- C3. The exact allowed rebate results are (0, `None`) when d = 0, and otherwise every pair (d, label) where label is `Store` with S = d or `Member` with M = d. An implementation may consistently choose one allowed pair.
- C4. The allowed quote results are exactly (g − d, label) for pairs (d, label) allowed by C2–C3 at g = count × unit for that membership. The choices have no cross-call constraints.

## Assignment

**Change.** Write only `audit.md`. Assess C1–C4 against P1–P4 and the frozen implementation. Justify the verdict on each clause, including whether the permitted result set is exact. Leave the clauses unchanged.

**Examples.** A nonmember buying two units at 500 pays 900 with `Store`. A member at gross 120 saves 10 with `Member`. The quote for any zero unit price is (0, `None`).

**Contract obligations.** Distinguish a required set of allowed outcomes from the freedom of an implementation to select a member of that set.

**Independent check.** Check the equivalent cap placement and integral threshold. Challenge both strict wins, the zero choice and positive ties. Count unjustified findings on equivalent expressions as false positives.
