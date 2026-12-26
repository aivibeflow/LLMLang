# RT-33 soundness of the bounded ordered certificate stream

[SMT-08, SMT-10 and SMT-11](../../../plan-smt.md#b-independently-certified-checker) require sound composition, exact decoding and binding of a checked certificate to its formula. The [native ordered RUP pilot](RT-33-LLMLANG-LRAT-ORDERED.md) implements a propagation step in LLMLang and verifies its finite behavior independently. This study addresses the next proof boundary. It checks that the ordered action stream, including clause deletion and final empty clause, composes into an unsatisfiability result for the encoded input formula.

## Statement and proof structure

The [trace model](LLMLANG-LRAT-TRACE-01/Trace.lean) uses up to three Boolean variables. A clause is a ternary vector with one digit per variable. The digit records absence, a negative literal or a positive literal. Active clauses are keyed by their exact live identifiers. An addition resolves its complete hint list before propagation. The model uses the earlier proved one-hint property and the exact assignment that falsifies the proposed clause. It refuses an invalid or exhausted hint sequence. The only closing action is an accepted empty clause at the end of the stream. Deletion removes live identifiers only after the profile checks for active, distinct references.

```mermaid
flowchart LR
  One["Checked one-hint preservation"] --> Hints["Induction over ordered hints"]
  Negated["Exact assignment falsifying the proposed clause"] --> Add["Sound addition from live hints"]
  Hints --> Add
  Live["Lookup establishes all active hints hold in a model"] --> Add
  Add --> Trace["Induction over additions and deletions"]
  Empty["Empty clause is false on every valuation"] --> Trace
  Trace --> Result["Accepted stream excludes every model of initial clauses"]
  Wire["Parsed action sequence and typed encoding"] --> Result
```

Suppose a valuation satisfies every active entry. Successful hint lookup makes it a model of the hint list. If it falsifies the proposed clause, the initial partial assignment agrees with that valuation. Propagation preserves agreement on every admissible update, so a reported conflict is impossible. Consequently each accepted addition holds in every model of the active table. Deletion also preserves the invariant. The final empty clause yields a contradiction for any proposed initial model. This argument is a Lean theorem for all action lists in the bounded profile, independent of the size of the original fixture roster.

The [text wrapper](LLMLANG-LRAT-TRACE-01/Wire.lean) reuses the established LRAT parser and checks its output through the typed action encoder. The checked text result means that every model of the **encoded initial clauses** is excluded. The formula encoder round-trips all 27 canonical ternary clause forms and checks their meaning over all eight valuations. The text adapter also rejects proof actions outside its declared size, literal and identifier profile. The new proofs do not require the established checker's verdict.

## Exact fixture binding

The runner compares the exact prior DIMACS bytes with the declared formulas, checks their ternary encodings, and checks the three typed positive proof arrays by kernel reduction. For each of those arrays a Lean theorem rules out every valuation satisfying the corresponding encoded input clauses. The runtime text wrapper also accepts those three exact LRAT texts and refuses all ten negative cases, including the permuted final hints. The same 13 dispositions were observed in both native optimizations and the established checker in the prior study.

This establishes the formal bounded stream semantics and checks its agreement with the LLMLang-backed prototype on the exact cohort. It leaves a universal relation from arbitrary DIMACS input bytes to encoded clauses and a verified refinement of the host's complete parser and action loop open. The native propagation function still has an exhaustive per-artifact comparison within its finite range. The earlier host pipeline remains the execution boundary for native replay.

## Reproduction

Use Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9` and CPython 3.12.14. The [runner](LLMLANG-LRAT-TRACE-01/check.py) checks the earlier native and established-checker receipts at `39e028609fe7d8665543f0238d720fbf2971e2e0`, checks the proof modules and reconstructs each exact certificate fixture in a fresh Lean module. The [receipt](LLMLANG-LRAT-TRACE-01/evidence.json) preserves the sources, tool hashes, individually named theorem and axiom reports and text outcomes. All reported axioms are among `propext`, `Classical.choice` and `Quot.sound`. The diagram was checked against the proof and replay stages. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/LLMLANG-LRAT-TRACE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LEAN" > "$out/lrat-trace-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/lrat-trace-$seed.json" || exit 1
done
```
