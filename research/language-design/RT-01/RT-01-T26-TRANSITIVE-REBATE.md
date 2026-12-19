# RT-01 T26 transitive rebate migration

[T26](../../../agent-test-tasks/examples/T26-transitive-contract-change.md) extends the [T05–T06 provider fixture](RT-01-T05-T06-PROVIDER-REPLAY.md) with a shared adapter and a reconciliation entry point. The supplied new provider accepts only positive gross amounts. Existing clients need zero-price quotes and zero rebates to remain valid. The experiment asks whether the production Toolchain admits the guarded adapter, preserves both downstream caller contracts and resolves all transitive calls to one consistent graph.

Both provider editions implement the original rebate. Only the adapter's logic changes between editions. Its zero case returns zero immediately, and every positive input goes to the exact new provider implementation and required contract. The checkout, receipt and reconciliation source templates retain their behavior and public contract identities. Their pinned callees change to the exact new dependencies. Each package has an immutable published snapshot with its direct dependency versions in the manifest.

```mermaid
flowchart TD
    R["Reconcile: add exact checkout and receipt results"] --> C["Checkout: gross minus rebate"]
    R --> T["Receipt: rebate"]
    C --> A["Verified adapter on the original domain"]
    T --> A
    A -->|Gross is zero| Z["Return zero"]
    A -->|Positive gross| P["Exact restricted provider and required contract"]
```

The diagram shows the revised graph. It shares a single adapter as the reconvergence point. The production preview of each reconciliation root must expose exactly the five directed edges, including the adapter-to-provider call and both separate client calls into the adapter. Old and new roots each select their own complete graph. A separate clean catalog imports and builds each graph from its immutable publications.

## Findings

The Toolchain verifies and publishes all four adapter and client packages for each edition. Both reconciliation previews report exactly the intended five edges. The new caller templates differ only at exact call pins and the public contract identities remain the same. An attempt to use the old adapter implementation and required contract while selecting the new adapter version returns `ValidationFailed`.

| Native entry | Exhaustive inputs per configuration | Compared result |
| --- | ---: | --- |
| Adapter | 80,002 | Rebate for every gross and membership flag |
| Receipt | 80,002 | Rebate for every gross and membership flag |
| Checkout | 80,040 | Net amount for every unit price, quantity and membership flag |
| Reconciliation | 80,040 | Original gross for every checkout input |

Across two editions, two optimization settings and incremental versus clean catalogs, all 2,560,672 native observations agree with the independently evaluated arithmetic. The example of two units at 606 cents for a member gives 1,111 checkout cents, 101 rebate cents and 1,212 reconciled cents. At zero the clients all return zero. A synthetic offsetting-output control changes the example to 1,112 and 100 while keeping reconciliation at 1,212. Checking the two client results individually distinguishes it.

Removing the adapter's zero guard produces `REJECTED` with a callee-precondition failure. Separately, a provider with the same body and positive-gross input but only a result range of 0–250 produces `UNKNOWN` for the adapter's exact guarantee and refuses publication. The weaker contract leaves a modular outcome unproved even while the existing implementation computes the original rebate. The clean builds use previously published accepted inputs. Deployment coordination to change an external active root, general source-to-backend correspondence and sealed agent trials remain open.

## Reproduction

Use Linux x86-64, Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Boogie 3.5.5, Z3 4.13.3-1, .NET 8.0.419, Rust 1.85.1 and CPython 3.12.14. Configure the pinned server and tools as in [T05–T06](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [runner](T26-TRANSITIVE-REBATE-01/run.py) retains the exact pins, proof checks, control outcomes and artifact digests in the [receipt](T26-TRANSITIVE-REBATE-01/evidence.json).

```sh
fixture=research/language-design/RT-01/T26-TRANSITIVE-REBATE-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The [gzip streams](T26-TRANSITIVE-REBATE-01/generated/) contain signed big-endian 64-bit values. The adapter and receipt use ascending gross, with false before true. Checkout and reconciliation use ascending unit, quantity and membership, with membership varying fastest. The table presents exact finite denominators. The diagram was checked against the recorded call identities. Hosted rendering was not tested.
