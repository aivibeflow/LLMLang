# RT-01 T20 split fulfillment

[T20](../../../agent-test-tasks/examples/T20-split-fulfillment.md) reserves stock across three independent warehouses, ships part of an order from a named warehouse and releases the balance on cancellation. An aggregate total alone cannot distinguish the source warehouse or the ownership of its held units. The experiment checks the full warehouse and order projections against an independently enumerated unit-ownership model.

The Rust host keeps each order's original allocation, held units, shipped units and released units at A, B and C. It calls the exact [T07 native stock operations](RT-01-T07-NATIVE-STOCK-LEDGER.md) for each admitted warehouse change. Reserving first checks the order identity and combined availability, then exhausts A, B and C in order. Shipping first checks existence, whether any hold remains, and whether the selected warehouse contains enough of that order's held units. Cancellation releases each remaining amount to its original warehouse. The sequential fixture exposes state only after the whole command.

```mermaid
flowchart LR
    A["Order command and three warehouse states"] --> C["Check identity and command-specific capacity"]
    C -->|Refused| R["Return the error and retain all records"]
    C -->|Admitted| N["Apply exact native warehouse transfers"]
    N --> O["Observe reply, stock and every order record"]
    A --> M["Independent unit-ownership transition"]
    M --> P["Project complete expected state"]
    O --> V["Compare all fields and both conservation laws"]
    P --> V
```

The diagram distinguishes the native fixture and the independent oracle. The oracle assigns each unit to available stock, an active order or a shipped order in its original warehouse, and derives released counts from original allocations. It combines states that differ only by a permutation of units within a warehouse and ownership class. Replies, conservation and other orders' records are checked independently of the total number shipped.

## Findings

The reference graph contains 24,742 reachable states across all 27 initial triples with 0–2 units per warehouse and two order IDs. The runner compares 40 command inputs per state, covering all feasible positive amounts in that graph and representative rejected larger amounts. It also checks three prefix histories with eight order slots, including the public example, retry of an ID after a rejected reserve, and the 10-unit warehouse and 20-unit request bounds. Altogether there are 989,695 observations per variant and optimization and 5,938,170 native fixture comparisons.

| Variant | Divergent observations per build | What changes |
| --- | ---: | --- |
| Reference | 0 | Replies, warehouses and all order records agree. |
| Ship another order's held stock | 2,531 | An Excess reply can still accompany changed warehouse and order records. |
| Return already shipped stock on cancellation | 9,087 | The released counts absorb previously shipped units while warehouse totals remain conserved. |

Both mutants satisfy the aggregate warehouse and per-order conservation equations in the observed rows. Comparing exact state and unchanged records catches their errors. From the public initial stock `(2,3,1)`, the first reservation allocates `(2,2,0)`. Shipping three from B fails, shipping one from B leaves three held, and cancellation releases `(2,1,0)`. The final available stock is `(2,2,1)` with one shipped unit at B.

The Toolchain reports `NO_OBLIGATIONS` for the exact reused T07 subject. The host applies the cross-warehouse admission checks and maintains indexed order state. The evidence supports the declared sequential fixture and finite oracle. Production state verification, concurrent and durable atomicity, full coverage of the larger order catalog and sealed agent trials remain open.

## Reproduction

Use Linux x86-64, Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Boogie 3.5.5, Z3 4.13.3-1, .NET 8.0.419, Rust 1.85.1 and CPython 3.12.14. Configure the research server as in [T05–T06](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [runner](T20-SPLIT-FULFILLMENT-01/run.py), [Rust driver](T20-SPLIT-FULFILLMENT-01/drive.rs) and [receipt](T20-SPLIT-FULFILLMENT-01/evidence.json) preserve exact input sources, native identities, observations and first discrepancies.

```sh
fixture=research/language-design/RT-01/T20-SPLIT-FULFILLMENT-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The [archive](T20-SPLIT-FULFILLMENT-01/generated/) holds gzip CSV streams. The input rows contain initial totals, three warehouse triples, one 13-column record per order and a command. The result rows replace the initial totals and command with one four-column reply and retain the warehouse triples and order records. The table gives exact categorical counts. Mermaid source was inspected against the paths in the fixture. Hosted rendering was not tested.
