# RT-33 checked decoding for the restricted scalar VIR

[VCG-02](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) asks how the typed verification model can consume the same subject as the Toolchain. The [restricted SPG study](RT-33-NATIVE-VIR-SPG.md) uses a Python regular-expression decoder on exact stored canonical body and signature fields. Its Lean checks begin with emitted model constructors. This follow-up moves recognition of the body and signature into Lean and checks the archived source strings before selecting constructors. It compares the admitted semantic projection with the earlier decoder and keeps the distinction between canonical source fields and the full resolved SPG.

## Method and scope

The profile has one immutable I64 argument `n`. A return reads `n` or adds one signed decimal literal with an inclusive I64 range check. A single conditional compares `n` with an I64 literal using equality or strict less-than. Each arm ends in a return. The input grammar uses the exact canonical spaces of the pinned fixture and requires the last closing brace to consume the whole input. It admits the earlier decimal forms, including `-0`, and forbids leading zeros elsewhere. Refused signatures, unconsumed suffixes and unrepresentable literals produce no body.

```mermaid
flowchart LR
    Stored["Exact archived signature and canonical body"] --> Lean["Lean token and range decoder"]
    Stored --> Python["Pinned Python VIR decoder"]
    Lean -->|Accepted| Body["Typed body with tagged meaning"]
    Lean -->|Refused| Empty["No body or obligation"]
    Body --> Model["Checked scalar statement lowering"]
    Body --> Meaning["Independent direct body denotation"]
    Model --> Compare["Exact final cell and tagged outcome"]
    Meaning --> Compare
    Python --> CompareShape["Compare both decoded projections"]
    Body --> CompareShape
```

The [Lean source](NATIVE-VIR-LEAN-DECODER-01/Decoder.lean) uses a character scanner, a decimal accumulator and separately defined body and lowering semantics. The exact profile syntax is selected before generating model operations. The Python decoder retains source ranges and the stored identity envelope. The Lean comparison projects the named return, arithmetic and branch structure, leaving range metadata and the envelope's authority with their prior binding. Keeping a second decoder can catch a profile disagreement. Sharing the same grammar and previous files still requires an independent link to production source meaning.

## Checked results

| Evidence class | Result |
| --- | --- |
| Four generic Lean theorems | A successfully parsed literal satisfies the I64 interval. The lowered terminal and branch preserve the complete body interpretation for all modeled initial states. The selected path list is a singleton containing that observation after successful decoding and absent after refusal. |
| Four exact stored subjects | The checked increment, negative guard and saturating increment match the Python VIR projection. Division retains its legacy source disposition while the restricted decoders refuse it. |
| Fifteen synthetic controls | Eleven are refused, including appended code, an extra return, a truncated branch, unsupported syntax and invalid widths. Four preserve exact results for both representable endpoints, negative zero, and distinct literals in the two branches. |

The runner requires all 19 concrete equality checks and the four generic theorem reports. The concrete checks use Lean's ordinary `decide` reduction. The reports list only standard `propext`, `Classical.choice` and `Quot.sound` dependencies, with no domain axioms or native reduction oracle. Both runs reproduce the same receipt. In the unreachable-arm refusal, the invalid literal is rejected before a prover can ignore the arm's path. This matters because an incomplete accepted grammar could otherwise discard explanation, type or error obligations when checking only an admissible path.

The results are limited to the canonical syntax and the single-I64 model. The mathematical interpretation and the checked scalar path model agree for the entire decoded grammar. General agreement between the two decoders, correspondence with the production SPG builder and parser, source spans, contract binding and native ABI behavior remain separate checks. No new native execution or solver timing was measured in this study.

## Reproduction

Use CPython 3.12.14 and Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`. The [runner](NATIVE-VIR-LEAN-DECODER-01/check.py) binds the earlier model, decoder and stored receipt to LLMLang commit `392730738e5ed05f30ab59b3f098f4d8e04c91e8`. It assembles fixtures with exact source strings in a fresh Lean module and checks every expected axiom report. The [receipt](NATIVE-VIR-LEAN-DECODER-01/evidence.json) retains the exact inputs, projected results and proof dependencies. The diagram was inspected against the data paths. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/NATIVE-VIR-LEAN-DECODER-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LEAN" > "$out/lean-decoder-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/lean-decoder-$seed.json" || exit 1
done
```
