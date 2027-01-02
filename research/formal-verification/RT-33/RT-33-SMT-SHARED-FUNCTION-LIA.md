# RT-33 — Shared lookup equality and integer consistency

- **Registry study** smt-20-31-theory-combination, criterion c4.
- **Experiment** SMT-SHARED-FUNCTION-LIA-01.
- **Baseline** c884fbbabf09a6c7c5369a1b102600d2fe0a5e13.
- **Evidence** Detached fixed formulas, local external solver results, independent typed witnesses and a Lean model.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Shared consistency question

Can an arithmetic projection and an equality/function projection each be satisfiable while their shared interpretation is inconsistent? The [preregistration](SMT-SHARED-FUNCTION-LIA-01/protocol.json) at 696cabd4 and 0fb8d051 fixes a small public mathematical fixture with four integer constants x, y, p and q, each bounded from 0 to 2. A total uninterpreted function read maps a measurement point to an integer reply. Two bridge equations bind p to read(x) and q to read(y). The numeric constraints x ≤ y and y ≤ x force equal points, while p + 1 ≤ q forces distinct replies. Interpreting the same function at the same point forces equal replies by congruence. The resulting QF_UFLIA formula has no model. QF_UFLIA is the quantifier-free SMT-LIB logic for uninterpreted functions and linear integer arithmetic.

The arithmetic projection keeps the numeric bounds and order constraints, dropping the function and bridges. The pure QF_UF projection (equality and uninterpreted functions) replaces integer interpretation with an abstract carrier and keeps both bridges plus the implied disequality of replies. In isolation the numeric constraints permit assignment (x, y, p, q) = (0, 0, 0, 1). The pure equality constraints can make x and y distinct and assign different replies. Neither projection alone checks whether the two observations share a single function at numerically identical points. The [array interval](RT-33-SMT-ARRAY-INTERVALS.md) and [first-byte](RT-33-SMT-FIRST-BYTE-COMBINATION.md) studies cover arithmetic/array interfaces. This fixed fixture isolates congruence of one named function and independently validates returned model projections.

~~~mermaid
flowchart LR
    A["Integer order and affine gap"] --> E["Shared point equality and reply disequality"]
    B["Two applications of one total function"] --> C["Congruence gives equal replies at equal points"]
    E --> C
    C --> F["Combined query has no model"]
    A --> S["Numeric-only projection is satisfiable"]
    B --> T["Equality-only projection is satisfiable"]
~~~

The bridge equations carry reply identity between the arithmetic constraints and the lookup. Dropping either a point-equality premise or a reply binding can make the original inconsistency disappear. The equal-replies control also tests that the lookup may assign the same value to distinct points, since congruence alone imposes no injectivity requirement.

## Exact decisions and witnesses

| Query arm | Z3 4.13.3 and cvc5 1.4.2 | Satisfying candidates in independent population |
| --- | --- | ---: |
| Arithmetic only, both order directions and strict reply increase | SAT | 9 / 81 |
| Equality/function only, two bridges and reply disequality | SAT | 144 / 256 |
| Combined reference | UNSAT | 0 / 2,187 |
| Omit only y ≤ x | SAT | 27 / 2,187 |
| Omit only q = read(y) | SAT | 81 / 2,187 |
| Replace only strict reply increase by p ≤ q | SAT | 81 / 2,187 |
| Distinct ordered points with equal replies | SAT | 27 / 2,187 |

The [frozen query inputs](SMT-SHARED-FUNCTION-LIA-01/queries.json) carry the exact declared logic, sorts, ordered assertions and named model terms. The [raw receipt](SMT-SHARED-FUNCTION-LIA-01/raw.json) preserves exact bytes sent to each process, the model requests and results, the active scope and status/error streams. For the joint query the assertion-and-declaration wire SHA-256 is 86d8e105571cd03ce331a4f241da4f9c6ee09d5945a56324745768ee574d00b6. The full scoped query identifier also includes the fixture ID, baseline, logic, explicit satisfiability polarity and ordered projection.

