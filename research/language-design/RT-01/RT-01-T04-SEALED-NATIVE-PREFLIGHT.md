# T04 sealed native preflight for masked discount omissions

- **Registry study** `sealed-assignment-calibration/c2,c3`
- **Experiment** `T04-SEALED-NATIVE-PREFLIGHT-01`
- **Status** Organizer-side native preflight completed for ten T04 cases
- **Outcome** Supported within scope
- **Evidence type** Ordinary Toolchain verification, publication and linked native calls with independent policy and binding checks
- **Baseline** `ee8451e2919dfa917ed6f3fb5e605456544cc9e3`
- **Updated** 2026-12-20
- **Decision status** No architecture decision requested

## Question and qualification

Does the normal Toolchain admit exact T04 helper contracts for both a correct private tagged policy and a localized omitted change, and can independent native checks expose the omission when ordinary quotes or amount-only observations mask it?

The [T04 base exercise](../../../agent-test-tasks/examples/T04-capped-member-discount.md) requires a capped quotient and one larger rebate. The [public T04 native qualification](RT-01-T04-NATIVE-QUALIFICATION.md) showed why the exact helper contract matters, including a cap error invisible through public quotes. The [published five-by-two variant calibration](RT-01-T04-VARIANT-CALIBRATION.md) further uses a tagged amount to distinguish which offer wins a tie. Its ten public development cells account for 3,200,840 native calls and remain unchanged. This preflight uses the same observable variant convention, an exact bounded helper contract, and private coordinates outside the entire public T04 quote and direct-helper input rectangles. The original base assignment only returns an amount.

The [protocol](T04-SEALED-NATIVE-PREFLIGHT-01/protocol.json) and [body templates](T04-SEALED-NATIVE-PREFLIGHT-01/bodies.json) were preregistered at `d6eb4585`. A wrong native result, missing required difference, inconsistent quote reachability, changed binding, amount change in a tie-only omission, overlapping public coordinates, or failure to verify the exact helper window would falsify its stated scope.

## Maintained native route

The runner ordinarily publishes an exact T03-shaped starter with a scalar private ordinary discount and a two-argument quote. It reopens the immutable snapshot. It publishes a new quote with a Boolean membership argument and a pinned private tagged helper. A distinct omission helper computes the same amended policy except at one independently frozen witness where it keeps the previous result. The runner also exports one test probe per helper; the real helpers remain private.

The five policy edits change the divisor, rounding rule, ordinary threshold, member cap, or priority of the winning offer when the amount ties. Each edit is tested once with a witness reachable through the quote and once with a helper-only witness. The packed result is four times the amount plus the tag. A tag of 0 means no discount, 1 means the ordinary offer, and 2 means the member offer. The quote applies the discount once and preserves the selected tag in its packed net result. Two equal amounts can therefore be inspected without collapsing their winners.

```mermaid
flowchart LR
    A["Publish and reopen T03-shaped starter"] --> B["Verify exact tagged reference and omission contracts"]
    B --> C["Read selected quote and exact private-helper edges"]
    B --> D["Execute quote and direct-helper probes over their full windows"]
    E["Independent offer-eligibility intervals"] --> D
    C --> F["Separate native scope, winning tag and reachability"]
    D --> F
```

For each membership flag the helper contract gives the exact packed result on every admitted interval. The oracle constructs offer eligibility from interval boundaries and selects the maximum eligible amount and exact tie tag. This differs from the native helper's actual division and branch code. The ordinary verifier checks each helper against its own exact contract, including the localized omission against the explicitly different contract. The quote contract preserves its input domain. Full quote outputs are compared independently over the complete finite grid. A second audit reconstructs the expected discrepancy from quotient and direct offer arithmetic and independently recomputes quote reachability. The SPG and verifier reports agree on the exact caller, helper and required contract, and the published source confirms that each call passes computed gross and the original member flag.

## Observations

| Observation | Result |
| --- | ---: |
| Native reference/omission cells with exact helper contracts | 10 of 10 |
| Exact candidate quote and probe edges | 40 of 40 |
| Native calls across both arms | 1,500 helper, 320 quote |
| Omitted outcomes visible through the quote | 5 of 10 |
| Omitted outcomes visible only through a direct helper probe | 5 of 10 |
| Winner changes masked by equal amounts | 2 of 10 |
| Organizer case commitments opened and checked | 10 of 10 |

Every reference and omission matched its independent expected outputs. Each omission differed from the reference at exactly one direct helper input. Each reachable case differed at exactly one quote coordinate, and none of the five helper-only cases changed an admitted quote. Both tie-rule cases keep the amount and change the tag, so an amount-only observation would miss both. This checks a real omitted discount decision under two different observation boundaries. It does not claim that the ordinary verifier rejects an omission whose *own* different exact specification is satisfied. The report counts are categorical and do not need a chart.

| Criterion | Bounded result | Remaining |
| --- | --- | --- |
| c2 · Calibrate each assignment on disjoint development cases and prepare 10–20 sealed variants per task outside participant workspaces. | Ten public calibration cells retained and ten disjoint organizer cases prepared and committed opaquely. | Durable restricted custody, independent review prior to release, and remaining assignments. |
| c3 · Review each starter and independently exercise reference solutions and negative controls before admitting the sealed variants. | Each exact starter, native helper, omission, quote and call binding was preflighted. A separate audit independently confirmed reachability and masked tie behavior. | No independent reviewer sign-off or participant workspace issuance. |

## Custody and reproducibility

The [public receipt](T04-SEALED-NATIVE-PREFLIGHT-01/private-commitments.json) includes opaque IDs and salted SHA-256 commitments only. The [organizer audit](T04-SEALED-NATIVE-PREFLIGHT-01/organizer-audit.json) reports aggregate counts without case values. Private records, salts, native scratch, and diagnostics stayed in a temporary organizer directory with mode `0700` outside Git and participant workspaces. Its frozen manifest had mode `0600`. No participant ran under that account. This is executor-local custody, which can expire with the environment. The receipt enables integrity checks with the retained openings and carries no signature or durable archive claim.

The [native replay](T04-SEALED-NATIVE-PREFLIGHT-01/check.py) used the Linux x86-64 server built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`, the maintained verifier and native compiler environment, and CPython 3.12.14. Compared server and library build files match the baseline except for the server README. The [public audit](T04-SEALED-NATIVE-PREFLIGHT-01/audit.py) recomputes the prior public coverage without rerunning it.

```sh
study=research/language-design/RT-01/T04-SEALED-NATIVE-PREFLIGHT-01
python3 -B "$study/audit.py"
```

An authorized custodian retaining the openings can invoke the runner and audit with `--private-root` and keep `TMPDIR` and diagnostics inside the restricted directory. Public readers can verify the receipt structure and existing public evidence. The diagram source was inspected against the executed route. Hosted rendering was unverified. This preflight reports no participant performance, trial costs, or task-wide conclusion.
