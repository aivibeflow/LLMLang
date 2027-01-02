# RT-32 — Fresh proof checks across single-field changes

[PLAN §1.4.1](../../../PLAN.md#141-type-effect-ownership-and-capability-alternatives-rt-04) asks which fields a proof reuse policy must retain. [PLAN §1.3.2](../../../PLAN.md#132-contract-ir-and-controlled-natural-language-rendering) separately asks how exact backend and proof verdicts apply. The [earlier modular/closed receipt matrix](RT-32-INCREMENTAL-PROOF-INVALIDATION-2026-11-25.md) varied 12 metadata fields and replayed generated source at one Lean version. This study compares 14 one-field changes against fresh verification, including two actual renderer bodies and two actual Lean releases. It distinguishes invalid proof assumptions, exact applicability and intentionally conservative rechecks.

The candidate subject is a closed model of an operation that acquires a lease, writes once and releases it. A request consumes a local integer transformation and a selected provider. The contract declares the resulting increment, exact ordered events and lease disposition. The theorem generated for the study checks the whole observation and a numeric bound for every natural input admitted by the bound premise. The reference checker independently enumerates the finite admitted range. This model is authored for the experiment. It is a receipt and renderer test with mathematical execution, without a production SPG-to-Lean source correspondence claim.

```mermaid
flowchart LR
    A["Baseline observation, provider and receipt fields"] --> M["Change one field"]
    M --> K["Compare exact key and reduced source/contract key"]
    M --> R["Render and freshly check the Lean theorem"]
    M --> O["Enumerate the independent finite oracle"]
    K --> E["Check applicability and count unsafe or conservative decisions"]
    R --> E
    O --> E
```

| Field varied | Fresh check | Reuse implication |
| --- | --- | --- |
| Source result or required contract increment | Refused for each | Exact source and contract identity catch both changes. |
| Selected provider, numeric premise, ordered effects or lease disposition | Refused for each | All four silently hit a key that stores only caller source and contract. The exact key misses. |
| Renderer or Lean verifier version | Checked | Exact key misses in both runs. The renderer emits a different proof script. The alternate verifier actually elaborates the same fixture under Lean 4.34.0. |
| Target, numeric profile, registry or ABI environment | Checked | Exact hit refused. The wider numeric model changes the theorem bound and still checks on admitted inputs. The other labels leave the Lean proposition unchanged and would need applicable external target/decoding evidence for reuse. |
| Equivalent source spelling | Checked | A source-only change preserves identical rendered proof source, but the exact key conservatively misses. |
| Review provenance | Checked | Reuse of the mathematical verdict remains applicable under the modeled policy. Updated review custody can be recorded separately. |

The baseline and provenance control hit the exact key. Thirteen changes miss it. Six changes are refuted by fresh checks. Seven exact misses still verify under the new modeled context. Of those seven, the renderer and tool changes actually exercise changed proof checking. The target, registry and environment labels need independent scope evidence before attributing assumed correspondence to another context. The source spelling and widened-profile changes show why a consumer may want a checked equivalence or scoped transfer receipt. Mathematical rechecking alone gives no proof of the external premises on a new target.

Retain exact source, contract, binding, premise, effect and ownership fields unless an independently checked correspondence justifies a narrower identity. Keep generator, renderer, verifier and declared scope as evidence-production or applicability inputs according to what actually consumes them. Separate provenance from mathematical applicability, while preserving it for authorization policy. Counterexamples through this finite model falsify the reduced key's reuse for four cases. The production solver and conditional report boundaries remain covered separately by the [Toolchain verdict replay](../RT-36/RT-36-TOOLCHAIN-VERDICT-REPLAY.md). An exact native translation proof, complete backend-specific applicability extraction and a physically verified target are outside this experiment.

## Reproduce

Use CPython 3.12.14 and Lean 4.36.0 (`611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`) and 4.34.0 (`293d5d0c0c3f3dded4688b3ccd6a33939ac5102b`). The [runner](PROOF-FIELD-REPLAY-01/run.py) pins the launcher digests and version output. The [receipt](PROOF-FIELD-REPLAY-01/evidence.json) records the exact mutation definitions, renderer digests and actual checking dispositions. It measures categorical outcomes. The Mermaid flow was checked against the two independent paths. Hosted rendering remains unverified.

```sh
fixture=research/formal-verification/RT-32/PROOF-FIELD-REPLAY-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LEAN_436" "$LEAN_434" > proof-fields.json
cmp "$fixture/evidence.json" proof-fields.json
```
