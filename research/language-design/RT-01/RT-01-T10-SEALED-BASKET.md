# T10 sealed preflight for five basket changes

- **Registry study** `sealed-assignment-calibration`, criteria c2 and c3
- **Experiment** T10-SEALED-BASKET-01
- **Baseline** `63332860529c76b2b61fd88a741570d5d066aea8`
- **Status** Organizer-side native calibration, partial criterion evidence
- **Evidence** Ordinary native stock and pricing with an independently checked host basket journal

## Question and scope

Can each of the five [T10 variant axes](../../../agent-test-tasks/VARIANTS.md) distinguish a changed rule without disturbing ordered retry identity, atomic shortage behavior or terminal stock movement? The [public T10 study](RT-01-T10-BASKET-COMPOSITION.md) checks a complete bounded grid of 77,700 stock and basket combinations and separate seeded journal controls. This experiment adds frozen changed-rule histories at initial stock totals outside that grid. It starts cases from a real held basket under the ordinary [T10 rules](../../../agent-test-tasks/examples/T10-atomic-multi-item-holds.md). The two starter conditions refer to the held basket's ordered lines before enabling the change, with disjoint products or at least one repeated product. The [preregistered protocol](T10-SEALED-BASKET-01/protocol.json) fixes those interpretations, the comparison and its falsifiers.

| Changed rule | Expected observation |
| --- | --- |
| Basket bound | A fresh request with too many lines is refused even if sufficient stock is available. An already held basket retains its original replay result. |
| Duplicate product | A repeated product makes a fresh basket invalid under the changed rule. A previously admitted repeated basket preserves its ordered identity and stored price. |
| Stock priority | On aggregate shortage the reference identifies the first insufficient product in input order. The control chooses the numerically lowest insufficient product. Neither makes a stock change. |
| Basket rebate | Cap the original once-per-basket rebate. Gross and stock projections stay the same and the stored net amount reflects the adjusted discount. |
| Quantity cap | Refuse an otherwise valid fresh reservation above the new total-quantity limit. An aggregate exactly at the limit remains eligible. |

The amended rules operate inside the original maximum of four lines and total quantity twenty on every submitted basket. Rule-validation or shortage failures store their new first result under the request key, preserving earlier journal entries, the order table and stock. The retained quote reflects the policy used when the original request was admitted.

## Method and findings

The Rust [basket host](T10-SEALED-BASKET-01/drive.rs) calls unchanged native T07 stock operations and the verified T05 rebate provider with the prior exact pins. For one request it maintains a normalized ordered journal payload and separately aggregates product demand. A fresh, successful basket prechecks all stock, then holds each affected product and calls the native rebate exactly once. The legacy singleton maps to the same ordered singleton payload as its list spelling. A fresh cancellation or shipment uses actual native release or sell and preserves the order's stored basket and net amount.

The [independent oracle](T10-SEALED-BASKET-01/oracle.py) derives both stocks from the current held and shipped basket records, computes the independent amount, and compares reply, journal, order and stock fields at every step. It checks counts of invoked host-to-native operations as well. The sealed controls include post-change replay of the old basket, the reordered same-key conflict, an independently distinguishable selected-rule outcome, and actual terminal movement. The stock-priority fixture runs both orders of the two insufficient lines as distinct requests. Both keep the original stock and order frames unchanged.

```mermaid
flowchart LR
    A["Hold actual old basket through native stock and rebate"] --> B["Enable the selected change"]
    B --> C["Replay old order or compare reordered same-key payload"]
    B --> D["Check fresh basket, aggregate demand, then native hold and rebate"]
    D --> E["Cancel old basket and ship a new basket with actual stock calls"]
    C --> F["Compare reply and every retained order and journal projection"]
    E --> F
```

| Observable | Count per reference candidate and optimization |
| --- | ---: |
| Actual old-basket starters | 5 disjoint, 5 repeated |
| Whole command observations | 92 |
| Reference mismatches | 0/92 |
| Intended omission controls distinguished | 10/10 |
| Retained old-basket replays and reordered same-key conflicts | 10 each |
| Legacy singleton to ordered singleton replays | 10 |
| Individual native holds and native rebate invocations | 29 and 22 |
| Native basket cancellation and shipment outcomes | 10 each |

The aggregate [organizer audit](T10-SEALED-BASKET-01/organizer-audit.json) retains counts and input hashes. Two hash-seed runs produced byte-identical private observations. The predictions agree for both native and host optimization settings. Those replays share one frozen cohort. The verified pricing result applies to the underlying rebate. The Rust basket host and journal evidence are finite, single-threaded observations with no concurrency, durable publication or general LLMLang collection proof.

## Criterion disposition and custody

Criterion c2 has ten changed development cases prepared and preflighted under temporary restricted custody for T10. Criterion c3 has an actual inherited starter for each cell, independent state and pricing observations, and a discriminating native control. Both remain open for the broader roster, external review and approval required before confirmation use, and a durable sealed archive. No participant sessions were run.

The [public commitment receipt](T10-SEALED-BASKET-01/private-commitments.json) contains only random identifiers and salted hashes. Original records and openings occupy a mode-`0700` organizer directory outside repository and participant trees. Private files use mode `0600`. The current temporary executor bounds retention. A custodian needs the manifest and its frozen commitment ledger before rerunning. The public ancestry audit requires neither.

Use Linux x86-64, CPython 3.12.14, rustc 1.85.1 and the pinned Toolchain from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with Boogie 3.5.5, Z3 4.13.3 and .NET 8.0.419. The [runner](T10-SEALED-BASKET-01/check.py) records exact provider identities and uses the existing ordinary native build path.

```sh
study=research/language-design/RT-01/T10-SEALED-BASKET-01
python3 -B "$study/audit.py"
PYTHONHASHSEED=37 python3 -B "$study/check.py" --private-root "$ORGANIZER_REPLAY" --server "$LLMLANG_SERVER" --label first
PYTHONHASHSEED=91 python3 -B "$study/check.py" --private-root "$ORGANIZER_REPLAY" --server "$LLMLANG_SERVER" --label second
python3 -B "$study/audit.py" --private-root "$ORGANIZER_REPLAY"
```
