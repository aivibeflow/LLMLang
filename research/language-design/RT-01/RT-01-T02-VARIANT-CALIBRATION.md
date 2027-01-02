# RT-01 — Public development calibration for T02 threshold discounts

The [T02 base preflight](RT-01-PRICING-PILOT-PREFLIGHT.md) established an inline threshold discount and its strict-instead-of-inclusive fault. The [public variant matrix](../../../agent-test-tasks/VARIANTS.md) also asks whether distinct changes can be exercised in two starting conditions. This experiment gives T02 ten exposed development cells. It compares the reach of a missing change across a gross-only starting body and a neighboring discount revision. The [T04 experiment](RT-01-T04-VARIANT-CALIBRATION.md) studies a separate task and a different reachability distinction.

## Design

The public ABI is `quote(unit, quantity)`. It accepts unit prices 0–2,000 cents and quantities 1–20. In the new-rule profile the editable workspace starts with a gross-only quote and introduces a discount at a nominal threshold of 1,000 cents. In the neighboring-revision profile it starts with a 100-cent discount at 1,020 cents and revises that policy. Each cell changes one of five policy dimensions before binding the amended body to the original export. The control body uses the same broad contract and omits only the selected change, retaining the profile's nominal rule. For the threshold dimension the edit increases the nominal threshold by 27 cents. For minimum payable, the floor applies only to discount-eligible quotes. For the quantity exception, quantities above 12 pay the undiscounted gross.

The evaluator builds a complete table in gross intervals for each quantity and indexes the table by the product. Candidate source instead tests input eligibility and computes and clamps the payable value inline. The evaluator checks both native arms against their independent tables at every input. A disagreement between the arms counts only after both values match their respective tables. The ordinary Toolchain checks the shared contract for the complete public rectangle and the result range 0–40,000. The contract leaves the exact price open for the experiment, so it admits the omissions. The interval oracle supplies the exact behavioral check.

```mermaid
flowchart LR
    S[Gross-only or neighboring-policy predecessor] --> B[Rebind original export to amended body]
    C[One frozen policy change per cell] --> B
    C --> O[Construct independent per-quantity gross intervals]
    S --> M[Keep the unamended nominal rule as a control]
    B --> R[Compare every native result to its table]
    M --> R
    O --> R
    R --> W[Count and hash the distinguishing inputs]
```

The diagram shows the two comparison paths. The edited Toolchain interface selects the proposed revision and a separate control export keeps the missing-change body observable. Both share the input sequence, bounded contract and compiled package.

## Observations

| Omitted change | New rule | Neighboring revision |
| --- | ---: | ---: |
| Threshold +27 cents | 103 at first witness (50, 20), 900 → 1000 | 103 at first witness (51, 20), 920 → 1020 |
| Strict threshold | 7 at first witness (50, 20), 900 → 1000 | 11 at first witness (51, 20), 920 → 1020 |
| Reduction 137 cents | 36,417 at first witness (50, 20), 900 → 863 | 36,347 at first witness (51, 20), 920 → 883 |
| Minimum payable 961 cents | 223 at first witness (50, 20), 900 → 961 | 153 at first witness (51, 20), 920 → 961 |
| Discount only through quantity 12 | 15,511 at first witness (50, 20), 900 → 1000 | 15,502 at first witness (51, 20), 920 → 1020 |

Each cell covers 40,020 admitted pairs per arm, for 800,400 native calls across the ten cells. A witness is shown as (unit price, quantity), followed by the nominal and revised outputs in cents. The reference agrees on the full domain. Every omitted rule has a separating witness, and the independent tables match both values at every witness. Comparing counts across the two profiles illustrates how a change in neighboring policy alters test sensitivity even when the same editing instruction applies. Counts describe these frozen cells and do not rank participant difficulty.

## Reproduce

Use CPython 3.12.14 and the prepared Linux x86-64 LLMLang server built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Rust 1.85.1, and the installed Boogie 3.5.5 and Z3 4.13.3-1 verifier environment. The [preregistration](T02-VARIANT-CALIBRATION-01/preregister.json) freezes the variants, profile histories and rejection conditions. The [runner](T02-VARIANT-CALIBRATION-01/check.py) exercises ordinary MCP authoring with exact prior implementation binding, reads back stored bodies, verifies and commits, imports, builds the C ABI and checks all values. The [receipt](T02-VARIANT-CALIBRATION-01/results.json) records tool identities, implementation identities, body hashes, first witnesses and a hash over the ordered distinguishing rows. The exhaustive categorical counts are shown in the table. The sequence enumerates all inputs. Hash seeds 37 and 91 reproduce identical evidence.

```sh
study=research/language-design/RT-01/T02-VARIANT-CALIBRATION-01
PYTHONHASHSEED=37 python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" \
  > /tmp/llmlang-t02-calibration.json
cmp "$study/results.json" /tmp/llmlang-t02-calibration.json
```

The [public calibration roster](RT-01-PUBLIC-CALIBRATION-ROSTER.md) distinguishes development evidence from sealed evaluation. These exposed fixtures qualify only the T02 development cells. Private custody of 10–20 variants per assignment, independent review of sealed starters and controls, and participant evaluation remain open.
