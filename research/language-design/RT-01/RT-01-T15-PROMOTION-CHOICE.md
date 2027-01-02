# RT-01 T15 promotion choice

[T15](../../../agent-test-tasks/examples/T15-promotion-combinations.md) requires a promotion decision that carries both a winning reason and an amount. A receipt with the correct amount can still record the wrong decision at a tie. This public calibration tests the complete price input domain and selected interactions with [T10 baskets](RT-01-T10-BASKET-COMPOSITION.md) and [T09 retry identity](RT-01-T09-IDEMPOTENT-COMPOSITION.md).

Gross is an integer in 0–40,000 cents. The input flags are membership, bonus, and exclusive. In descending tie priority, Exclusive offers 180 cents at gross of at least 1,200 when enabled. Bonus offers the base rebate plus 75 cents at gross of at least 600 when enabled. Base is always eligible. It pays the larger of the ordinary 100-cent rebate at gross of at least 1,000 and the member amount floor(gross/12) capped at 250 cents. The oracle selects the greatest amount from the eligible rows and retains the first row on equality.

## Native decision and observation

The production Toolchain compiles a closed enum with three variants, each with an I64 amount. A native wrapper matches the actual enum and projects it into `512 × tag + amount` for the hosted C ABI. Codes 0, 1, and 2 represent Exclusive, Bonus, and Base. Since all tested amounts are less than 512, decoding returns a unique pair. The oracle implements the public decision table over Python integers. The LLMLang body computes the base once and compares the active Exclusive offer to the best ordinary candidate before constructing its variant.

```mermaid
flowchart LR
    G["Gross and three flags"] --> Native["Native choose returns an enum"]
    Native --> Projection["Match reason and amount at the C boundary"]
    G --> Table["Independent ordered decision table"]
    Projection --> Compare["Compare reason and amount"]
    Table --> Compare
    Projection --> Basket["Replay accepted and rejected T10 basket observations"]
    Basket --> Journal["Check normalized flags in T09 request equality"]
```

The diagram separates direct pricing from the composed host controls. The retained T10 trace supplies stock and rejection observations from the prior native basket run. The Python host attaches the new promotion decision on success and uses T09’s existing retry decision. The combined observation belongs to the host fixture.

## Findings

Each variant was checked on all 320,008 inputs at both O0 and O3, for 2,560,064 native calls. The complete byte streams agree between optimization settings for each variant.

| Native variant | Mismatches per build | Earliest differing case |
| --- | ---: | --- |
| Reference | 0 | All winning amounts and tags match the table. |
| Stack Exclusive with the base rebate | 78,646 amount only | Gross 1,200, nonmember, Exclusive only gives Exclusive at 280 cents instead of 180. |
| Always prefer eligible Exclusive | 76,558 tag and amount | Gross 1,272 with all flags true gives Exclusive at 180 instead of Bonus at 181. |
| Favor Bonus at equality | 24 tag only | Gross 1,260 with all flags true gives Bonus at 180 instead of Exclusive at 180. |

Four basket cases cover repeated-item success, repeated-item shortage, mixed items and an inert Exclusive flag. Each case has four promotion-flag combinations at each optimization setting. Successful composed observations attach the chosen tag and discount to their simulated order and compute the reply from the same decision. Shortage retains the original stock and no order decision. Same-payload replay returns its stored reply. Both flags are independently part of request equality, including the inert case where changing Exclusive would leave a fresh price unchanged. Omitted flags normalize to false.

The native fixture embeds the old rebate calculation and publishes with `NO_OBLIGATIONS`. An alternate version calls the exact published T05 rebate provider. The Toolchain returns `UNSUPPORTED` for its required callee precondition under the enum-returning caller and refuses publication with `VerificationFailed`. Another version submits exact arithmetic and flag clauses on the scalar projection of the enum result. Authoring refuses that change with `ValidationFailed` and a floating-point operand diagnostic. A separate executable check confirms that the proposed rule guards partition all public inputs and that the active rule accepts the oracle result and excludes four adjacent amount or tag controls per input. These outcomes bound checked price behavior, contract authoring and publication separately.

The experiment leaves verified enum result contracts and their exact production caller correspondence open. The basket checks use four public examples and the archived T10 state transitions. Broader catalog sizes, a newly compiled combined basket/promotion service and sealed agent trials remain open.

## Reproduction

Use Linux x86-64, Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Boogie 3.5.5, Z3 4.13.3-1, .NET 8.0.419, Rust 1.85.1 and CPython 3.12.14. Build and configure the research server as in [T05–T06](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [runner](T15-PROMOTION-CHOICE-01/run.py) records source digests, exact bindings, native streams, diagnostics and host observations in its [receipt](T15-PROMOTION-CHOICE-01/evidence.json).

```sh
fixture=research/language-design/RT-01/T15-PROMOTION-CHOICE-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The [ordered streams](T15-PROMOTION-CHOICE-01/generated/) store one unsigned reason byte and one unsigned big-endian 16-bit amount per observation. The ordering key is gross, membership, bonus, and exclusive, with exclusive varying fastest. Each Boolean orders false before true. This is a complete finite comparison against a declared oracle. The comparison table gives counts and denominators directly. The diagram was checked against the implemented paths. Hosted rendering was not tested.
