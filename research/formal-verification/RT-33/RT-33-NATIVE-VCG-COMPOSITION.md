# RT-33 — Exact emitted scalar guards composed with the checked path model

**Status:** Scoped kernel and artifact correspondence result for [VCG-09](../../../PLAN.md#27-native-verification-ir-and-certified-vcg).

The [local path model](RT-33-NATIVE-VCG-PATHS.md) proves complete path selection for a finite scalar fragment. The [restricted SPG study](RT-33-NATIVE-VIR-SPG.md) records three exact stored scalar programs and their generated model terms. The [direct adapter study](RT-33-NATIVE-VCG-DIRECT-SMT.md) retains the exact path feasibility queries generated for those subjects. This follow-up checks that the exported guard artifacts, paired with their result terms, agree with the checked model's entire sequence of applicable tagged observations. Agreement on successful sampled returns alone could miss a discarded overflow branch.

For each subject the checker rederives the emitted path description and requires each guard to agree with its frozen path-feasibility query, exact subject identity and inclusive I64 domain. The [independent SMT parser](NATIVE-VCG-INDEPENDENT-01/check.py) reconstructs the formula from its exact transport bytes and checks equality with the recorded typed guard. The checker renders the linked guard and result terms in Lean. Three kernel theorems then compare the selected result list with the result projection of the independently checked higher-level program. The signature in the theorem quantifies over every modeled input integer and initial local cell. The archived SMT scope is the full signed interval. The Lean equality is stronger and also covers mathematical states outside that interval for these explicit models.

```mermaid
flowchart LR
    S["Pinned restricted VIR and stored subject identity"] --> G["Exact exported guard and associated tagged result"]
    W["Exact SMT-LIB feasibility queries"] --> D["Independently decode guard and check subject/domain"]
    G --> D
    S --> M["Assemble the same named Lean program"]
    D --> J["Check the full projected result list for every modeled input"]
    M --> P["Apply kernel-checked path completeness"]
    P --> J
```

The join compares a list, including its order and length, so preserving a successful value does not excuse either dropping an error or duplicating an applicable path. The comparison projects away the candidate-local cell from the exported result. The earlier path-model theorem keeps that cell in its own observation.

| Exact subject | Linked exported guards | Kernel result |
| --- | ---: | --- |
| Guarded negative-return body | 3 | Result list equals the generated model's projected result list for every modeled initial state. |
| Checked increment body | 2 | Same equality, including the overflow path. |
| Saturating increment body | 3 | Same equality, including the plain return at maximum I64. |

The [negative theorem](NATIVE-VCG-COMPOSITION-01/evidence.json) proves that dropping the emitted overflow path of checked increment destroys equality at maximum I64 for any initial local cell. All four checked statements report only `propext` and `Quot.sound`. This composes local path completeness with the validated artifacts for three exact SPG subjects. It does not infer adequacy from solver agreement. The proof concerns the assembled model and decoded guards, not compilation to the shipped ABI. The Python SPG projection and term renderer still need production correspondence, and callee contracts, frames, termination and general obligation/source binding remain open.

For LLMLang, this comparison gives a concrete per-artifact link from checked model generation to exact consumed guard formulas. Using a solver-only/refutation-only route could miss the deliberately dropped path, because a conjunction checked on an incomplete family covers fewer executions. A richer canonical VIR that retains structural return, effect and error identity would need separate checks on each new node family. No required compiler gate or default backend is changed.

## Reproduction

Use Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9` and CPython 3.12.14. The [runner](NATIVE-VCG-COMPOSITION-01/check.py) verifies all upstream local source and evidence bytes at pin `3ddc4a049178ab61dd83bb6ddde51e868a0be805`; it retains the generated proof, exact guard identities, decoded typed predicates and axiom reports in the [receipt](NATIVE-VCG-COMPOSITION-01/evidence.json).

```sh
fixture=research/formal-verification/RT-33/NATIVE-VCG-COMPOSITION-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED="$seed" python3 -B "$fixture/check.py" "$LEAN" > "$out/evidence-$seed.json" || exit
    cmp "$fixture/evidence.json" "$out/evidence-$seed.json" || exit
done
```

Both hash seeds produce the same receipt. The diagram was checked against the statement and artifact bindings. Hosted rendering and independent human review remain pending.
