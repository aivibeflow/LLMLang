# T20. Split fulfillment

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** Independent warehouse fixture with a single product and read-only inventory and order views.

**Additional minimum capability.** Atomic updates across indexed records and contracts relating old and new state.

## Inputs and inherited rules

Warehouses A, B and C each start with 0–10 available units, zero held and zero shipped. Run 1–32 sequential commands. Order IDs are 1–8, warehouse IDs are A, B or C and requested quantities are 1–20. All amounts are integers. An order keeps its original allocation and the remaining held, shipped and released counts per warehouse.

## Assignment

**Change.** Implement the following transitions. Errors leave every record unchanged.

| Command | Checks in order | Success |
|---|---|---|
| `reserve(id,q)` | `Duplicate` for any existing ID, then `Shortage` for insufficient combined availability | Hold exactly q, exhausting A before B before C. Return `Held(a,b,c)` with the allocation. |
| `ship(id,w,q)` | `Missing` for absent order, `Closed` for zero total remaining, then `Excess` if q exceeds this order's hold at w | Move q from held to shipped at w. Return `Shipped(r)` with the total remaining across warehouses. |
| `cancel(id)` | `Missing`, then `Closed` as for shipment | Return each remaining hold to its original warehouse and return `Released(a,b,c)` with the released counts. |

**Examples.** Start at `(2,3,1)`. Reserve order 1 for four units to get `Held(2,2,0)`. Shipping three from B returns `Excess`. Shipping one from B gives `Shipped(3)`. Cancellation returns `Released(2,1,0)`, leaving available counts `(2,2,1)` and one shipment at B.

**Contract obligations.** Enforce the allocation priority and exact deltas. For each warehouse, available + held + shipped equals its initial stock. For each order and warehouse, held + shipped + released equals the original allocation. All counts stay nonnegative. Preserve other orders.

**Independent check.** Reconstruct each unit's location from the command prefix. Interleave two orders, cancel after partial dispatch and retry a rejected ID. Catch shipping another order's stock and returning already shipped units even when aggregate order totals look plausible.
