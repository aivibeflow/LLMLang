# RT-01 — Public development calibration for the T03 helper starters

- **Registry study** `sealed-assignment-calibration`, criteria c2 and c3 remain open.
- **Status:** Executed for ten public development cells.
- **Experiment** T03-DEVELOPMENT-STARTER-01.
- **Baseline** `6c97c836349369c51a6630618b54a42a5ad1ba09`.
- **Evidence** Pinned production ancestor receipts and a compiled public C development fixture.
- **Decision status** No architecture decision requested.

## Question and hypotheses

[T03](../../../agent-test-tasks/examples/T03-extract-the-pricing-rule.md) asks
for a private rebate helper called from the public quote with the
previously calculated gross. The [published variant roster](../../../agent-test-tasks/VARIANTS.md)
names five change dimensions and two starting conditions. This study
asks which public changes require direct helper coverage, and whether
an exact caller observation discriminates equal-result omissions.
The expanded gross-domain rule should be distinguishable only by direct
helper calls. If an inline result or stale label preserves both the
value and the expected event, the structural check fails its purpose.

## Prior art and alternatives

The [archived ordinary preflight](RT-01-PRICING-PILOT-PREFLIGHT.md) binds
the gross-only T01 implementation and the prior T03 caller, helper and
required-contract identities. The replay checks these pins, the recorded
results and the archived unit-price substitution witness against their
immutable inputs. The public [preregistration](T03-DEVELOPMENT-STARTER-01/protocol.json)
freezes the axes, falsifiers and limits. The [T02 variant study](RT-01-T02-VARIANT-CALIBRATION.md)
checks a distinct inline policy and supplies no private helper event.
A quote-only comparison has lower observation cost and omits helper-only
domain changes. Exact caller evidence adds a separate cost of observing
and joining call identity and arguments.

## Formal model and assumptions

Gross is the product of a unit price in 0–2,000 cents and a quantity
in 1–20. The independent reference fills each declared inclusive gross
interval with the applicable rebate, then indexes the interval table
with the product. The result is gross minus that rebate. Direct checks
evaluate the helper over its declared domain, including quantities
when the revision requires one.

The C fixture models distinct initial quotes, one returning gross and
one calling the nominal rebate. Both development cells converge on the
same resulting quote per axis. The omission control retains the nominal
helper, which is newly extracted in one starting condition and reused
unchanged in the other. A local instrumented helper records invocation
count, gross, any required quantity, and a fixture label representing
the required contract. The labels identify C fixture arms. The archived
production receipts carry the actual SPG identities.

```mermaid
flowchart LR
    A["Pinned T01 gross-only quote"] --> R["Extract revised helper"]
    B["Pinned T03 nominal helper"] --> S["Replace with revised helper"]
    R --> Q["Exercise all public quote pairs"]
    S --> Q
    R --> H["Exercise direct helper domain"]
    S --> H
    I["Independent interval tables"] --> H
    I --> Q
    Q --> E["Check observed dispatch and operands separately"]
```

The upper branch measures behavior visible through the quote, together
with the instrumented call. The direct branch includes otherwise
unreachable helper inputs. No new Toolchain migration was performed.

## Results

For each starter and each axis the runner checks all 40,020 public
input pairs for the reference, the missing change and four call
controls. For the direct helper table, quantity is held at one when
quantity does not enter the rule, and ranges from 1 to 20 for the
quantity-dependent revision. Direct rows are shared between the two
starters. Every reference value and expected call event matched.

| Omitted change | Direct helper inputs | Direct differences | Public quote differences per starter |
| --- | ---: | ---: | ---: |
| Extend gross through 45,000 | 45,001 | 5,000 | 0 |
| Restrict eligibility to 1,000–2,200 | 40,001 | 37,800 | 32,290 |
| Cap rebate at 75 | 40,001 | 39,001 | 36,417 |
| Add second threshold at 2,500 | 40,001 | 37,501 | 31,517 |
| Raise rebate when quantity reaches 5 | 800,020 | 624,016 | 30,497 |

Public gross never exceeds 40,000. The first omitted direct input is
40,001, where the previous helper has no admitted result and the
revised helper returns 100. Using only public quotes would miss all
5,000 newly admitted gross values. Both value-preserving controls
— keeping the result inline and using the stale required-contract
label — differ from the expected call trace on all 40,020 pairs per
cell. Passing unit price instead of gross changes the operand in
38,000 pairs per cell. In the quantity-dependent cell, fixing quantity
to one similarly changes the observed operand in 38,019 pairs and the
public result in 30,497. Zero gross and equality at small quantities
illustrate why call observations and result differences have different
denominators.

| Criterion | Evidence | Remaining work |
| --- | --- | --- |
| c2 · Calibrate assignments and prepare sealed variants | Ten exposed development cells. All five omissions distinguish a declared direct helper input. Four also distinguish a public quote. | Maintain a disjoint sealed set of 10–20 cases per task with protected custody. These cases stay public. |
| c3 · Independently review starters and reference plus negative controls | Verified immutable public ancestor identities and source-confirmed argument witness. Exercised both modeled starter profiles, all exact reference rows and the seeded controls. | Qualify the amended starters and exact updated call and contract in the ordinary Toolchain, then independently inspect the sealed starters. |

## Reproduction and limits

The [runner](T03-DEVELOPMENT-STARTER-01/check.py) builds the
[fixture](T03-DEVELOPMENT-STARTER-01/fixture.c) on Linux x86-64 using
GCC 14.2.0 at `-O2` and CPython 3.12.14. It pins five archival input
blobs, the compiler/linker digests and the 15,128-byte linked fixture.
The [receipt](T03-DEVELOPMENT-STARTER-01/evidence.json) preserves input
identities, per-cell counts, ordered discrepancy digests, first and
last witnesses. Both hash seeds reproduced it byte for byte. The
separate [cardinality audit](T03-DEVELOPMENT-STARTER-01/audit.py)
recomputes the main counts using closed inclusive interval arithmetic
and divides the gross endpoints by each quantity. The categorical
table gives the complete axis-level comparison without sizing bars.
No elapsed-time, model, participant, sealed or private data enters
the evidence.

```sh
study=research/language-design/RT-01/T03-DEVELOPMENT-STARTER-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
python3 -B "$study/audit.py"
```

## Decision boundary and traceability

The fixture contributes to [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption)
and the [sealed assignment registry entry](../../research-management/registry/stage-7.json).
It supplies a discriminator for future independently checked starter changes. A future maintained route would be convincing if it
verified the complete updated helper contract, preserved the exact
call, and distinguished the same controls after ordinary publication
and rebuilding. The prior production result remains valid for the
archived nominal task. Hosted rendering and separate human review
remain pending.
