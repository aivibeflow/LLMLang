# RT-33 occurrence-level recursion obligations for the flat-arena fixture

[VCG-04](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) asks how recursive calls can consume a local contract under separately checked termination. This study applies a natural-ranked call rule to the two exact [Dafny P05 flat-arena interpretations](../RT-07/RT-07-DAFNY-P05-ARENA-PROOF.md). Their two syntactic call sites both resolve to the same provider. The valid body uses the left and right operands in order. The other uses left twice. The study tests why the occurrence's actual argument must be retained even when provider, required contract and termination class agree across the two sites.

## Rule

For a binary recursive edge relation, require a strict decrease in a natural-number rank at each call. A well-founded relation permits proving the caller's result if each local obligation establishes it assuming the specified property at the admitted called states. The flat arena uses the negative null sentinel and postorder child indices. For a signed node index `i`, the model takes the nonnegative part of `i + 1` as its rank. A nonempty parent is nonnegative and each represented child has a lower signed index. The premises include the exact represented layout and the earlier read-only memory model.

```mermaid
flowchart LR
  Source[Exact recursive body and self edge] --> Sites[Keep first and second call sites distinct]
  Sites --> Arg[Resolve the actual loaded operands]
  Arg --> Rank[Prove strict decrease per occurrence]
  Rank --> WellFounded[Establish well-founded recursion]
  Arg --> Result[Check functional result separately]
  WellFounded --> Result
```

The diagram separates termination from result checking. Collapsing two source sites into a set of provider hashes retains the dependency edge but loses the second operand choice. A rank proof may still succeed on that coarser view. Retaining occurrences adds obligations for each relevant call argument and allows the model result to be bound to the correct recurrence. A stack resource guarantee would require an additional mapping from the rank and call shape to the actual machine stack.

## Checks

| Case | Rank obligation | Functional evidence |
| --- | --- | --- |
| Exact `left`, `right` body | Both occurrences decrease on the admitted representation | The archived Lean theorem gives the structural node count |
| Exact `left`, `left` body | Both occurrences still decrease | A represented right-only child gives 1 instead of 2 |
| Second call uses parent index | The unchanged rank cannot decrease | The narrow source recognizer refuses the changed body |

The two variants each retain their captured exact self-edge and use the same required contract. The runner verifies both complete body hashes, records the two source offsets and exact operand names, and recompiles the three archived proof modules and seven new theorem reports. The upstream research receipt still records `ASSUMPTIONS_RECORDED` for the source. The work establishes the admitted relation and the explicit semantic distinction. General typed translation, mutually recursive groups, interference, fixed-width intermediate results for arbitrary faulty inputs and native stack limits remain separate. Fresh native execution is outside this replay.

## Reproduction

Use CPython 3.12.14 and Lean 4.36.0 (`611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`). The [runner](NATIVE-VCG-RECURSION-01/check.py) obtains the exact source and proof inputs from the pinned repository revision and checks the [rules](NATIVE-VCG-RECURSION-01/Recursion.lean). The [receipt](NATIVE-VCG-RECURSION-01/evidence.json) records source identities, the two occurrence selections, tool hashes and the transitive axiom reports. Both hash seeds produced byte-identical receipts.

The current runner checks the complete UTF-8 `canonicalBody` from the [count template](../RT-07/DAFNY-P05-NATIVE-TREE-01/count.body.json) against the original source bytes at `5497d31d` before trimming and specialization. It compares the [arena helper](../RT-07/DAFNY-P05-ARENA-PROOF-01/run.py) with that revision after applying only the two changes needed to locate and decode the JSON record. The occurrence offsets, subject hashes and proof inputs retain their original meaning.

```sh
study=research/formal-verification/RT-33/NATIVE-VCG-RECURSION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LEAN" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

The diagram was compared with the occurrence and proof boundaries. Hosted rendering was outside local validation.
