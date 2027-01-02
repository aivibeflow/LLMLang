# RT-33 independent audit of typed scalar solver requests

VCG-05 asks whether a solver-independent verification condition (VC) reaches two external solver frontends with its intended meaning. Earlier experiments construct typed mathematical-integer formulas, run Z3 and cvc5, and replay successful witness projections on the path model. This audit starts from the archived path data and solver input bytes. It checks that the serialized commands, bounds and query polarity match the paths without importing the request renderer or invoking a solver.

## Scope and check

The profile has two signed-I64 entry values. In the SMT-LIB request, `n` denotes the input and `cell` denotes the entry cell. Both are mathematical integers in the logic QF_LIA (quantifier-free linear integer arithmetic). An I64 test checks whether an intermediate integer fits the inclusive signed-64 interval. A path is eligible if every predicate in its guard matches the required truth value. The audit derives admission from the union of guards, exclusion from its complement, overlap from distinct guard pairs, and error from the eligibility of paths whose terminal tags are overflow or assertion failure. For two public-domain queries it reads the upper bound from the exact stored contract.

```mermaid
flowchart LR
  Paths["Pinned typed paths and stored public domains"] --> Expected["Rebuild the expected commands and predicate"]
  Bytes["Archived exact SMT-LIB requests"] --> Read["Read the complete command sequence"]
  Expected --> Compare{"Same domain, predicate and protocol?"}
  Read --> Compare
  Compare -->|Yes| Eval["Evaluate the parsed assertions at the archived SAT values"]
  Compare -->|No| Refuse["Refuse the request binding"]
  Reply["Raw Z3 and cvc5 replies"] --> Eval
```

The structural comparison covers the declarations, all assertions, check, optional value projection and exit. The witness evaluator reads both model values from the archived raw response and tests all three parsed assertions using exact integer arithmetic. Comparing solver statuses alone could miss a scope change that preserves satisfiability. Checking logical equivalence of distinct formulas could admit more encodings. Stable structural equality is sufficient in this fixed canonical profile and deliberately refuses valid alternative spellings of the same question. The previous [symbolic solver study](RT-33-NATIVE-VCG-SYMBOLIC-SMT.md) independently evaluates the selected paths and records the terminal observations from the same models.

## Findings

| Evidence | Audited result |
| --- | --- |
| Binding and protocol | All 40 subject/question bindings match their reconstructed command sequences. They use 31 distinct complete wires. The receipt keeps all binding names separately. |
| Archived solver replies | Both engines returned 17 SAT and 23 UNSAT replies. All 34 raw SAT projections satisfy their parsed request assertions and match the stored model values. The 46 UNSAT replies remain external solver dispositions. |
| Changed request controls | All ten are refused. They change domain, polarity, subject, sort, declaration presence or order, logic, value projection, complete consumption, or balanced syntax. |
| Process boundary | The earlier real work limits yield unknown on each solver. The pinned process receipt distinguishes a wall timeout, an exit error, a signal, three malformed replies and a wrong witness. Cold recovery preserves the recorded wire identity and disposition on four reference requests. |

The [direct scalar adapter](RT-33-NATIVE-VCG-DIRECT-SMT.md), [process study](RT-33-NATIVE-VCG-PROCESS.md), [symbolic solver study](RT-33-NATIVE-VCG-SYMBOLIC-SMT.md) and this exact wire audit complete the initial VCG-05 comparison. LLMLang can use this profile to distinguish a replayed counterexample from an external UNSAT disposition or a transport failure. The audit is confined to the published query grammar and fixtures. A checked full SMT-LIB denotation, certified UNSAT admission, production adapter integration and broader sorts are separate work. The diagram describes the audit stages and does not encode performance measurements.

## Reproduction

The [runner](VCG-SMT-WIRE-AUDIT-01/check.py) uses CPython 3.12.14 and checks five exact input blobs at LLMLang commit `7aeec83f3bf1937d17b17b338007beb71adeeac6`. The [receipt](VCG-SMT-WIRE-AUDIT-01/evidence.json) retains hashes, model values, refused wire digests and the original tool identities (Z3 4.13.3-1 and cvc5 1.4.2). This replay consumes archived solver output. The linked studies give the commands to regenerate it. The Mermaid routes were reviewed against the runner. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/VCG-SMT-WIRE-AUDIT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/wire-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/wire-$seed.json" || exit 1
done
```
