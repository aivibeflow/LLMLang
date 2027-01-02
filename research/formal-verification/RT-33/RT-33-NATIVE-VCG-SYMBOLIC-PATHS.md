# RT-33 first-order symbolic paths for local verification conditions

[VCG-03](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) calls for complete generation of local verification conditions. The [original path proof](RT-33-NATIVE-VCG-PATHS.md) uses guarded functions over concrete states. The [predicate-transformer comparison](RT-33-NATIVE-VCG-TRANSFORMERS.md) proves equivalence of forward and backward rules and one guarded join. This follow-up asks whether a generator can emit an explicit first-order path list with the same observations and obligations. It covers one immutable input, one mutable I64-checked cell, literals, copies, addition, ordered assignments, assumptions, assertions, branching and returns. Loops, calls, memory, other arithmetical operations and production source extraction remain outside this generator.

## Representation and generation

Each symbolic path is a list of typed predicates with required Boolean values, a tagged exit, and an integer term for the final cell. A return exit carries an integer term. Terms read the immutable input and entry cell, or represent a literal or addition. A successful assignment substitutes its expression into the continuation's current-cell reference and adds the corresponding range guard. Overflow carries the earlier cell. Failed assertions carry any previously committed cell value. A false assumption contributes no selectable path. Branches prefix complementary conditions to the respective continuation path lists.

```mermaid
flowchart LR
  Stored["Archived restricted source body"] --> Decoder["Lean source decoder"]
  Decoder --> Program["Typed local model program"]
  Ref["Existing exact model fixtures"] --> Program
  Program --> Generator["First-order symbolic generation"]
  Program --> Interpreter["Independent operational model"]
  Generator --> Join["Kernel check of exact selected observations"]
  Interpreter --> Join
  Generator --> Json["Finite JSON path artifact"]
  Json --> Replay["Independent integer replay and fault controls"]
```

Substitution leaves only two entry variables in guards and outcomes. This makes the evidence serializable without passing a function closure to the checker. The [generator](NATIVE-VCG-SYMBOLIC-PATHS-01/Symbolic.lean) proves operand, assignment and branch semantics by induction over the original grammar. Six reported theorems include completeness and uniqueness of the selected list, equality of the original local validity obligation, a separate admission check, and equality with the syntactic terminal count. The terminal count includes paths with infeasible guards. The [emitter](NATIVE-VCG-SYMBOLIC-PATHS-01/Emit.lean) serializes those terms without computing their truth or pruning any branch. A weakest-precondition representation could replace path lists with implications, and a joined SSA encoding could avoid duplicating a shared continuation. The [transformer study](RT-33-NATIVE-VCG-TRANSFORMERS.md) checks that distinction for a local join. This report makes no runtime or memory comparison.

## Results

| Source cohort | Independent evidence |
| --- | --- |
| Six pinned operational model programs | A Python integer interpreter independently replays the entire ordered result list for 216 archived inputs. It matches 116 returns, 16 overflows, 48 assertion failures and 36 exclusions, including the complete final cell and original symbolic path count. |
| Four pinned stored sources | The [Lean decoder](RT-33-NATIVE-VIR-LEAN-DECODER.md) emits paths for three stored scalar functions. The independent evaluator matches 30 archived model probes, including results outside the provided contract scope. Division produces only a refusal with no paths. |
| Emitted-artifact fault controls | Dropping the overflow path loses the observation at maximum I64 while leaving ordinary zero input unchanged. Replacing the assertion-failure final cell by the entry cell makes a previously committed write disappear, changing the observed cell from 1 to 17. |

The generic theorems check the symbolic representation in Lean. The concrete replay independently exercises the JSON transport and candidate decoder on exact specimens. JSON serialization, full source-to-VIR correspondence, SMT translation and production admission still have separate proof obligations. No existing verifier or required CI route changes.

The [paired solver follow-up](RT-33-NATIVE-VCG-SYMBOLIC-SMT.md) dispatches admission, exclusion, overlap and error checks derived from the exact emitted artifact and replays every returned two-variable witness against it.

The [source attribution follow-up](RT-33-VCG-SOURCE-ATTRIBUTION.md) checks each emitted guard and outcome against the exact stored source interval and tests source-role and identity substitutions.

## Reproduction

Use CPython 3.12.14 and Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`. The [runner](NATIVE-VCG-SYMBOLIC-PATHS-01/check.py) verifies the earlier model, decoder and both observation cohorts at LLMLang commit `a40857ed37972371d4dd6cf39891b927049f35f4`. It builds the candidate, treats Lean warnings as errors and requires the exact six theorem and axiom reports. Three reports use only `propext`, and the others also use `Quot.sound`. The [receipt](NATIVE-VCG-SYMBOLIC-PATHS-01/evidence.json) records every emitted path, the serialized stream digest, versions and replay counts. Both runs reproduce the receipt. The pipeline diagram was checked against the proof and replay paths. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/NATIVE-VCG-SYMBOLIC-PATHS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LEAN" > "$out/symbolic-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/symbolic-$seed.json" || exit 1
done
```
