# RT-07 — Native LLMLang overlap-safe copy for Dafny P01

The [Dafny acceptance corpus](RT-07-DAFNY-ACCEPTANCE-CORPUS.md#matched-inputs-and-observation-boundaries) proves P01 against a copied snapshot of the input region and an unchanged outside frame. The [T42 native study](../../language-design/RT-01/RT-01-T42-TYPED-COPY-REPLAY.md) checks disjoint source and destination. This follow-up tests the missing overlapping-input discriminator with an actual typed LLMLang body, a Lean arithmetic proof and an independently evaluated finite process-free native oracle. It uses one allocation and preserves the P01 entry-state copy and outside-value relation for valid byte ranges.

## Mechanism and proof correspondence

Dafny stages the source values and writes a forward prefix from the snapshot. The LLMLang function selects backward order when the destination starts after the source and forward order otherwise. Both mechanisms can preserve the same entry-state contents without requiring the same internal memory event order. The native comparison checks final destination and outside values. Six checked Lean lemmas show directly that each previously executed destination write is disjoint from the upcoming source address under its selected direction, all modeled reads and writes are inside their respective expected intervals, and the loop rank decreases. A seventh equality witnesses how a forward write would reach the next source slot. The proofs range over mathematical natural offsets. The native experiment admits small, nonnegative I64 offsets whose sum and pointer interpretation are in range. That connection remains a stated correspondence premise.

```mermaid
flowchart LR
    G["Valid ranges within one stable writable allocation"] --> D{"Destination starts after source?"}
    D --> |"Yes"| B["Copy backward while remaining count decreases"]
    D --> |"No"| F["Copy forward while remaining distance decreases"]
    F --> X["Compare with entry-state snapshot and outside frame"]
    B --> X
    L["Lean checks direction, frame and rank obligations"] --> X
```

The experiment uses the ordinary apply, verify, commit and build Toolchain calls for each source subject. The typed body returns Unit. A C ABI adapter returns an integer status and passes the raw allocation pointer, offsets and count to that body. The Toolchain records `ASSUMPTIONS_RECORDED` and an assumption for the raw pointer body. No proof of source-to-machine pointer preservation is inferred from the compiled program and standalone Lean lemmas.

## Observations

At both O0 and O3, the reference matches the snapshot oracle for all 855 legal inputs. The exhaustive domain uses three length-eight byte patterns and all valid pairs of offsets and lengths, including equality of source and destination, left and right overlap and empty subranges. In addition, the empty-operation C ABI control with no allocation succeeds at each optimization. The forward-only mutation preserves the outside values in the observed domain and breaks destination values in 68 cases at each optimization. Of 102 right-overlap inputs, 34 have uniform bytes so the incorrect order produces the same output. From `[0,1,2,3,4,5,6,7]`, copying source 0 to destination 1 at length 2 requires `[0,0,1,3,4,5,6,7]`; the mutant produces `[0,0,0,3,4,5,6,7]`.

This complements the original Dafny shifted-index mutation and the T42 guard-page test. The tests discriminate overlap-sensitive correctness, separate from a general access-trace frame. Unknown aliasing, concurrent interleavings, raw pointer overflow outside the admitted inputs, heap lifetime proofs and production automatic frame/termination checks remain separate. The P02–P05 comparison uses [separately examined proof and native boundaries](RT-07-DAFNY-TRANSFER-BOUNDARIES.md). Neither study measures matched live agent proof guidance.

## Reproduce

Use the locked Toolchain Server from repository revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Rust 1.85.1, Boogie 3.5.5 with .NET 8.0.419, Z3 4.13.3-1, CPython 3.12.14, Linux x86-64 and Lean 4.36.0. The [body template](DAFNY-P01-OVERLAP-01/copy.body.json), [runner](DAFNY-P01-OVERLAP-01/run.py), [Lean clauses](DAFNY-P01-OVERLAP-01/Overlap.lean) and [receipt](DAFNY-P01-OVERLAP-01/evidence.json) retain exact syntax, subjects, premises, axioms and native outcome digests. The two hash-seed runs match. Mermaid source was reviewed against the selected branches. Hosted rendering remains unverified.

The [body record migration](RT-07-DAFNY-NATIVE-TRANSFER.md#body-records-and-replay-identity) changed input paths and file digests. Use the following comparison for current runs.

```sh
fixture=research/formal-verification/RT-07/DAFNY-P01-OVERLAP-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" "$LEAN_436" > p01-overlap.json
python3 -B research/formal-verification/RT-07/DAFNY-NATIVE-TRANSFER-01/check.py --compare "$fixture/evidence.json" p01-overlap.json
```
