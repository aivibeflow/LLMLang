# RT-33 solver checks for symbolic path admission and failures

[VCG-05](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) requires solver-independent conditions with explicit polarity, assumptions and witness replay. The [first-order symbolic generator](RT-33-NATIVE-VCG-SYMBOLIC-PATHS.md) emits complete path guards and tagged outcomes in a finite local model. The [earlier direct scalar adapter](RT-33-NATIVE-VCG-DIRECT-SMT.md) checks a smaller set of body shapes. This study carries the newly emitted paths into paired Z3 and cvc5 queries about existence, exclusion, overlap and terminal errors.

## Queries and replay

Both entry variables `n` and `cell` have an explicit inclusive I64 range. Solver arithmetic uses mathematical integers, with a separate representability predicate from each emitted checked operation. Admission asks for a state satisfying at least one guard. Exclusion asks for a state satisfying none. Overlap asks for two distinct eligible paths at the same state. The error question asks whether any eligible terminal outcome bears the overflow or assertion-failure tag. The query uses the same typed SMT term representation as the prior adapter. It validates both domain assumptions and the question as Boolean terms before rendering SMT-LIB.

```mermaid
flowchart LR
  Paths["Exact emitted path artifact and tagged outcomes"] --> Queries["Build admission, exclusion, overlap and error questions"]
  Scope["Explicit signed entry domain and stored contract range"] --> Queries
  Queries --> Solvers["Same complete query in Z3 and cvc5"]
  Solvers --> Sat["SAT model projection for n and cell"]
  Sat --> Replay["Independent replay against typed path JSON"]
  Solvers --> Unsat["Retain external UNSAT disposition"]
  Paths --> Faults["Drop overflow or remove its guard"]
  Faults --> Queries
```

Returned projections are parsed only from a complete successful process reply. A separate integer evaluator reconstructs the precise selected path list at the witness, including the terminal tags and final cell. Comparing statuses alone would miss a scope or polarity error on a SAT reply. The upstream proof of the local symbolic model and this executable replay address different boundaries. The solver invocation supplies no proof certificate in this study.

## Findings

| Comparison | Observed result on both frontends |
| --- | --- |
| Nine complete path sets | Eight have an admitted state, and one contradictory assumption excludes every state. Only that contradictory program admits an excluded-state witness. All nine overlap queries are UNSAT. |
| Full-domain error searches | Six admit an overflow or assertion-failure witness. The two saturating cases and the contradictory assumption give UNSAT. |
| Two narrower public domains | The exact archived provided ranges for the stored checked increment and negative-guard cases exclude maximum I64. Full-domain overflow is SAT in both cases. Restricting just the input range changes the paired results to UNSAT. |
| Overflow path dropped | Both frontends return maximum I64 as a witness that the weakened path set excludes a state. The evaluator sees no terminal observation there. |
| Overflow guard erased | Both frontends return input zero and cell zero, selecting an ordinary return and an overflow for the same state. |

There are 40 subject/question bindings, 31 distinct complete wire requests, and 80 solver replies. The two engines agree on 17 SAT and 23 UNSAT bindings. All 34 returned scalar projections replay against the JSON. Several exact requests repeat because different subjects have equivalent symbolic obligations. The receipt retains their subject bindings separately. These results support typed admission and failure checks for this candidate model. They leave production source extraction, full SMT-LIB denotation, certificate closure and solver performance as separate questions.

## Reproduction

Use CPython 3.12.14, Z3 4.13.3-1 and cvc5 1.4.2. The [runner](NATIVE-VCG-SYMBOLIC-SMT-01/check.py) checks the exact symbolic and stored inputs at LLMLang commit `aa300e09a4fe5f88e38cba36af0f5d17182c1d69`. The [receipt](NATIVE-VCG-SYMBOLIC-SMT-01/evidence.json) preserves exact request text and hashes, input and executable identities, all solver replies and reconstructed witnesses. Both hash seeds reproduce the same receipt. The diagram was checked against the solver and replay routes. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/NATIVE-VCG-SYMBOLIC-SMT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$Z3" "$CVC5" > "$out/symbolic-smt-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/symbolic-smt-$seed.json" || exit 1
done
```
