# RT-33 finite model replay for array witnesses

The [array frame baseline](RT-33-SMT-ARRAY-FRAME.md) uses one array with independent address and value sorts to distinguish value equality from access effects. This follow-up asks whether the three satisfiable QF_AX controls return models that satisfy the complete frozen assertions. It contributes to [SMT-25 and SMT-37](../../../plan-smt.md#d-theory-modules-and-combination). It checks only the fixed query language, with two typed uninterpreted sorts, constant arrays, concrete `store` overrides, `select`, equality and negation.

## Checked interpretation

Z3 returns typed abstract atoms and may list their finite universe explicitly. Its restored-write response uses an address atom without a separate explicit declaration. The scoped importer assigns the sort from the exact emitted atom name and its expected position. cvc5 returns named constant representatives annotated with their sort. The importer constructs finite nonempty address and value carriers from these definitions and exact typed occurrences, then fills every address with the array default and applies each explicit override. The evaluator compares arrays on the whole constructed address carrier. It checks every assertion from the pinned wire independently of the solver status.

```mermaid
flowchart LR
  Query[Exact QF_AX SAT query] --> Solver[Z3 or cvc5 model response]
  Solver --> Decode[Read typed atoms and array definitions]
  Decode --> Finite[Build a complete finite interpretation]
  Query --> Replay[Evaluate every exact assertion]
  Finite --> Replay
  Replay --> Result[Record checked witness or refusal]
```

The finite witness is a self-contained interpretation of the selected formulas. It does not assert that every model of a query has the same carriers or is represented by the restricted output grammar. Treating a SAT status, or only the displayed destination byte, as the witness would omit alias, distinctness and array-equality premises. Checking all assertions on a finite interpretation tests these obligations together.

## Observations

All six returned interpretations satisfy the full assertion lists. Each has one address. Five have two value representatives, and the Z3 reversed-write case has four. The models differ by permitted choices of unused values and default or overridden array contents. They independently witness the aliased update, aliased write reorder and a restored final array with a differing intermediate value. The evidence includes complete finite array tables and the exact raw solver outputs.

Four controls per solver check a truncated model, a missing declaration of `i`, an incomplete array table and a changed write value that erases the required difference. The first two fail on syntax or completeness. The incomplete table fails before interpreting assertions, while the erased value fails the exact assertion. The original [Lean frame study](RT-33-SMT-ARRAY-FRAME.md) separately verifies abstract laws and provides constructed witnesses. General SMT-LIB model syntax, larger carriers under proof policy, validated source-to-query translation and production result admission remain open. The study reports fixed-case observations without performance measurements.

## Reproduction

Use CPython 3.12.14, Z3 4.13.3-1, cvc5 1.4.2 and the cited Git history. The [runner](SMT-ARRAY-MODELS-01/check.py) replays the stored query formulas and records their digest, original complete model output, independently evaluated interpretation and control dispositions in the [receipt](SMT-ARRAY-MODELS-01/evidence.json). Both hash seeds produced byte-identical receipts. The diagram was compared with the parser and replay steps. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/SMT-ARRAY-MODELS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$Z3" "$CVC5" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```
