# RT-33 separate loop frame and termination obligations

[VCG-04](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) requires sound frame, invariant and termination obligations for loops. This study asks which obligations are independent in a loop that records byte accesses. It formalizes finite guarded executions in Lean and applies the rules to the two exact [T42 operational copy subjects](../../language-design/RT-01/RT-01-T42-OPERATIONAL-COPY.md). The copy loop uses distinct cursors, a remaining byte count and a guarded final cursor update. The earlier source adapter and memory model specify mathematical addresses. Concrete pointers still require the original lifetime, disjoint-range, representability and stability premises.

## Candidate rule

An invariant is a predicate that holds at entry and is preserved by each enabled body step. A frame states which accesses may occur. Partial correctness proves the postcondition at each finite exit. The total-termination route additionally requires a possible body step for every enabled invariant state and a strict decrease of a natural-number rank for every admitted step. The existential step requirement excludes a blocked state. The universal decrease excludes an infinite chain even when many successor states would be permitted.

```mermaid
flowchart LR
  Entry[Initiate the invariant] --> Step[Preserve the invariant per enabled step]
  Step --> Exit[Check the postcondition at finite exit]
  Step --> Frame[Compose permitted events over the trace]
  Step --> Total[Prove finite exit for each admitted entry]
  Progress[Each enabled state has a step] --> Total
  Rank[Every step decreases a natural rank] --> Total
```

The diagram shows which obligations are used by each theorem. The generic rule consumes a relational step with an event list. The loop instance relates the current source and destination cursors to the initial bases plus the executed prefix length while iterations remain. It records the read and write together as ordered observations. Its rank is the remaining count. The postcondition of the generic loop instance establishes count exhaustion. The earlier operational model's stronger memory content and disjoint-copy result remains independently checked. An exact Lean trace theorem relates that operational model to the new relation, including the final iteration with no subsequent cursor advance.

## Results

| Case | Checked disposition |
| --- | --- |
| Direct T42 byte copy | The entry invariant, step preservation, exit count and access frame hold. The operational trace inhabits the guarded relation. |
| T42 shifted store | Progress and decreasing rank still give a finite exit. A write at address 5 violates the original one-byte destination at address 4, even when the destination byte value stays zero. |
| Enabled count with a stuttering transition | An unchanged count fails strict decrease. The model rules out any finite exit from an active state when all transitions preserve the count. |
| Enabled state with an empty transition relation | The progress premise fails. A condition about decrease on steps would hold vacuously. |

The last two cases are modeled obligation controls. The first two reuse exact archived source identities. The earlier source matcher and generated subject replay reproduce byte for byte, including five source-shape refusals. Lean checks four generic theorem reports and twelve instance theorem reports, with only the reported standard axioms. A generator that inferred all obligations from one finite example could miss nontermination or the shifted trace. Explicit rules permit separate questions and preserve the exact scope needed for independent evidence. General loops with arbitrary syntax, interference, exceptions, recursion, source parser correctness and production VCG integration remain open. The archived production source manifests retain the earlier memory assumptions.

## Reproduction

Use CPython 3.12.14 and Lean 4.36.0 (`611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`). The [runner](NATIVE-VCG-LOOP-01/check.py) first reruns the operational source matcher, then rechecks the [generic rules](NATIVE-VCG-LOOP-01/Rules.lean) and the [copy instance](NATIVE-VCG-LOOP-01/CopyCase.lean) with the exact imported modules. The [receipt](NATIVE-VCG-LOOP-01/evidence.json) records archived source identities, module hashes and axiom reports. Both hash seeds produce byte-identical receipts. No native image rerun or performance measurement is part of this study.

```sh
study=research/formal-verification/RT-33/NATIVE-VCG-LOOP-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LEAN" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

The diagram was compared with the rule premises. Hosted rendering was outside local validation.
