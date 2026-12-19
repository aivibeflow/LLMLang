# RT-33 checked closure for complete emitted scalar path artifacts

VCG-09 asks for a soundness result tied to the exact artifacts produced by a native verification-condition generator. The [earlier composition](RT-33-NATIVE-VCG-COMPOSITION.md) binds eight solver-facing guards to return and error observations for three stored scalar subjects. Its result projects out the model's final local cell. This study uses the [Lean-owned first-order emitter](RT-33-NATIVE-VCG-SYMBOLIC-PATHS.md) and checks the complete retained path list, including the cell on every outcome. It composes the accepted [canonical-source decoder](RT-33-NATIVE-VIR-LEAN-DECODER.md), scalar execution, symbolic path generation and a postcondition rule.

## Checked boundary

The admitted grammar has one I64 argument. A terminal returns that argument or performs one checked addition with an I64 literal. A guarded body selects between two such terminals using one signed comparison. The broader internal scalar program also has a local cell and assertion and assumption rules. Each emitted path contains an ordered list of typed guards with truth polarities, a tagged exit and an expression for the final local cell. This cell is part of the candidate semantics. It need not represent observable native memory.

```mermaid
flowchart LR
  Source["Exact archived signature and canonical body"] --> Decode["Checked narrow source decoder"]
  Decode -->|"Accepted body"| Model["Independent full observation for the decoded body"]
  Decode -->|"Outside admitted grammar"| Refusal["No symbolic path artifact"]
  Decode --> Generate["Checked symbolic generator"]
  Raw["Exact published typed path JSON"] --> Interpret["Read literal path constructors in recorded order"]
  Generate --> Equality["Check literal paths equal generated paths"]
  Interpret --> Equality
  Equality --> Full["Prove identical complete observations for every model state"]
  Model --> Full
  Full --> Post["Transfer any postcondition on the complete observation"]
```

The generic decoder theorem preserves refusal and relates every accepted body to its complete observation. One fixture theorem checks the source decoding by kernel reduction. A second checks structural equality between an independently read path list and the output of the symbolic generator. The equality includes order, guard polarity, arithmetic terms, result tags and final cell. The two derived theorems then quantify over any mathematical model input and initial cell and transfer any postcondition on the observation. A targeted solver replay can confirm particular outcomes. Structural equality and the checked generator theorem also cover states absent from the probes.

## Results and limits

| Case | Kernel check |
| --- | --- |
| Exact guarded, checked-increment and saturating bodies | All eight emitted paths match the generated lists across the three exact stored identities. Each full path list selects the same singleton observation as the decoded body for every model state. |
| Exact stored division body | The scoped decoder returns refusal. The archived emission has no path list for the refused body. |
| Three changed increment artifacts | At maximum I64 and initial cell 17, a missing overflow path, a changed overflow cell and a changed overflow tag each produce an observation distinct from the archived artifact. |

The receipt records three composition theorem reports and 16 fixture theorem reports. The trusted boundary includes the Lean kernel and reported standard axioms, the fixed artifact interpretation code, exact archived identity selection and the assumed source/profile correspondence outside the modeled grammar. No solver status or external certificate is assumed. The shallow independent JSON interpreter is outside Lean. The literal artifacts it constructs are checked in the kernel. The study completes the initial VCG-09 scalar proof and exact-artifact comparison. Production parsing and the ABI, modular effects and unsupported constructs require their own end-to-end correspondence arguments. No production admission route is changed.

## Reproduction

Use CPython 3.12.14 and Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`. The [runner](VCG-COMPLETE-ARTIFACT-01/check.py) verifies five exact predecessor files at LLMLang revision `dbf955c5beb7c09ada909129d14e8209fffec829`. The [Lean composition](VCG-COMPLETE-ARTIFACT-01/Closure.lean) and [receipt](VCG-COMPLETE-ARTIFACT-01/evidence.json) retain the complete generated theorem text, source and tool hashes, stored subject bindings and the axiom reports. The Mermaid graph was reviewed against the proof and refusal routes. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/VCG-COMPLETE-ARTIFACT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LEAN" > "$out/closure-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/closure-$seed.json" || exit 1
done
```
