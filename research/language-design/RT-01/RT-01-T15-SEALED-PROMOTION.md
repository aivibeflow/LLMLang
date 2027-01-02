# T15 sealed preflight for tagged promotion choices

- **Registry study** `sealed-assignment-calibration`, criteria c2 and c3
- **Experiment** T15-SEALED-PROMOTION-01
- **Baseline** `8f7fe56767b91dffef5e8f0bce14077658cb0ad2`
- **Status** Organizer-side native calibration, partial criterion evidence

## Scope and controlled changes

Can all five [T15 change axes](../../../agent-test-tasks/VARIANTS.md) be distinguished using the actual enum reason and amount, including cases where the net amount alone is insufficient? The [public T15 study](RT-01-T15-PROMOTION-CHOICE.md) exhausts the original gross and flag domain with separate archived basket observations. This experiment compiles changed policies and exercises a live ordered basket and journal against both the native stock provider and the tagged chooser. The [public T15 rules](../../../agent-test-tasks/examples/T15-promotion-combinations.md) govern unchanged behavior. The [protocol](T15-SEALED-PROMOTION-01/protocol.json) fixes the changes and evidence boundary.

| Change | Distinguishing operation |
| --- | --- |
| Coupon eligibility | Raise the Bonus coupon's minimum gross and compare a boundary request with the original eligibility. |
| Priority | Prefer Bonus over Exclusive on their exact tie, while a uniquely greater eligible offer remains the winner. |
| Stacking | Members can combine Bonus with Base. Nonmembers compare their flat Bonus against the still independently eligible Base. |
| Amount cap | Cap each eligible offer before comparison and apply the original order to capped ties. Preserve the selected amount in the stored decision. |
| Membership exclusion | Only members qualify for Bonus. Exclusive and the independent Base computation remain eligible under their original rules. |

Each private case has a genuine repeated-line basket anchor that is unique or tied at the highest eligible value under its selected policy. It also has a separate rule-discriminating direct probe. The distinction matters for priority: changing tie order cannot change a unique maximum, so the unique anchor preserves its result and a separate tie exposes the omission. Gross and flag coordinates lie inside the exhaustively public input domain. The private study differs by changed rule, catalog and new basket history.

## Native route and observations

The [templates](T15-SEALED-PROMOTION-01/bodies.json) produce a closed enum with an I64 amount for each reason. An ordinary wrapper calls the exact chooser and matches the actual returned enum into the same stable reason-plus-amount scalar convention as the public fixture. Both selected and omitted policy implementations are linked from one case library. The separate [native host](T15-SEALED-PROMOTION-01/native.rs) calls that wrapper and the exact archived native T07 stock provider. It validates whole-basket availability before invoking the chooser or mutating any stock. Accepted orders retain the winning reason, amount and net quote. Exact normalized replay returns the old reply, while changed flags at the same key conflict even when a fresh choice would return the same amount.

```mermaid
flowchart LR
  A["Ordered basket and normalized promotion flags"] --> J{"First request for key?"}
  J -->|No| R["Replay saved reply or refuse changed payload"]
  J -->|Yes| B["Check aggregated stock"]
  B -->|Insufficient| F["Return shortage without choosing or holding"]
  B -->|Sufficient| N["Call native enum chooser and native stock hold"]
  N --> S["Store full reason, amount, net and first payload"]
  S --> O["Compare in-memory snapshot to independent oracle"]
  F --> O
  R --> O
```

| Observable | Count per checked reference profile |
| --- | ---: |
| Actual unique and tied basket anchors | 5 each |
| Independent tag and amount probes | 70 |
| Whole basket and journal observations | 90 |
| Native chooser calls from successful basket holds | 20 |
| Native stock holds | 20 |
| Inert promotion-flag conflicts with identical fresh choices | 10 |
| Untouched stock-shortage cases | 10 |
| Distinguished policy omissions | 10/10 |
| Priority probes differing only in reason | 2 |

The [independent offer table and stock projection](T15-SEALED-PROMOTION-01/oracle.py) compare full replies, stock for both products, every order and exact normalized first payload against native observations. The [audit](T15-SEALED-PROMOTION-01/audit.py) verifies the unique and tied choices from the actual tag, confirms no second stock or chooser operation on replay or conflict, and checks that shortages consume neither. Native cancellation and shipment retain the stored decisions. O0 and O3 produce the same scoped observations. The tested enum packages report `NO_OBLIGATIONS` and native builds report `unchecked`. These statuses are separate from the existing unsupported exact enum/callee proof boundary and from the executable observations here. The Rust host is an in-memory basket and journal fixture, without a persistence or state theorem claim.

## Custody and criterion disposition

Criteria c2 and c3 have ten prepared and preflighted held-development cases for T15. The evaluator exercised actual native references and rule omissions under both anchor conditions. The wider roster, separate external reviewer approval, general tagged proof, durable sealed custody, and authorized trials remain open. The public [commitment ledger](T15-SEALED-PROMOTION-01/private-commitments.json) contains only random IDs and salted hashes. The exact rendered bodies, case inputs, code identities and observations are retained privately with mode `0600` under a temporary mode-`0700` organizer directory outside the repository and any participant workspace. Executor lifetime bounds availability.

The [runner](T15-SEALED-PROMOTION-01/check.py) and [aggregate audit](T15-SEALED-PROMOTION-01/organizer-audit.json) pin the baseline, toolchain, source templates, counts and dispositions. Use the historical Toolchain from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, CPython 3.12.14 and Rust 1.85.1 on Linux x86-64. The public audit needs no opening records. An authorized organizer can rerun in fresh restricted storage with the frozen case manifest and commitment ledger.

```sh
study=research/language-design/RT-01/T15-SEALED-PROMOTION-01
python3 -B "$study/audit.py"
PYTHONHASHSEED=37 python3 -B "$study/check.py" --private-root "$ORGANIZER_REPLAY" --server "$LLMLANG_SERVER" --label first
PYTHONHASHSEED=91 python3 -B "$study/check.py" --private-root "$ORGANIZER_REPLAY" --server "$LLMLANG_SERVER" --label second
python3 -B "$study/audit.py" --private-root "$ORGANIZER_REPLAY"
```
