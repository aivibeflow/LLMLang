# T01 native development calibration and disjoint organizer preparation

- **Registry study** `sealed-assignment-calibration/c2,c3`
- **Experiment** `T01-NATIVE-SPLIT-CALIBRATION-01`
- **Status** T01 public development replay and organizer preflight completed for the stated cohorts
- **Outcome** Supported within scope
- **Evidence type** Native Toolchain, independent arithmetic and domain checks, and organizer commitment verification
- **Baseline** `d2f666da4f4bb7cb84c3a8be6277c52367cf7df6`
- **Updated** 2026-12-20
- **Decision status** No architecture decision requested

## Question and method

Can the maintained pricing Toolchain express and check all five public [T01 variant axes](../../../agent-test-tasks/VARIANTS.md), for both an empty function and a legacy calculation, with distinguishing negative controls on every declared input rectangle? A second question concerns assessment validity. An evaluator's confirming examples should remain outside the participant checkout and distinct from the inputs already exposed in development.

The [public T01 assignment](../../../agent-test-tasks/examples/T01-line-total.md) specifies a pure, total product on the admitted rectangle. The [earlier pricing preflight](RT-01-PRICING-PILOT-PREFLIGHT.md) checked all 40,020 public pairs and independently rejected a weakened domain claim. It established the baseline required route but did not exercise the new five-by-two starter/axis matrix. The [T02 variant study](RT-01-T02-VARIANT-CALIBRATION.md) uses alternative pricing policies, while T01 explicitly distinguishes changing the *admitted rectangle* from changing its *output relation*. The organizer answers were outside the design inputs.

The [protocol](T01-NATIVE-SPLIT-CALIBRATION-01/protocol.json), [public parameters](T01-NATIVE-SPLIT-CALIBRATION-01/development.json) and [source templates](T01-NATIVE-SPLIT-CALIBRATION-01/bodies.json) are available at `1a8ac740`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not verify the timing of `4dc27880` and its reported amendment `118bbaa2` relative to private cohort preparation. The final disjointness rule excludes all previously exposed base T01 coordinates in addition to the ten new development rectangles. The checks would be falsified by a wrong native result or admitted set, an indistinguishable control, a changed predecessor identity, or overlap between exposed and private coordinates.

The empty starter must show no version or exports and revision zero. The legacy starter is an ordinary verified package whose quote adds one cent to gross. The runner publishes it and then opens the exact snapshot and replaces the selected quote under its new contract. It reads back the canonical body, factored interval requirements, and postconditions from the imported package. The older immutable snapshot keeps its selected function identity and body. Each candidate also has a separately named test export carrying a single omission. Both export contracts are verified against their respective bodies. This allows the external oracle to reject an omission precisely even when the verifier correctly proves the changed requirement supplied to it.

```mermaid
flowchart LR
    A["Empty or pinned legacy starter"] --> B["Exact reference and omission contracts"]
    B --> C["Verify, publish, reimport and compile"]
    D["Independent admitted-set and arithmetic tables"] --> E["Compare only inputs each export admits"]
    C --> E
    E --> F["Public development observations"]
    E --> G["Restricted private result and blind commitment"]
```

The verifier checks expressions over the declared domain. The independent evaluator uses arbitrary-precision repeated addition. It checks the contract's interval before any C ABI call and counts a missing valid input separately from a wrong value. For the unit-bound and lot controls, the mutant's narrower contract is internally valid. The independent scope check identifies the omitted boundary without calling the mutant on out-of-domain inputs. The signed-return control negates the amount for a negative quantity, thereby returning the incorrect positive amount. The other controls omit the pack multiplier or maximum line saturation.

## Public development observations

Each entry reports the total reference calls, omitted admitted inputs, and wrong native values among the admitted omission calls in one replay.

| Change | Empty starter | Legacy starter |
| --- | --- | --- |
| Unit bound | 100 calls, 5 omitted, 0 wrong values | 132 calls, 6 omitted, 0 wrong values |
| Minimum lot | 180 calls, 30 omitted, 0 wrong values | 186 calls, 31 omitted, 0 wrong values |
| Signed returns | 304 calls, 0 omitted, 111 wrong values | 420 calls, 0 omitted, 164 wrong values |
| Fixed pack size | 264 calls, 0 omitted, 258 wrong values | 336 calls, 0 omitted, 329 wrong values |
| Maximum line | 432 calls, 0 omitted, 171 wrong values | 540 calls, 0 omitted, 188 wrong values |

