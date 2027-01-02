# RT-33 source attribution for generated scalar obligations

[VCG-03](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) asks for local verification-condition generation with soundness and complete enumeration. The [predicate-transformer comparison](RT-33-NATIVE-VCG-TRANSFORMERS.md) checks weakest preconditions, strongest postconditions and a guard-preserving single-assignment join. The [first-order generator](RT-33-NATIVE-VCG-SYMBOLIC-PATHS.md) proves exact path selection and admission for every program in its local grammar, and emits typed JSON. This study checks the remaining attribution boundary for the three stored scalar functions admitted by the [versioned VIR profile](RT-33-VIR-SUBJECT-BINDING.md).

## Method

The runner takes the exact emitted path artifacts and rederives their guard and terminal roles from the pinned typed SPG projection. It checks the source digest and the implementation, interface and provided-contract identities. Each attribution carries a half-open byte interval in the ASCII source plus the exact selected text. The comparison origin covers the operator and literal in the proved scalar profile. The arithmetic origin covers the complete checked addition expression. Two typed outcomes from one checked addition share its expression site and remain separately tagged as successful return or overflow. A direct return carries its own expression site.

```mermaid
flowchart LR
  Stored["Pinned source, typed VIR and identity"] --> Derive["Derive expected guard and exit origins"]
  Stored --> Emit["Earlier checked symbolic generation"]
  Emit --> Artifact["Exact typed paths in their emitted order"]
  Derive --> Compare["Check path family, subject and source offsets"]
  Artifact --> Compare
  Compare --> Mutate["Challenge missing path, wrong role, wrong interval and swapped subject"]
```

Precomputed execution samples establish a separate finite comparison of the same model. The present checks compare each complete path, including its guard polarity, terminal tag and final-cell term. Preserving a finite set of return values would allow a certificate or diagnostic to refer to the wrong expression site. Exact attribution supports stale and wrong-subject refusal before admission of a pending proof.

## Results

The checker identifies eight emitted paths across the three exact subjects. The negative-guard body contributes three. The saturating body contributes three. The checked-increment body contributes two. Their order, first-order terms and return/error tags match the independently rederived typed projection. The exact archived division yields a refusal with zero paths.

| Mutation | Refused boundary |
| --- | --- |
| Remove the overflow path | The emitted family no longer contains all local outcomes. |
| Move a guard interval while retaining its expression | The byte interval no longer belongs to the source predicate. |
| Relabel an overflow site as a successful return | The terminal source role differs even with an unchanged guard and expression. |
| Substitute a different stored implementation and interface identity | The claimed subject differs from the authority for the path family. |

Together with the checked path model and transformer comparisons, this completes the initial local VCG-03 research profile. The complete grammar theorem covers assignments, assumptions, assertions, branches and error outcomes. The checked source attribution applies to the three exact stored scalar bodies. General attribution for the remaining production SPG forms, modular effects and deployment remain subsequent obligations under VCG-04, VCG-09 and VCG-10.

## Reproduction

Use Python 3.12.14 and the Git history containing LLMLang revision `9c52e00cfcb85239e0088af1a00fcd66e69cfcc7`. The [runner](VCG-SOURCE-ATTRIBUTION-01/check.py) checks the exact earlier artifact, model and admission receipts and reproduces the [machine-readable attribution ledger](VCG-SOURCE-ATTRIBUTION-01/evidence.json). Hash seeds 37 and 91 give an identical receipt. The diagram was checked against the two verification routes. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/VCG-SOURCE-ATTRIBUTION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/attribution-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/attribution-$seed.json" || exit 1
done
```
