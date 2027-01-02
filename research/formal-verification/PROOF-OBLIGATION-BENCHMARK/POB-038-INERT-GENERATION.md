# POB-038 — The inert generation guard and its returned value

**Registry study ID:** `contract-corpus-routing`, c3

**Research item:** POB-038 / `POB-038-INERT-GENERATION`

**Status:** Completed for the exact finite generation predicate and its ordinary scalar projection. The broader criterion remains open.

**Baseline:** `5ea41b84eb935eda46ec55804948314c5e7487cc`

**Evidence type:** Ordinary Toolchain and Boogie, independently decoded finite proof projections, and direct native C ABI observations.

**Decision status:** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Problem and hypotheses

[POB-038](cases/POB-038.json) asks when a live slot belongs to the exact generation that issued a handle. The benchmark's O1 checks admission. O2 checks the returned value when admitted and the absence result otherwise. The [registered scope](POB-038-INERT-GENERATION/protocol.json) uses inert signed integers for all inputs. The issued generation and current generation range from 0 to 2, and liveness and generation-check switches are Boolean coordinates encoded as integers. The slot's value is its current generation. The result −1 denotes absence.

The reference separately tests liveness and generation equality. The exact pair alternative compares the injective coordinate `3 × live + issued` with `3 + current`. The pair mapping is one-to-one over the admitted phase and generation domains. The liveness-only mutation has no generation test. A second control uses the exact correct guard and returns 0 for every admitted live handle. This isolates the value check from the admission predicate. All four variants receive only numeric values and return only numeric observations.

## Prior art and alternatives

The [RT-04 typed incarnation model](../../language-design/RT-04/RT-04-TYPED-STATE-INCARNATION-2026-11-25.md) shows with a checked Lean model that a phase type and an exact incarnation comparison give different consequences. Its detached finite inventory also studies wrapping counters. The present fixture fixes the original POB no-wrap roster and directly measures ordinary emitted proof roles and native return values. It adds a separate value-only fault to distinguish the value obligation from phase admission.

