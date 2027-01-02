# RT-33 exact guard binding for two ordered array writes

[SMT-25 and SMT-31](../../../plan-smt.md#d-theory-modules-and-combination) consider array rules and the premises required to combine them with arithmetic. The [single-update interval study](RT-33-SMT-ARRAY-INTERVALS.md) establishes a frame when one read and one write refer to distinct arithmetic addresses. This study checks two consecutive writes to payload cells and preserves the header read through the intermediate array state. Each write needs its own arithmetic premise. The two payload addresses may coincide.

## Source fixture and derivation

The [source fixture](SMT-ARRAY-HEADER-FRAME-01/contract.json) declares an integer header address `h`, two integer offsets `d₁` and `d₂`, and an input array `A₀`. Arrays are total functions from mathematical integer indices to mathematical integer values. The guards `firstPayload` and `secondPayload` say `1 ≤ d₁` and `1 ≤ d₂`. The named updates define `A₁ = store(A₀, h + d₁, 10)` and `A₂ = store(A₁, h + d₂, 20)`. The frame contract is `select(A₂, h) = select(A₀, h)`. This is an authored research fixture with explicit mathematical semantics. An actual LLMLang source or VIR obligation would require its own correspondence proof and provider identities.

Both offset bounds individually imply `h + dᵢ ≠ h`. Applying the [pinned array frame lemma](https://github.com/aivibeflow/LLMLang/blob/4e63e65768fc1eed2af67e199652d58c23005ab2/research/formal-verification/RT-33/SMT-ARRAY-FRAME-01/Frames.lean) gives adjacent equalities `select(A₁, h) = select(A₀, h)` and `select(A₂, h) = select(A₁, h)`. The [Lean oracle](SMT-ARRAY-HEADER-FRAME-01/Header.lean) composes these equalities by transitivity. Its `shared_payload` theorem gives an explicit witness with `d₁ = d₂ = 1`, initial contents zero and final payload value 20. Thus the frame follows without a writer–writer disequality premise. Requiring writer disjointness would reject this legitimate case. Checking the two read equalities independently is sufficient because the transition names identify the same intermediate array and both equalities refer to the same header.

```mermaid
flowchart LR
  A0[Input array A0] --> W1[First payload store]
  G1[First positive offset] --> W1
  W1 --> A1[Intermediate array A1]
  A1 --> W2[Second payload store]
  G2[Second positive offset] --> W2
  W2 --> A2[Final array A2]
  W1 --> E1[A1 reads the original header]
  W2 --> E2[A2 reads the A1 header]
  E1 --> F[Equal endpoint header values]
  E2 --> F
```

The diagram shows the exact intermediate state shared by the two local read equalities. Each incoming guard supplies only the address distinction needed by its named store. The arrows to the frame depict the Lean derivation under both guards.

## Evidence binding and controls

The runner checks the source bytes and pinned Lean proof file digests before constructing the exact QF_AUFLIA transport. QF_AUFLIA is a quantifier-free logic with arrays, uninterpreted functions and linear integer arithmetic. The transport defines the two array states in order, labels the enabled guards and negates the preserved-header postcondition to search for a violation. The fixture admission record binds the profile, scope, polarity, active guard names, exact source and query hashes, Lean executable hash, proof module and array lemma. Its two steps name each guard, its write, the source and destination state and the protected read. The Python implementation compares the exact fixture-specific derivation and binding before allowing the checked case. Lean proves the mathematical statement and explicit witness cases. The translation and matcher remain small, manually reviewed Python trusted by this experiment.

| Exact case | Checked Lean result | Z3 and cvc5 | Frame admission |
| --- | --- | --- | --- |
| Both guards, search for changed header | `composed` closes the negated postcondition. | UNSAT | Admits the pinned derivation. |
| First guard omitted | `missing_first` gives offsets `(0, 1)`. From zero memory the header becomes 10. | SAT | Refuses the missing first guard. |
| Second guard omitted | `missing_second` gives offsets `(1, 0)`. From zero memory the header becomes 20. | SAT | Refuses the missing second guard. |
| Both guards, same payload cell | `shared_payload` gives equal positive offsets, unchanged header and the second store's payload value. | SAT | Witness polarity is outside universal frame admission. |

The reported SAT witnesses come from the Lean proofs. Solver runs give differential verdicts on the exact scripts and do not import solver model syntax. Lean audits the arithmetic step and the composed theorem with `propext` and `Quot.sound`. All three constructive witnesses use no axioms.

The negative certificate controls replay the full-frame candidate against a guard-omitted query, change the second step's guard to the first, replace the second step's input array with `A₀`, and change the request scope carried by the candidate. Query or scope mismatch is refused before proof matching. The wrong guard and skipped intermediate state fail proof matching while both arithmetic premises are active. The two guard-omitted cases also test a candidate with its binding refreshed to those exact queries. Matching the query bytes alone cannot supply a missing logical hypothesis. This makes explicit which premises an LLMLang evidence policy would have to preserve across composition and scope reuse.

The result concerns one mathematical array fixture. General rule checking, independently validated lowering from an actual VIR obligation, machine overflow and pointer/provenance semantics, resource-policy enforcement and unrestricted theory combination remain open. The experiment introduces no mandatory solver dependency or production gate.

## Reproduction

Use CPython 3.12.14, Lean 4.36.0, Z3 4.13.3 and cvc5 1.4.2. The [runner](SMT-ARRAY-HEADER-FRAME-01/check.py) pins executable bytes, replays the local Lean kernel proofs and records exact solver wires, configurations, evidence identities and negative dispositions in the [machine receipt](SMT-ARRAY-HEADER-FRAME-01/evidence.json).

```sh
study=research/formal-verification/RT-33/SMT-ARRAY-HEADER-FRAME-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LEAN" "$Z3" "$CVC5" \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

The two runs produced byte-identical receipts, with eight differential verdicts and four negative certificate dispositions in each. The report contains no performance measurements. The diagram was checked against the fixture and proof path. Hosted rendering was outside local validation.