The [independent audit](SMT-SHARED-FUNCTION-LIA-01/audit.py) reads the exact wire with its own sort checker and interpreter and compares it to direct arithmetic and lookup predicates. The arithmetic population uses three values for each of four variables. The pure equality population uses up to four carrier elements for its four named values and enumerates their assignments with a consistent function extension wherever possible. Its count is over four labelled carrier elements and includes different labellings of the same equality pattern. Each mixed population combines the 81 bounded tuples with the 27 tables assigning values from 0 to 2 at input points 0 to 2. These are finite comparisons. The exact SMT function remains total over all integers. A validated projected SAT witness can be extended off the inspected points arbitrarily, since the retained query constrains only its named applications. The [Lean module](SMT-SHARED-FUNCTION-LIA-01/Relation.lean) proves the reference contradiction on unbounded mathematical integers and three constructive controls. Its contradiction proof uses propext and Quot.sound. The three controls have no axiom dependencies.

The audit independently checked all twelve actual reported SAT projections, including both model terms for the named lookup points and all three relevant concrete applications on the mixed wires. The model for the missing-right-bridge case contains equal points, equal actual lookup values and distinct replies. Restoring the missing bridge invalidates that assignment. The detached checker also rejects partial or renamed projections, inconsistent lookup values for a shared point and a scope relabelled while retaining an old identity. These checks cover this fixed query schema and returned projection. They establish neither a general model-import procedure nor a combined-theory checker.

## Undecided, unsupported and malformed inputs

| Control | Actual process observations | Detached required result |
| --- | --- | --- |
| Full conjunction with resource limit 1 | Z3 and cvc5 returned UNKNOWN. Z3 reported canceled, and cvc5 reported resourceout. | Unresolved, with no checked witness or proof. |
| Change q from Int to Bool only | cvc5 returned a type error and exit 1. Z3 returned plain UNSAT with exit 0. | The independent typed reader refuses the Boolean operand in the arithmetic and the cross-sort bridge. |
| Change q from Int to a fresh nominal sort | cvc5 returned a type error and exit 1. Z3 returned three type diagnostics, then printed SAT and exited 1. | The typed reader refuses the query and the response checker refuses the process/error stream. |
| Evaluate eligibility under the pinned initial research profile | The [capability manifest](SMT-INITIAL-CAPABILITIES-01/capabilities.json) explicitly excludes uninterpreted function application and unlisted combinations. | Unsupported in the frozen profile. The production route was unexercised. |

The nominal-sort control was separately [preregistered](SMT-SHARED-FUNCTION-LIA-01/diagnostic-addendum.json) at 64d19bed after the initial Boolean-sort outcome. The solver processes ran locally. Solver support is comparative; the independent typed reader supplies the admissible fixture syntax. For a required research check, a validated SAT assignment can witness a refutation. A plain UNSAT verdict lacks independently checked proof evidence. Lean checks the abstract proposition separately and the restricted reader is trusted for correspondence to the exact SMT input. No certificate, source lowering or production required-gate behavior was exercised.

## Reproduction and remaining work

From the pinned baseline, set Z3, CVC5 and LEAN to the cached executables. Use CPython 3.12.14 and Lean 4.36.0 (611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9). The [runner](SMT-SHARED-FUNCTION-LIA-01/check.py) verifies the pinned solver executable digests and capability manifest. The [audit receipt](SMT-SHARED-FUNCTION-LIA-01/evidence.json) records the finite case populations, both solver projections, resource and type controls and Lean output. Both Python hash seeds reproduced the receipts byte for byte.

~~~sh
study=/path/to/SMT-SHARED-FUNCTION-LIA-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$Z3" "$CVC5" > "$out/raw-$seed.json"
    cmp "$study/raw.json" "$out/raw-$seed.json"
    PYTHONHASHSEED=$seed python3 -B "$study/audit.py" "$out/raw-$seed.json" "$LEAN" > "$out/audit-$seed.json"
    cmp "$study/evidence.json" "$out/audit-$seed.json"
done
~~~

[Criterion c4](../../research-management/registry/stage-2.json) remains open. A next exact test needs an admitted source-to-query route for shared function applications, explicit type-preserving lowering, and required-policy refusal on an otherwise valid inconclusive query at that actual gate. A checked combined derivation must also bind the shared equalities and exact assumptions. Wider datatype and quantified composition remain outside these fixtures.
