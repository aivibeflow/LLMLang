# RT-33 independent scalar checker routes with explicit proof dependencies

VCG-06 asks which exact verification conditions can close under a declared evidence policy. The [independent scalar replay](RT-33-NATIVE-VCG-INDEPENDENT.md) rederives 12 refutations and checks 22 concrete witnesses, while the [CPC study](RT-33-CPC-SCALAR-CLOSURE.md) observes 24 successful external runtime checks on the same 12 refutation queries. This study asks whether those routes close the same proof dependency graph (PDG), and whether a correct runtime verdict can lose its extra trust premise during graph assembly. The scope is the exact typed one-input scalar queries. Source and wire bindings carry the stored subject and contract context. This is a query-refutation policy, separate from production source admission or publication.

## Evidence and graph boundary

For each selected search the runner independently reads the exact SMT-LIB declarations, signed interval and formula and matches them to the typed query. It verifies the stored subject, exact Lean theorem name and proof source digest, and matches both CPC results against the same exact wire and archived proof bodies. The CPC wrapper in the prior study compares the declaration and ordered assumptions before the runtime checker runs. The new graph uses the matched compiled Logos verdict proof's audited axiom set as a required premise of the foreign route. Its 2,118 native computation axioms are distinct from the three standard Lean axioms allowed by the scoped kernel policy.

```mermaid
flowchart LR
  Stored["Exact stored subject and contract context"] --> Bound["Exact typed query and ordered wire"]
  Bound --> Kernel["Independent Lean refutation"]
  Kernel --> Strict["Close the scoped query refutation"]
  Bound --> Foreign["Bound CPC runtime verdict"]
  Audit["Exact Logos proof module and axiom audit"] --> Trust["Native computation premise remains open"]
  Trust --> Foreign
  Foreign --> Pending["Report runtime evidence and unresolved premise"]
```

The closure checker from the [RT-32 transitive study](../RT-32/RT-32-TRANSITIVE-PROOF-CLOSURE-2026-11-24.md) consumes an inventory derived from the route shape and exact query evidence. An observed receipt cannot choose the expected edges. Separate root claims avoid making the foreign route an obligation of the independent Lean route. Allowing the Logos runtime as a policy premise would make a different conditional claim. A verdict-only gate that removes the premise loses the distinction visible in the compiled dependency audit.

## Results

| Comparison | Result |
| --- | --- |
| Independent kernel route | All 12 refutation graphs close on their exact query and stored subject, with four reachable checked claims per root. |
| External certificate route | Both CPC modes yield exact runtime checks for each of the 12 queries. The 24 observations yield 12 conditional external route graphs. Each identifies one unresolved premise for the audited native computation boundary. |
| Graph and disposition controls | Five controls on each of the 12 queries refuse closure for a dropped trust edge, a missing transitive wire binding, wrong Lean provenance, unsupported wire binding or a solver-only UNSAT disposition. |
| Upstream artifact controls | Fresh replays reproduce the prior Lean receipt and both CPC archives, including their polarity, stale-scope, wrong-witness, declaration, ordered-assumption and malformed-proof refusals. |

The exact-identity and trust checks complete the initial VCG-06 checker-route comparison. The graph records declared policy and checked evidence for this cohort. It does not prove adequacy of arbitrary source-to-SMT translation, certificate formats, completeness of production dependency extraction or an authority decision permitting the external trust assumptions. Fresh Lean and CPC runs use the earlier published checkers. The graph check itself reads their pinned receipts and does not invoke either solver or checker binary.

## Reproduction

Use CPython 3.12.14 and Git history containing LLMLang revision `3c466b87024d55702f542a4009dad6679b88213b`. First reproduce the [Lean evidence](RT-33-NATIVE-VCG-INDEPENDENT.md#reproduction) with Lean 4.36.0, and the [CPC evidence](RT-33-CPC-SCALAR-CLOSURE.md#reproduction) with Lean 4.34.0 and cvc5 1.4.2. The [graph runner](VCG-CHECKER-PDG-01/check.py) and [receipt](VCG-CHECKER-PDG-01/evidence.json) preserve exact input identities, every graph edge, route dispositions and the refusal results. The diagram was compared with the scoped route obligations. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/VCG-CHECKER-PDG-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/graph-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/graph-$seed.json" || exit 1
done
```
