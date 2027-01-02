# RT-01 T17 discount allocation

[T17](../../../agent-test-tasks/examples/T17-discount-allocation.md) allocates one order-level discount among original basket positions. The allocation must conserve the total and identify exactly which position receives each remainder cent. This public experiment compares a native integer allocation against an independently enumerated rational oracle, then applies the verified [T16 refund primitive](RT-01-T16-PARTIAL-REFUND.md) to frozen per-line payments.

For line gross `gᵢ`, total gross `G` and discount `D` between zero and `G`, the exact share is `D × gᵢ / G`. The implementation returns zero when `G` is zero. Otherwise it computes each floor and the remainder numerator using integer arithmetic. All remainders have denominator `G`, so comparing numerators gives the same ordering. A position's rank counts numerators above its own plus equal numerators at earlier positions. The rank wins a cent when it is below the difference between `D` and the sum of the floors. A fixed four-slot C ABI projection supplies zeros beyond the real positions. The runner checks those slots also receive zero.

```mermaid
flowchart LR
    A["Gross values in original order and total discount"] --> B["Integer floors and remainder numerators"]
    B --> C["Rank by remainder, then original position"]
    C --> D["Allocate the remaining cents"]
    A --> E["Enumerate rational floor-or-ceiling vectors"]
    D --> F["Compare every original position"]
    E --> F
    D --> P["Freeze each line's paid amount"]
    P --> R["Refund that line using its own T16 counters"]
```

The diagram distinguishes the native rank calculation and the independent optimization oracle. The oracle enumerates the floor or ceiling of every exact rational share, keeps vectors that sum to the discount, minimizes total absolute rounding error and prefers the lexicographically greatest vector on ties. This gives an independently computed position result even when several candidates conserve the same number of cents.

## Findings

Each matrix includes all ordered baskets of one to four gross values in 0–7 cents, with every integer discount from zero to gross. Six additional cases cover the assignment examples, full discount and gross of 40,000 cents. Each variant and optimization setting checks 67,882 vectors, 264,501 real positions and 271,528 ABI calls including padding. Across three variants and O0/O3 this gives 1,629,168 allocation calls.

| Variant | Wrong vectors per build | Wrong real positions per build |
| --- | ---: | ---: |
| Reference | 0 | 0 |
| Reverse tie priority | 13,230 | 27,076 |
| Move one remainder cent from the last winner to the next eligible position | 57,592 | 115,184 |

Every variant conserves the total and stays within line gross bounds throughout the matrix. Position-by-position comparison detects both controls. In the separate grouping control, two physically distinct 400-cent positions for the same product and a third 400-cent position receive `[34, 34, 33]` with a 101-cent discount. Merging the first two, allocating and then redistributing their share gives `[34, 33, 34]`, with the same order total. The assignment's 100-cent discount gives `[34, 33, 33]` and a return of line 2 credits 367 cents. Gross values `[606, 500]` receive `[55, 45]`.

The Toolchain verified the same exact T16 refund binding before the experiment ran. Applying it to four baskets checks 44 refund prefix calls over 24 ordered line partitions per optimization. Each line's complete refunds equal its frozen paid amount. A separate 13-command host history covers position and operation conflicts, replay after other changes, out-of-range position before excess, missing and not-shipped orders, and the multi-line legacy refusal. Legacy and line-specific refunds share the counter on a single-line order. The history checks the two untouched positions while refunding the second position of the three-line order.

The allocation fixture publishes with `NO_OBLIGATIONS`. The native matrix checks fixed-arity integer allocation over the listed inputs, and the host experiment checks journal and per-line state composition. Scope remains open for a verified allocation contract, a production bounded collection representation, shipment and refund persistence, other concurrent histories and sealed agent trials.

## Reproduction

Use Linux x86-64, Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Boogie 3.5.5, Z3 4.13.3-1, .NET 8.0.419, Rust 1.85.1 and CPython 3.12.14. Configure the server and pinned tools as in [T05–T06](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [runner](T17-DISCOUNT-ALLOCATION-01/run.py) records source digests, exact bindings, counts and journal observations in the [receipt](T17-DISCOUNT-ALLOCATION-01/evidence.json). The [generated streams](T17-DISCOUNT-ALLOCATION-01/generated/) record the gross vector, discount in cents and all observed allocations for each input and variant as gzip JSON Lines.

```sh
fixture=research/language-design/RT-01/T17-DISCOUNT-ALLOCATION-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The table presents exact counts on a finite exhaustive grid and selected boundary inputs. The diagram was checked against the runner. Hosted rendering was not tested.