Per replay, all 2,894 reference calls matched. The 2,822 admitted omission calls matched their own control oracle, including 1,221 differences from the required policy. The other 72 omissions were detected by the scope check before the ABI call. For example, the empty-start maximum uses a 123-cent cap. Unit price 16 and quantity 8 gives 123 cents versus the uncapped 128. For the empty-start unit-bound control, price 19 and quantity 1 is valid for the reference and absent from the narrowed mutant. Counts quantify these frozen controls, not participant difficulty.

Both public replays agreed on all exact implementation and contract identities, canonical bodies, call counts and ordered witness digests. The ten linked artifact files had different digests between replays. The receipt pins each actual loaded artifact separately. Binary reproducibility was outside this workload. A chart would duplicate the exact counts in the table.

## Organizer preparation and evidence limits

| Criterion | Accomplished | Remaining |
| --- | --- | --- |
| c2 · Calibrate each assignment on disjoint development cases and prepare 10–20 sealed variants per task outside participant workspaces. | Ten exposed T01 development cells and ten fresh organizer-only case records, with all five axes and both starters represented. The restricted audit found zero private input coordinates in both the published base rectangle and the new development grids. | Maintain the cases under a durable restricted custodian and separately review eligibility for confirmation. This covers only T01. |
| c3 · Review each starter and independently exercise reference solutions and negative controls before admitting the sealed variants. | The ordinary native reference and omission routes ran for ten public and ten private cells. The separate audit recomputed cardinalities and verified the private commitment openings locally. | Separate reviewer sign-off, participant workspace release, matched trial setup, and the remaining assignments are open. One research agent operating two evaluators is not independent reviewer approval. |

The public [organizer receipt](T01-NATIVE-SPLIT-CALIBRATION-01/private-commitments.json) contains random opaque case identifiers and a salted SHA-256 commitment per complete case record. The [sanitized audit](T01-NATIVE-SPLIT-CALIBRATION-01/organizer-audit.json) records the number of opened commitments and independently checked controls. It carries no case numbers, inputs, private witness rows, native source or salts. The receipt is an integrity commitment, with no signature or attribution claim. Without the withheld openings an external reader can verify the public data and receipt structure. They cannot independently open or reexecute the private cases until a restricted handoff is authorized.

The final organizer directory is mode `0700`, outside the Git and participant trees. Its frozen manifest has mode `0600`. The scratch package, ELF and process files were confined to the private directory during the run. The directory retains private manifests, salts and receipts only in the current executor and can disappear with it. No participant ran under this executor account, and the directory mode does not isolate different processes owned by that same account. Durable restricted custody and separate reviewer approval are still required. The earlier unpublished private dry-run cohort applied the weaker new-development-only split rule and is excluded. No participant, model, cost, or cross-language assurance result was collected.

## Reproduce the public experiment

Use CPython 3.12.14 and the prepared Linux x86-64 server built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`, with the maintained verifier and Rust linking environment. The cached server and project baseline differ only in documentation within the compared server build paths. The [runner](T01-NATIVE-SPLIT-CALIBRATION-01/check.py) saves independent outputs for seeds [37](T01-NATIVE-SPLIT-CALIBRATION-01/public-37.json) and [91](T01-NATIVE-SPLIT-CALIBRATION-01/public-91.json). The [audit](T01-NATIVE-SPLIT-CALIBRATION-01/audit.py) uses closed inclusive-interval arithmetic to recompute the counts and checks both native evidence records. Initial harness corrections read the exact contract rule resources rather than treating their typed SPG projections as source strings. The diagram was reviewed against the runner sequence. Rendered output was unverified.

```sh
study=research/language-design/RT-01/T01-NATIVE-SPLIT-CALIBRATION-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" > "$study/public-$seed.json"
done
python3 -B "$study/audit.py"
```

An authorized organizer holding the original openings can instead run the same evaluator with `--private-root` and a `TMPDIR` inside the restricted directory, then run `audit.py --private-root`. Only the sanitized receipt and aggregate audit leave organizer custody.