The maintained local-task implementation records [a dispatch and wait generation](../../../draft/src/server/native_local_tasks.rs#L63) for a scheduler interval. This fixture exercises a different inert candidate predicate. It makes no runtime handle, changes no resource ownership policy, and uses no dereference, resource or authority-bearing object. A production type or task API lifetime guarantee would require a separate ordinary route with exact allocation, retirement and acquisition identities.

## Method and assumptions

The ordinary Toolchain verifies the full O1/O2 provided and public claims for the reference and pair variants and publishes them. The liveness-only body has its own truthful phase claim. The value-only body has its own truthful O1-only claim. Those two limited subjects share one ordinary positive publication with the full subjects, allowing native observations for all four. Their separately authored full claims use the same source bodies and distinct Contract identities. Each normal strong commit is attempted and must refuse.

```mermaid
flowchart LR
    I["Check switch, issued/current generations and liveness"] --> C["Ordinary authoring of exact provided and public claims"]
    C --> A["Gate: correct admission and outcome"]
    C --> P["Explicit limited phase or admission claim"]
    A --> V["Proof accepts correct variants and refuses both full controls"]
    P --> N["Ordinary positive publication yields four inert C exports"]
    V --> W["Compare exact Boogie procedures and stored attempt identities"]
    N --> O["Compare all 144 returns with detached coordinate oracle"]
    W --> O
```

The proof reader verifies exact stored function, selected binding, signature, and provided and public rules. It captures the actual Boogie procedures and separately checks guarded admission and both returned-value paths. The detached audit decodes the bounded emitted arithmetic fragment using the existing [restricted evaluator](POB015-DEFINED-DIVISION-01/check.py), validates saved obligation hashes and compares exact source counterexamples with an independent coordinate-based predicate. The compiled native artifact uses the existing O3 C ABI and the output sentinel. No C test has an address or external effect.

**Fixture:** [Canonical JSON bodies](POB-038-INERT-GENERATION/bodies.json), [ordinary replay](POB-038-INERT-GENERATION/check.py), [independent audit](POB-038-INERT-GENERATION/audit.py), and [submitted Boogie wire](POB-038-INERT-GENERATION/wire/).

**Tool versions:** CPython 3.12.14, cached maintained Toolchain, Rust 1.85.1, Boogie 3.5.5 and Z3 4.13.3 on Linux x86-64. The receipts bind their exact executable digests and relevant source inputs.

**Expected output:** Exit zero after three ordinary proof profiles and a normal positive C build. The audit compares 108 original benchmark rows and 144 ordinary native values, including separately labeled outside-assumption probes.

## Criteria and observations

| Scoped check | Falsifier | Observed result and independent check | Remaining scope |
| --- | --- | --- | --- |
| Compare correct reference and packed pair | Wrong admitted value, false pair collision, missing proof role or unequal complete native outcomes. | Both full contracts give verified body and public roles and publish normally. Each has three live matching returns and fifteen absences among the eighteen admitted inputs. On all 36 raw coordinate inputs per body, their decoded Boogie results and native responses match the independent alternative. | Other generation ranges and actual lifetime states are outside this fixture. |
| Distinguish phase-only from exact admission | Full claim accepts when a live coordinate differs, or limited success is mistaken for exact admission. | The liveness-only body has six incorrect in-domain admissions and values. Full ordinary verification reports a source-confirmed input: generation checking enabled, issued generation 0, current generation 1, live. Actual result 1 differs from required absence. Its exact full body fails and equal-declaration refinement verifies. The normal commit refuses. Its explicitly separate phase-only claim verifies and publishes. | No wraps, checks against externally allocated handles or concurrent use. |
| Distinguish O1 from O2 | A correct admission result is enough for publication under a wrong value claim. | The value-only control meets O1 in all eighteen admitted inputs and supplies two incorrect values. Toolchain reports a matching live generation 1 returning zero under the full claim. The stronger ordinary commit refuses; the separate O1-only subject verifies and publishes. | No general reusable proof for other functions or ABIs. |

The [first raw receipt](POB-038-INERT-GENERATION/evidence-37.json), [second raw receipt](POB-038-INERT-GENERATION/evidence-91.json) and [independent audit ledger](POB-038-INERT-GENERATION/audit.json) report exact per-input values and built artifact identity. The C observations total 144 from one 3,550,608-byte artifact. Across the four native bodies, 72 returns are in the declared profile and 72 are outside because the check switch is disabled. The outside observations do not affect the count of admitted failures. The proof claims concern only the enabled profile. The table and flow diagram convey the categorical results and finite counts without a performance plot.

## Limitations and decision boundary

The tested alternative pair representation is valid for the explicitly finite coordinates. The detached RT-04 wrapping-generation analyses retain their own scope. To make a real lifetime claim, the maintained path would have to link the generation of a legitimately issued handle to the actual current resource and check it in the same scope as use. The ordinary fixture exhibits no runtime allocation, release, concurrent lookup or resource access. The C build is marked unchecked after an otherwise verified package publication. Native finite observations, ordinary solver results and checked production resource policy remain distinct.

## Reproduction and traceability

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-038-INERT-GENERATION
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$RUSTC" "$BOOGIE" "$Z3" "$out/wire-$seed" > "$out/$seed.json" || exit 1
  cmp "$study/evidence-$seed.json" "$out/$seed.json" || exit 1
  python3 -B "$study/audit.py" "$PWD" "$out/$seed.json" "$out/wire-$seed" > "$out/audit-$seed.json" || exit 1
  cmp "$study/audit.json" "$out/audit-$seed.json" || exit 1
done
```

Both seeds reproduce the exact raw and audited evidence. The diagram was checked against the actual proof and native request order. Hosted Mermaid rendering remains untested. The experiment adds partial evidence to the [stage 1 registry](../../research-management/registry/stage-1.json) and [PLAN verification gate](../../../PLAN.md#review-and-verification-gates). The broader generated-route criterion remains open, and no production verifier or runtime rule changes.
