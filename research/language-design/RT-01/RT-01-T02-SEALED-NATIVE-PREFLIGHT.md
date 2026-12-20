# T02 sealed native preflight and an omitted starter binding

- **Registry study** `sealed-assignment-calibration/c2,c3`
- **Experiment** `T02-SEALED-NATIVE-PREFLIGHT-01`
- **Status** Organizer preflight completed for ten T02 cases and a public binding control
- **Outcome** Supported within scope
- **Baseline** `c884fbbabf09a6c7c5369a1b102600d2fe0a5e13`
- **Updated** 2026-12-20
- **Decision status** No architecture decision requested

## Question and prerequisites

Can the ordinary Toolchain verify an exact inline [T02 discount](../../../agent-test-tasks/examples/T02-threshold-discount.md) and exercise a specific omitted business rule in each of ten prepared sealed cases? Can an independent binding check distinguish a correct body that was compiled but never selected by the public quote? This matters for agent evaluation. A correct source candidate can satisfy its own contracts while its caller still runs a previous policy.

The [T02 public development study](RT-01-T02-VARIANT-CALIBRATION.md) already checked 800,400 native calls across ten public cells with a broad result-range contract and an exact independent interval oracle. This report preserves that evidence and adds a disjoint organizer cohort. Its work follows the [public variant matrix](../../../agent-test-tasks/VARIANTS.md), without using organizer answers as design input. The [protocol](T02-SEALED-NATIVE-PREFLIGHT-01/protocol.json), [templates](T02-SEALED-NATIVE-PREFLIGHT-01/bodies.json), and [public binding control](T02-SEALED-NATIVE-PREFLIGHT-01/public-control.json) are published with the results at `ee8451e2`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not verify the reported advance registration at `f83de5d6`. It would be falsified by a reference or control mismatch, a policy change with no admitted distinguishing input, a stale export accepting the source as its own binding, or private input overlap.

## Method

The two starter conditions are a gross-only quote and a quote with a neighboring discount. The runner verifies and publishes the chosen predecessor, reopens the exact snapshot, and confirms its selected quote. It adds an intended function plus a deliberately retained omission. The positive arm replaces the binding using the predecessor's exact implementation identity. Each arm has a complete interval precondition and a total decision contract with separate conditions for quantity exception, threshold, floor, and exact amount. The native verifier checks those contracts. The runner reads back the rules and canonical bodies from the reimported exact snapshot and independently checks the selected quote identity.

To check behavior, the runner constructs ordered gross intervals per quantity. It compares every valid native result and the location of all policy differences on that rectangle. A separate auditor evaluates the decision directly with a Boolean eligibility weight over all input pairs and recomputes ordered discrepancy digests. The two methods independently distinguish domain admission, exact output, and whether the public interface selected the intended implementation.

```mermaid
flowchart LR
    A["Verify and publish exact predecessor"] --> B["Open its immutable snapshot"]
    B --> C["Verify intended policy and localized omission"]
    C --> D["Check which implementation quote selects"]
    C --> E["Compile and compare native output to independent intervals"]
    D --> F["Public binding control or restricted organizer receipt"]
    E --> F
```

The input cases all have unit-price coordinates outside the complete exposed T02 development and base rectangle. Each private case changes one policy field relative to its own prior values, in a five-dimension by two-starter design. The changed field is the threshold, threshold inclusivity, reduction amount, minimum payable amount, or quantity exception. The gross-only new-rule starter still introduces the rest of the prior policy in the intended and omission arms so the control isolates the selected edit.

## Public control and organizer observations

The additional public control uses nine inputs from the public neighboring-threshold cell. In one arm the quote selects its exact revised body. In the other arm the correctly verified revision is available through a separately named probe, while quote stays bound to the exact predecessor. Both compile, and independently checking the public export detects the omitted binding at seven of nine inputs. For example, price 255 cents and quantity 4 require 1,020 cents under the revised policy. The unchanged public quote still returns 920 cents. The correctly bound public quote matches all nine results. Each of two public replays makes 18 calls in the correct arm and 27 in the stale-binding arm. The previously archived public experiment has a separate denominator and remains unchanged.

| Criterion | Observation | Remaining scope |
| --- | --- | --- |
| c2 · Calibrate each assignment on disjoint development cases and prepare 10–20 sealed variants per task outside participant workspaces. | Preserved ten T02 public development cases and prepared ten disjoint organizer cases. Every sealed coordinate is outside the exposed base and development rectangle. | Durable restricted custody, a separate review, confirmation release, and work per remaining assignment. |
| c3 · Review each starter and independently exercise reference solutions and negative controls before admitting the sealed variants. | Ten exact reference/omission native comparisons passed before admission. Every omission had an independently checked witness, and both starter identities were checked. The distinct public control demonstrated a correct body with an incorrect active binding. | No participant workspace has been issued. Independent evaluator logic does not substitute for separate reviewer approval. |

The [organizer receipt](T02-SEALED-NATIVE-PREFLIGHT-01/private-commitments.json) contains only opaque identifiers, salted SHA-256 commitments, and aggregate coverage. The [sanitized audit](T02-SEALED-NATIVE-PREFLIGHT-01/organizer-audit.json) independently opened all ten commitments while the organizer held the originals. Each root commits to the complete case record under its own random 32-byte salt. The commitments provide integrity for retained openings. They are unsigned and the public reader cannot reconstruct or replay the private values from this report.

Private manifests, raw observations and native work were kept under a temporary organizer path outside all participant and Git trees. The directory mode is `0700` and the manifest mode is `0600`. This workspace can expire and the path is absent from the public record. No participant ran under the same account. Filesystem mode alone does not isolate two processes owned by that account. Access and durable transfer remain separate prerequisites for a confirmation study. No participant performance, cost or complete 69-assignment coverage follows from these observations.

## Reproduction

The prepared Toolchain server was built at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`. Its compared build inputs and the baseline differ in the server README only. The native Linux x86-64 runner uses the maintained verifier and Rust linking environment with CPython 3.12.14. The [runner](T02-SEALED-NATIVE-PREFLIGHT-01/check.py) emits raw public receipts for [seed 37](T02-SEALED-NATIVE-PREFLIGHT-01/public-37.json) and [seed 91](T02-SEALED-NATIVE-PREFLIGHT-01/public-91.json). The [audit](T02-SEALED-NATIVE-PREFLIGHT-01/audit.py) reconciles counts and discrepancy digests without using the interval evaluator. Each run pins its loaded artifact. The first harness attempt stopped on a missing resource-reader import, corrected before collecting the two receipts. Diagram source was inspected against the sequence. Hosted rendering was unverified.

```sh
study=research/language-design/RT-01/T02-SEALED-NATIVE-PREFLIGHT-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" > "$study/public-$seed.json"
done
python3 -B "$study/audit.py"
```

A custodian holding the private manifest and salts can replay the same native evaluator and independent audit with `--private-root`, using that restricted directory as `TMPDIR` and confining diagnostics to it. The public evidence includes aggregate results and commitments only. A chart would add little to the categorical scopes and the small exact public counts.
