# RT-01 — Ten public development variants for T04

The [variant protocol](../../../agent-test-tasks/VARIANTS.md) calls for a positive reference, distinguishing fault and an independently scored scope for each concrete development cell. This follow-up makes the T04 five-by-two design concrete with ten exposed cases. These are public practice controls. They do not count toward the private sealed or independently evaluated live sets in [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).

Each case starts from a two-function pricing rule with the published input domains: unit price 0–2,000 cents, quantity 1–20, both membership cases, and direct helper gross 0–40,000. Only the named rule changes within each case. The quote exports an observable winner tag in addition to net amount, permitting a distinguishing fault at an equal-valued offer. The ABI packs amount and tag as four times the amount plus a tag in 0–2. The helper and the quote both carry that observation. The alternate fixture for the helper-only tie starts with an ordinary amount of 201 to move the tie sufficiently high to choose an unreachable gross. That amount is fixed for both arms of that cell.

The runner's reference constructs intervals from the first gross that enables each offer and then evaluates which enabled offer and winner are best. It chooses a witness where the changed rule and its predecessor differ. The candidate uses direct quotient, cutoff and comparison expressions and the actual Toolchain with an exact helper pin. Its mutant returns the predecessor value only at that witness. A deliberately weak helper contract bounds the returned code for safe arithmetic. A Toolchain verification success certifies the admitted clauses. The independent oracle checks exact pricing behavior and reachability through both entry points.

```mermaid
flowchart LR
    B["One rule edit and one fixture condition"] --> T["Independent offer intervals"]
    T --> W["Select reachable or helper-only witness"]
    B --> S["Build exact quote/helper packages"]
    W --> S
    T --> E["Compare both full input domains"]
    S --> E
    E --> C["Check changed rule and seeded-fault exposure separately"]
```

| Changed rule | Reachable control gross | Changed quote observations | Helper-only control gross | Changed quote observations |
| --- | ---: | ---: | ---: | ---: |
| Member divisor 13 | 12 | 6 | 2,003 | 0 |
| Nearest half-up | 6 | 4 | 2,003 | 0 |
| Ordinary threshold 2,050 | 1,000 | 7 | 2,003 | 0 |
| Member cap 247 | 2,976 | 7 | 2,987 | 0 |
| Member wins equal positive offers | 1,200 | 12 | 2,417 | 0 |

The ten native reference packages agree with the independent oracle for all 80,002 helper and 80,040 quote inputs per package. All ten seeded faults change exactly one direct helper result. Each reachable control also changes the expected number of public quote outputs. The five helper-only faults leave all public quotes unchanged. The calibrated check therefore tests the direct helper even where the public quote would hide the regression. The combined two routes and ten cells check 3,200,840 native calls. The result qualifies public development cells and leaves the exact live evaluation, opaque fixture custody, independent review and other task variants open.

Use CPython 3.12.14 and the pinned Linux x86-64 Toolchain server from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, rustc 1.85.1, Boogie 3.5.5 and Z3 4.13.3-1. The [runner](T04-VARIANT-CALIBRATION-01/run.py) and [evidence](T04-VARIANT-CALIBRATION-01/evidence.json) retain exact variant constants, subject identities, witnesses and full-domain totals. Hash seeds 37 and 91 agree byte for byte. The result is categorical. Mermaid source was checked against the actual steps. Hosted rendering remains unverified.

```sh
fixture=research/language-design/RT-01/T04-VARIANT-CALIBRATION-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > t04-public-calibration.json
cmp "$fixture/evidence.json" t04-public-calibration.json
```
