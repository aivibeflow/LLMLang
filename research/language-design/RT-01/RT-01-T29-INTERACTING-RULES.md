# RT-01 T29 interacting pricing and expiry rules

[T29](../../../agent-test-tasks/examples/T29-interacting-rules.md) introduces policy 3 for fresh orders. It couples a total that includes shipping with a lifetime computed from the two original offers. Shipping is 80 cents when merchandise net is below 1,500 cents, including at zero gross. The hold lasts eight ticks only when the member offer is strictly greater than the ordinary offer. Old orders retain their original quote, tag and deadline.

The native LLMLang function calls the exact policy-2 provider previously published in [T14](RT-01-T14-POLICY-CUTOVER.md). It calculates merchandise net from that rebate, charges the fee on the net and determines whether the rebate exceeded the known ordinary offer. The native return is the total cents plus 100,000 for an eight-tick hold. All totals fit below the encoding offset. The authored scalar contract covers each gross and membership case, with matching consequences where guards overlap. The floor cases use exact integer quotient inequalities; the other cases specify their result directly.

```mermaid
flowchart LR
    A["Gross and membership"] --> R["Exact policy-2 rebate call"]
    R --> N["Merchandise net"]
    N --> F["Shipping fee based on net"]
    R --> D["Duration from strict comparison with ordinary offer"]
    F --> S["Freeze total and deadline on successful reserve"]
    D --> S
    S --> H["Expire due holds before replay"]
    S --> C["Read the stored total from every state"]
```

The diagram shows that the scalar result supplies both values for the same successful reservation. The host fixture preserves ordered baskets, tests aggregate stock demand before committing a change, and looks up the retry key after expiring due orders. Independent replay checks each observable reply and event against the public transition examples.

## Findings

The exact compound reference contract verifies and publishes in the Toolchain. Both mutant contracts yield `REJECTED` and source-confirmed counterexamples. Charging by gross fails at 1,500 cents for a nonmember, and extending ties fails at 11 cents for a member with a zero rebate. Separate native control builds keep the verified provider precondition while leaving the incorrect result clauses out of their fixture contracts.

| Native candidate | Price-only discrepancies per build | Duration-only discrepancies per build |
| --- | ---: | ---: |
| Reference | 0 | 0 |
| Compute shipping from gross | 300 | 0 |
| Extend the hold when offers tie | 0 | 324 |

The matrix checks both membership values for all 40,001 gross amounts, for 480,012 calls across three candidates and O0/O3. For nonmembers, gross 1,649 costs 1,579, while 1,650 costs 1,500. For members at tick 4, gross 1,800 yields 1,650 and deadline 9, while gross 1,812 yields 1,661 and deadline 12. The host returns the stored reply when the first request reappears as the due order expires at tick 9. A zero-gross hold pays 80 cents and expires at its five-tick deadline. The upper logical boundary observes deadline 1,008.

The host history also checks duplicate-before-stock precedence, shortage without a new order, conflict on a changed payload, and receipts for shipped, cancelled, missing and older orders. It reads exact original prices for two prior policy tags from the [T28 archive](RT-01-T28-HISTORICAL-MIGRATION.md). Skipping expiry during replay fails at the sixth operation. Repricing a historical receipt fails at the tenth. The scalar proof applies to the encoded price and duration. Wider order-state verification, storage durability for the combined host fixture and sealed evaluation remain open.

## Reproduction

Use Linux x86-64, Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Boogie 3.5.5, Z3 4.13.3-1, .NET 8.0.419, Rust 1.85.1 and CPython 3.12.14. Configure the pinned server as in [T05–T06](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [runner](T29-INTERACTING-RULES-01/run.py) records source identities, exact required contracts, production outcomes and host histories in its [receipt](T29-INTERACTING-RULES-01/evidence.json).

```sh
fixture=research/language-design/RT-01/T29-INTERACTING-RULES-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The [gzip native streams](T29-INTERACTING-RULES-01/generated/) contain one signed big-endian 64-bit encoded result per input, in increasing gross order and false before true membership. The table gives categorical counts on the declared finite domain. The diagram was checked against both native calls and host transitions. Hosted rendering was not tested.
