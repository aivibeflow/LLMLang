# RT-33 verifier dependency boundary for detached scalar proofs

[VCG-10](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) requires a production proof and publication route without managed verification dependencies before the mandatory checks change. This experiment asks which selected results can be obtained with managed verification tools outside command discovery. It compares production Toolchain admission on seven exact scalar subjects and the [detached Lean replay](RT-33-NATIVE-VCG-INDEPENDENT.md). It uses an existing Linux x86-64 server binary.

## Method

Start two fresh daemons in separate empty state directories with environments whose `PATH` contains only Git. Boogie, .NET, Java and Why3 are absent from that path. Both runs receive the same explicit Z3 executable and shared library directory. The second run additionally receives an explicit Boogie executable and .NET runtime directory. The third route uses the first environment and invokes the exact Lean release directly to replay the detached proof receipt.

```mermaid
flowchart LR
  Subjects[Seven exact body and contract pairs] --> Limited[Production with limited tool discovery]
  Subjects --> Managed[Production with explicit Boogie and .NET]
  Limited --> Error[Missing-verifier diagnosis and refusal]
  Managed --> Outcomes[Actual verification and publication]
  Queries[23 frozen typed queries] --> Lean[Detached Lean with limited discovery]
  Lean --> Proof[Exact independent proof receipt]
```

The two daemon runs exercise the same public authoring, verification and publication entry points. The runner compares the exact stored identities, source content hashes and emitted Boogie digests across those runs. The Lean route checks the earlier detached queries and controls. The runner also checks the pinned required-CI link to the server verification workflow and that workflow's .NET setup, Boogie installation and MCP verification step.

## Results

| Route | Fixed cohort | Observed result |
| --- | --- | --- |
| Production with limited discovery | Four reference bodies and three seeded faults | Seven `ERROR` outcomes with a missing-Boogie diagnostic and seven publication refusals |
| Production with explicit Boogie and .NET | The same seven subjects | Four `VERIFIED` and published, three source-confirmed `REJECTED` and refused |
| Detached Lean with limited discovery | 23 prior typed queries | Exact earlier receipt, including 34 theorem results and six refusal controls |

Production produced the same verification input digest per subject across both daemon configurations. With the explicit verifier it also published the division reference, which lies outside the detached scalar proof slice. Publication requires the production verifier even when a detached experiment proves a corresponding claim. Integrating a qualified route into production and completing independent migration review remain open. Limited discovery leaves host files accessible. A clean machine build, installation and complete required CI run would establish further system dependency coverage. The fixed cohort tests the observed dispositions without estimating coverage or runtime for other profiles.

## Reproduction

Use the locked Toolchain built at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, CPython 3.12.14, Git 2.56.1, Boogie 3.5.5, .NET 8.0.419, Z3 4.13.3-1 and Lean 4.36.0. Supply the exact Z3 executable and its shared library directory. The [runner](NATIVE-VCG-CLEAN-01/check.py) records executable identities, workflow hashes, dispositions and the independent [receipt](NATIVE-VCG-CLEAN-01/evidence.json). Hash seeds 37 and 91 produced byte-identical receipts.

```sh
study=research/formal-verification/RT-33/NATIVE-VCG-CLEAN-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    "$LLMLANG_SERVER" "$BOOGIE" "$DOTNET_ROOT" "$Z3" "$Z3_LIBRARIES" "$LEAN" "$(command -v git)" \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

The diagram was inspected against the three observed routes. Hosted rendering was outside local validation.
