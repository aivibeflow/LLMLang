# RT-01 — Public T10 basket holds with native stock and pricing

[T10](../../../agent-test-tasks/examples/T10-atomic-multi-item-holds.md) distinguishes an ordered request payload from product-level stock demand. It requires an all-or-nothing hold and one rebate on the basket gross. This bounded public calibration composes the exact native [T07 stock provider](RT-01-T07-NATIVE-STOCK-LEDGER.md) and [T05 pricing provider](RT-01-T05-T06-PROVIDER-REPLAY.md) with a basket host. It also reuses the [T09 journal's](RT-01-T09-IDEMPOTENT-COMPOSITION.md) first-payload check to distinguish equivalent stock effects from exact retries. The result supplies development fixtures for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).

## Method and scope

The finite grid includes two products at 606 and 250 cents, independent initial stocks from zero to four, both membership modes and every ordered list of one to four lines with quantities from one to three. It covers repeated product IDs and mixtures of products. Each total quantity falls within the public limit of 20. The host candidate aggregates demand by product, checks the stock on every product before transferring any, and invokes the exact native hold functions. It computes the basket gross and calls the compiled rebate once. The successful reservation is observed before two independently seeded continuations cancel or ship the held basket.

```mermaid
flowchart LR
    L["Ordered list with repeats and membership flag"] --> J["Retain exact normalized request for key comparison"]
    L --> D["Aggregate demand and compute basket gross"]
    D --> P{"All products have sufficient stock?"}
    P -- "No" --> F["Shortage with both stocks preserved"]
    P -- "Yes" --> H["Hold every required quantity and apply one basket rebate"]
    H --> C["Check cancellation and shipment from the held state"]
```

The diagram separates the ordered identity from the stock and price projection. The independent Python model computes a quantity multiset from the original lines, computes the gross and expected net directly, and derives both stock records at each boundary. For identity, a legacy single pair lifts to a one-element ordered list without otherwise changing the representation. The same native results can apply to fresh keys for different lists. The existing host journal tests such a changed payload after seeding its first record from the native result.

## Results

The 77,700 inputs include 3,824 successes and 73,876 shortages. The complete experiment makes 621,600 comparisons across four host implementations and two optimization settings, with bit-identical streams across the two settings for each implementation. The reference agrees on all tagged replies, prices, both product states after reservation and both terminal continuations.

| Host implementation | Mismatching inputs per optimization | Difference exposed |
| --- | ---: | --- |
| Reference | 0 | The independent reply, price and state projections all agree. |
| Debit products before completing the stock check | 16,266 | A shortage on a later product can leave an earlier product held. |
| Check individual lines against the original stock | 19,884 | Repeated lines can individually fit and collectively exceed stock, leading to an incorrect success. |
| Apply rebate separately to every line | 2,452 | The state transition can be correct while the returned net is wrong. |

At two units of A and B, `[(A,1),(B,3)]` and `[(A,1),(A,2)]` both return `Shortage` with each product preserved. The reference returns `Held(1006)` for a member request `[(A,1),(B,2)]`. It leaves A `(1,1,0)` and B `(0,2,0)`. Reversing the lines preserves all native behavior in 36,750 paired comparisons. In the same-key control the corresponding payload change returns `Conflict` without replacing the entry. Splitting demand across repeated lines and using one line for the same total also produce a conflict under the same key. The legacy singleton and an identical length-one list normalize to the same payload.

The reference checks single-threaded reservation and closure over the stated inputs. Concurrent publication, the complete public domain, production LLMLang collection contracts, held-out cases and live authoring results remain open. The host adapter has a single basket under observation and compares retry behavior through the existing journal fixture. It does not establish persistence or a full multi-order transaction system.

## Reproduction

Use Linux x86-64, CPython 3.12.14, Rust 1.85.1, the locked Toolchain at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.8.1.1`, Boogie 3.5.5, Z3 4.13.3-1 and .NET 8.0.419. The [runner](T10-BASKET-COMPOSITION-01/run.py), [native driver](T10-BASKET-COMPOSITION-01/drive.rs), [receipt](T10-BASKET-COMPOSITION-01/evidence.json) and [compressed streams](T10-BASKET-COMPOSITION-01/generated/) retain the exact inputs and provider identities, first divergences and complete observations. The input is two stock totals, membership and ordered product-quantity pairs. Each output has tag and net, two stock triples after reservation, and a success flag with two stock triples for each of cancellation and shipment. Seeds 37 and 91 reproduce all evidence. The diagram was checked against the host and oracle. Hosted rendering was not exercised.

```sh
fixture=research/language-design/RT-01/T10-BASKET-COMPOSITION-01
out=$(mktemp -d)
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```
