# RT-33 bound CPC closure for the frozen scalar queries

The [Alethe scope study](RT-33-ALETHE-CERTIFICATE-SCOPE.md) obtained 48 Alethe exports from twelve scalar queries whose unsatisfiability Lean had already rederived. None closed with the selected Alethe checker and policy. This matched study asks whether the shared declarations and assertions through `(check-sat)` admit complete runtime checks with the CPC format and the pinned Logos checker. The Alethe input files append `(exit)`. The [transport comparison](../../research-management/RT-00/RT-00-PLAN-AUTHORITY-RELATIONSHIPS.md) checks the 12 matched query cores and records their distinct whole-file digests. CPC is a solver proof format whose commands derive a contradiction from named assumptions. The experiment contributes to [SMT-07–12](../../../PLAN.md#28-self-hosted-satsmt-solver-and-certified-proof-checking) by checking the external evidence and binding boundary.

## Evidence route

The 12 selected queries are the UNSAT members of the 23-query [direct scalar study](RT-33-NATIVE-VCG-DIRECT-SMT.md). Each query contains one declared integer, its exact input interval, and an ordered predicate expressing a candidate failure. The [independent kernel replay](RT-33-NATIVE-VCG-INDEPENDENT.md) has a distinct UNSAT theorem for every selected identifier. cvc5 exports CPC using its `dsl-rewrite` mode, once with its default trust setting and once with `--no-proof-allow-trust`. The runner preserves stdout, removes the solver status and the proof output's enclosing parentheses, and requires exactly the specified integer declaration and no explicit trust token within a 65,536-byte limit. The Lean wrapper constructs the expected assumption list from the pinned query syntax, compares it to the parsed certificate assumptions in order, and calls the existing Logos verdict function only after a match.

```mermaid
flowchart LR
  Query[Exact frozen scalar query] --> Cvc[cvc5 CPC proof export]
  Query --> Expected[Expected ordered typed assumptions]
  Query --> Independent[Earlier independent Lean theorem]
  Cvc --> Policy[Declaration, trust and size checks]
  Policy --> Parsed[Parse proof and assumptions]
  Parsed --> Compare{Assumptions match exactly}
  Expected --> Compare
  Compare --> Logos[Logos runtime verdict]
```

The checker route binds assumptions before assessing closure. The independent theorem route is separate. An unbound Logos `correct` verdict would establish an unsatisfiable assumption list without identifying the source query. Allowing a subset or reordering could improve interoperability, but would require a separate relation between the checker result and the specified query contract. The tested route uses exact ordered equality.

## Observations

| cvc5 CPC mode | Exports | Runtime checks with exact binding |
| --- | ---: | ---: |
| `dsl-rewrite` | 12 | 12 |
| `dsl-rewrite` and `--no-proof-allow-trust` | 12 | 12 |

The two modes produced byte-identical proof bodies for each query in this cohort. All 24 attempts returned the runtime `correct` verdict after exact assumption binding. The seven negative controls were refused: wrong query, reversed assumption order, wrong declaration sort, explicit trust marker, truncated proof, removed terminal inference, and oversized proof. The first two reached assumption checking, the truncation reached parsing, and the missing terminal inference reached the checker. These are fixed-cohort observations and carry no performance or generalized closure claim.

The [separate Logos axiom audit](../RT-07/RT-07-LOGOS-VERDICT-PROOF-2026-11-25.md) reports 2,118 native computation axioms alongside three standard axioms on the pinned verdict proof. Its audited `Cpc.ApiCorrect.olean` digest matches this experiment's proof module. Refusing explicit trust tokens in CPC does not discharge that upstream native computation boundary. The detached Lean derivations remain independent of Logos. General parser correctness, a checked proof of this wrapper's correspondence to the typed VIR envelope, a LLMLang-hosted checker and an admission policy for the runtime route remain open. The matched CPC/Alethe difference applies only to these two checker builds, settings and 12 scalar queries.

## Reproduction

Use Linux x86-64 with CPython 3.12.14, cvc5 1.4.2 (`282d5e0c84baf49c780704c532f87ba66d8b513d`), Lean 4.34.0 (`293d5d0c0c3f3dded4688b3ccd6a33939ac5102b`) and the built Logos checkout at `cf18742973861b3718d04c5f25775448098ff474`. Build the pinned checker and `Cpc.ApiCorrect` as in the earlier [replay instructions](../RT-07/RT-07-LOGOS-VERDICT-PROOF-2026-11-25.md#reproduce). The [runner](CPC-SCALAR-CLOSURE-01/check.py), [binding wrapper](CPC-SCALAR-CLOSURE-01/Binding.lean) and [receipt](CPC-SCALAR-CLOSURE-01/evidence.json) preserve the selected revision, flags, tool identities, comparisons and control digests. The [compressed archive](CPC-SCALAR-CLOSURE-01/proofs.json.gz) contains the exact solver output, query and normalized proof bytes for every attempt. Both hash seeds reproduced both outputs byte for byte.

```sh
study=research/formal-verification/RT-33/CPC-SCALAR-CLOSURE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$CVC5" "$LEAN" "$LOGOS_CHECKOUT" \
    "$out/proofs-$seed.json.gz" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
  cmp "$study/proofs.json.gz" "$out/proofs-$seed.json.gz" || exit 1
done
```

The diagram was compared with the runtime and independent proof routes. Hosted rendering was outside local validation.
