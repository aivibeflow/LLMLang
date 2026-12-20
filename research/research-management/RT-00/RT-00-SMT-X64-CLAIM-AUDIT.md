# RT-00 independent claim audit for recent SMT and X64 studies

[PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules) calls for checking whether evidence actually supports each material claim. This follow-up to the [recent verification audit](RT-00-RECENT-VERIFICATION-CLAIMS.md) checks seven reports at LLMLang commit `45f641a812ce43edf711d76011b36383cc81135a`. It reconstructs selected results directly from named artifacts, checks an output-boundary detail, and resolves an apparent discrepancy between two hashes reported for the stock PC99 C input. Re-running each original experiment would test reproducibility. A separate comparison can catch a reporting mismatch when individually reproducible artifacts use different conventions.

```mermaid
flowchart LR
  Archived["Pinned receipts and raw outputs"] --> Scope["Recover SMT scopes and replay selected observations"]
  Archived --> Jobs["Check official job-status denominators"]
  Stock["Regenerate one stock PC99 C input"] --> Normalize["Apply each study's line-marker convention"]
  Archived --> Normalize
  Scope --> Report["Record supported claims and limits"]
  Jobs --> Report
  Normalize --> Report
```

The two computational paths consume archives and one new preprocessing run. The runner verifies their nine Git blob identities independently. It shares the X64 source-and-tool preparation helper with the build study. It uses independent code for the scope, witness and normalization comparisons.

| Study and evidence class | Checked result | Falsifier or remaining boundary |
| --- | --- | --- |
| [Incremental scalar SMT](../../formal-verification/RT-33/RT-33-NATIVE-VCG-INCREMENTAL.md), bounded solver experiment | The exact persistent stream contains two resets, six nested checks and one shallower repeated check. An independent assertion-stack walk finds six distinct ordered contexts. Fresh and persistent output agree for seven checks per engine, including twelve value replies across both routes. | An unmatched pop, a reset with live assertions or a different active predicate would invalidate the comparison. This scope audit reuses archived solver outputs. |
| [Extensional array frames](../../formal-verification/RT-33/RT-33-SMT-ARRAY-FRAME.md) and [finite models](../../formal-verification/RT-33/RT-33-SMT-ARRAY-MODELS.md), bounded solver and model observations | The witness audit uses finite map updates to replay all six models against their original query identities. The literal `sat` appears after the parse error in Z3's two wrong-sort controls. Both processes have nonzero exits. | A last-line-only adapter would incorrectly reuse `sat` as a verdict. Model replay is limited to the archived interpretations and the named frame, order and transient-update predicates. |
| [Arithmetic array frames](../../formal-verification/RT-33/RT-33-SMT-ARRAY-INTERVALS.md), bounded solver experiment beside checked model proofs | Independently recomputes all eight SAT projections using integer inequalities and a single changed cell in a zero array. Both missing-index witnesses write at a different address from the specified destination. Both inclusive-endpoint witnesses select the source upper endpoint. The joined formula has two archived UNSAT answers. | Moving an address or endpoint can restore preservation. Archived UNSAT statuses are distinct from a newly replayed proof. |
| [Official X64 CI metadata](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-UPSTREAM-CI.md), source and status observation | Three jobs per domain setting report a successful `Proofs` step at the same l4v commit. | Changes to individual job manifests or session flags cannot be assessed from the status records. Zero local sessions ran. |
| [PC99 kernel build](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-BUILD-SCOPE.md) and [CSpec preprocessing](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-CSPEC-INPUT.md), executable artifact checks | A fresh stock CMake/Ninja preprocessor execution reproduces **both** published normalized C hashes by applying their respective path substitutions. The one-domain CSpec fixture still differs by 16 bytes from the corresponding default fixture. | A program byte change or a path prefix outside line markers would invalidate the bridge. There is no boot, runtime or refinement evidence from this bridge. |

The stock build study substitutes its common scratch root with `<BUILD_ROOT>`, retaining the source and build child directory names. The CSpec study replaces the complete source and build prefixes separately with `<SOURCE>` and `<BUILD>`. The resulting sizes for the same regenerated stock C input are 829,768 bytes and 800,158 bytes, respectively. Raw hash comparison across different transformations gives unequal values. An artifact exchange that binds a normalized digest therefore needs to include the normalization rule as part of its identity. Neither the proof trust policy nor the checklist status changes here.

## Reproduction

Prepare `$out/source.tar.gz`, `$out/tree.json` and `$TOOLS` as in the [pinned PC99 build setup](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-BUILD-SCOPE.md#reproduction). The [runner](SMT-X64-CLAIM-AUDIT-01/check.py) uses CPython 3.12.14, the original recorded GCC 14.2.0, CMake 3.31.6 and Ninja 1.12.1. Check both runs against the [machine-readable receipt](SMT-X64-CLAIM-AUDIT-01/evidence.json). The diagram was checked against the source and replay paths. Hosted rendering was outside local validation.

```sh
study=research/research-management/RT-00/SMT-X64-CLAIM-AUDIT-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$out/source.tar.gz" "$out/tree.json" "$TOOLS" \
    > "$out/claim-audit-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/claim-audit-$seed.json" || exit 1
done
```
