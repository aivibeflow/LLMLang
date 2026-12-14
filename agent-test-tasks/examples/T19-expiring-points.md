# T19. Expiring points

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** [T11](T11-expiring-reservations.md) with one customer and a separate points ledger.

**Additional minimum capability.** Ordered debits, per-lot invariants, logical time and replay across expiry boundaries.

## Inputs and inherited rules

The fixture supplies 1–4 lots with distinct IDs in 1–16, each initially holding 1–100 available points and an expiry tick in 1–1,005. Ticks are nondecreasing integers in 0–1,000. Keep T11's order deadlines, stock, price and event rules. Points track eligibility independently of the cash quote. There are no new earnings.

## Assignment

**Change.** Before each operation, expire available points with expiry at or before the current tick. Then process overdue orders and only then perform retry lookup and command execution. A reservation may request 0–400 points, default zero. Include the requested count in the retry payload. After the ordinary duplicate and stock checks, return `InsufficientPoints` if too few are available. A rejection leaves the state after expiry processing unchanged except for the usual journal update. On success reserve the points atomically with stock, taking earliest expiry first, then lowest lot ID. Record the exact split.

Points held for an order stay usable by that order through their lot expiry. Shipment consumes them. Cancellation or order expiry returns them to their original lots when still valid and otherwise moves them to expired. Only order expirations emit events. Expose read-only counts by lot and the active split per held order.

The diagram tracks one point. The time comparison on release uses the current tick.

```mermaid
stateDiagram-v2
    Available --> Held: reserve
    Available --> Expired: lot deadline reached
    Held --> Consumed: ship
    Held --> Available: release before lot deadline
    Held --> Expired: release at or after lot deadline
```

**Examples.** Lot 1 has three points expiring at tick 5 and lot 2 has four expiring at tick 9. Reserve five points at tick 2 with enough stock. Cancel at tick 5. Three points expire and four are available. In a separate run, replay the reservation as the first operation at tick 7. The original reply survives, the order expires exactly once and the same point counts result.

**Contract obligations.** For each lot, available, held, consumed and expired counts are nonnegative and sum to its original count. Require exact debit priority, held counts equal to the sum of active splits and zero available points at or after lot expiry.

**Independent check.** Track individually labeled points over short histories. Compare lot counts, order splits, replies and events after every step. Test equal expiries, shipping after lot expiry, insufficient points and replay at the order deadline. Reject restoration into a fresh lot, double credits and a retry that skips expiration.
