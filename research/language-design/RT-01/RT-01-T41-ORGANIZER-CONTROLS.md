# RT-01 T41 — Replay the ten public organizer controls

The [T41 assignment](../../../agent-test-tasks/examples/T41-checked-array-sum.md) requires ordered accumulation, first-failure reporting and read confinement. The [public organizer key](../../../agent-test-tasks/secret.md#t41-checked-array-sum) names ten controls covering data outcomes, observable effects and proof scope. This replay qualifies those specific controls for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption). The rows are existing public development cases. Exposure to them disqualifies their use as sealed confirmation inputs.

## Method

The runner identifies each source row by its pinned Markdown bytes at `7d1f4d9aef309ad024b6d259a812656f58fc8392`. A separate arbitrary-precision prefix calculation establishes the expected tag, payload and read indices. The checker uses the [archived exact reference ELF](RT-01-T41-NATIVE-READ-ORDER.md) and observes the three real scalar projections on its own child. The caller puts the selected subrange between readable backing values and marks the entire backing page read-only. The count-zero view points into the inaccessible following page.

```mermaid
flowchart LR
    K["Exact public control row"] --> P["Derive prefix result and permitted reads"]
    P --> N["Compare the loaded reference and seeded fault"]
    K --> B["Check admitted input and exact implementation binding"]
    N --> D["Record outcome, frame or binding disposition"]
    B --> D
```

The figure distinguishes result and trace checks from scope and binding checks. In the extra-read control, a single instruction in a scratch copy of the index export reads a later element within the provided array while leaving the eventual result untouched. The observer records that extra load. The altered instruction only tests the trace rule on this fixture.

## Results

| Public control | Checked observation |
| --- | --- |
| T41.01 | All three projections return the empty-view fields without reading the inaccessible region. |
| T41.02–T41.06 | Both signed extremes, recoverable final totals and reassociation-sensitive prefixes return the expected tag and payload. The loaded read sequence ends at the correct failure or visit count in every projection. |
| T41.07 | The selected subrange reads backing positions 1, 2 and 3. Both readable neighbors stay outside the monitored input frame. |
| T41.08 | The seeded extra-read projection returns the correct index but reads 0, 2 and 1, while the permitted sequence is 0 and 1. The trace check rejects it. |
| T41.09 | The exact reference accepts the valid I64 view with a lower-bound failure and returns the specified overflow. A claim restricted to representable prefixes would exclude this admitted case. |
| T41.10 | The separately published wrapping implementation has a different exact binding. Its native result is `Sum(L)` for an input requiring `Overflow(1)`. Equality of the prior binding is refused by the audit. |

The receipt covers 24 reference projection calls, the extra-read control and the native wrapping check. The scope challenge demonstrates an admitted input outside the narrowed premise. Checking the wrapping implementation's identity is an independent evidence check, with no claim of a production proof-cache verdict. These controls measure the reference and evaluator observations. They supply no participant success, cost, difficulty or uncertainty estimate.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use CPython 3.12.14, GCC 14.2.0, GNU objdump 2.44, Rust 1.85.1 and the pinned Linux x86-64 Toolchain server at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The [runner](T41-ORGANIZER-CONTROLS-01/check.py), [observer](T41-ORGANIZER-CONTROLS-01/observer.c) and [receipt](T41-ORGANIZER-CONTROLS-01/evidence.json) retain exact key-row identities, tool and source hashes, and observed results. Hash seeds 37 and 91 reproduce byte-identical receipts. The diagram was inspected against the runs. Hosted rendering was not exercised.

```sh
study=research/language-design/RT-01/T41-ORGANIZER-CONTROLS-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" "$RUSTC" \
  "$(command -v objdump)" "$(command -v cc)" > "$out"
cmp "$study/evidence.json" "$out"
```
