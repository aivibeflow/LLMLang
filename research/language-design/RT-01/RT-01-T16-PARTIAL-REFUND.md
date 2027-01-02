# RT-01 T16 partial refund

[T16](../../../agent-test-tasks/examples/T16-partial-refunds.md) asks a shipped single-line order to support incremental refunds without repricing the shipment. The decision uses the original quantity `Q` and paid cents `P`. With `r` already refunded and a new valid quantity `q`, its credit is `F(r + q) − F(r)`, where `F(x) = floor(P × x / Q)`. The objective is to verify the exact scalar decision, check that ordered partial returns reach the same final entitlement, and exercise retries and errors independently of the arithmetic.

## Decision and transition boundary

The LLMLang function receives the paid amount, original quantity, previously refunded quantity, previously credited cents and new quantity. Its precondition bounds `P` to 0–40,000 cents, `Q` and `q` to 1–20, and `r` to 0–`Q`. It requires that the current credit sum `C` is `F(r)` by the inequalities `Q × C ≤ P × r < Q × (C + 1)`. A result of −1 denotes excess. A successful nonnegative result must keep the new credit sum within the paid amount and satisfy the same floor inequalities at `r + q`. These bounds keep the divisor positive and the products within the checked integer range.

```mermaid
flowchart TD
    A["Refund request with key, order and quantity"] --> J["Look up first payload and reply"]
    J -->|Same| R["Replay stored reply"]
    J -->|Different| C["Conflict"]
    J -->|Absent| O["Check existence, shipment and line count"]
    O -->|Rejection| S["Save first reply"]
    O -->|Single shipped line| F["Compute cumulative credit difference"]
    F -->|Excess| S
    F -->|Valid, including zero credit| U["Advance quantity and credit sum"]
    U --> S
```

The diagram describes the bounded host experiment. Quantity and credits change only on the fresh successful route. The host uses the existing [T09 retry decision](RT-01-T09-IDEMPOTENT-COMPOSITION.md) and reads the exact [T15 price stream](RT-01-T15-PROMOTION-CHOICE.md) for the example payment and the retrospective repricing control. Its frozen shipment and stock are observed separately from the mutable counters. The scalar Toolchain proof covers the credit computation and guard. Host state, durability and request processing retain separate evidence.

## Findings

The production verifier published the exact contracted reference as `VERIFIED`. Both arithmetic fault bodies have an inhabited input domain and a source-confirmed postcondition counterexample. Their contracted publications return `VerificationFailed`. Separate no-obligation fixture builds execute those fault bodies for finite comparison. The reference matrix executes the published verified subject.

| Candidate | Divergent partitions per build | Divergent steps per build |
| --- | ---: | ---: |
| Cumulative floor difference | 0 | 0 |
| Round each refund independently | 27,035 | 58,732 |
| Spread the uncredited balance over the remaining units | 11,888 | 25,294 |

Each build checks every ordered positive partition of quantities 1–9 for 63 selected paid amounts, including zero and 40,000 cents. This gives 32,193 partitions and 145,152 steps per candidate and optimization setting. The three candidates give 870,912 native step comparisons across O0 and O3. The oracle uses exact rational arithmetic. Each mutant advances its own cumulative state, so its mismatches can include propagation of an earlier bad credit.

The runner captures each exact production Boogie body and verifies its source digest. At ten selected input states per candidate, it keeps the body's commands, asserts its entry premises and checks independently required outcomes. The resulting 60 ground procedures check both native and oracle outcomes. All 30 native outcomes are consistent with the emitted body. The oracle procedures identify five discrepancies for independent rounding and one for redistributing the remaining balance. The selected states include both production counterexamples, excess, zero price, and maximum quantity and price boundaries.

Returning the three units of the 1,100-cent example with fresh keys credits 366, 367 and 367 cents. Replaying the first request after the second return leaves the two-unit state and returns the original 366-cent reply. Fresh `Missing`, `NotShipped`, `MultiLine` and `Excess` replies enter the journal. The `NotShipped` and `MultiLine` examples use a quantity that would exceed the single-line remainder, exercising the earlier guards. A previously rejected key retains its reply after completion. In the zero-price control, three fresh successful requests consume all three units for zero cents, while a replay consumes none.

Repricing the unreturned items would credit 300 cents on the first refund by removing the original 100-cent rebate when gross falls below 1,000. That control fails the entitlement check immediately. Crediting the cached success again fails on the first replay. These observations use a single in-memory journal and finite histories. Arbitrary request histories, durability, payment-provider side effects, multi-line allocation and sealed trials remain open.

## Reproduction

Use Linux x86-64, Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Boogie 3.5.5, Z3 4.13.3-1, .NET 8.0.419, Rust 1.85.1 and CPython 3.12.14. Configure the research server and pinned tools as in [T05–T06](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [runner](T16-PARTIAL-REFUND-01/run.py) preserves exact bindings, source and server digests, solver dispositions, counterexamples and histories in the [receipt](T16-PARTIAL-REFUND-01/evidence.json).

```sh
fixture=research/language-design/RT-01/T16-PARTIAL-REFUND-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The retained [generated artifacts](T16-PARTIAL-REFUND-01/generated/) contain original production obligations, replay obligations and deterministic gzip JSON Lines. Each line records the original quantity, paid cents, ordered partition and observed credits for one native variant. The matrix reports categorical outcomes with explicit denominators. The diagram was checked against the fixture paths. Hosted rendering was not tested.
