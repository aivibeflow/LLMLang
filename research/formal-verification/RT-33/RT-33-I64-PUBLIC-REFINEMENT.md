# RT-33 — Public and provided I64 contract refinement

The [full-range scalar replay](RT-33-SCALAR-WIDE-CORRESPONDENCE.md) checked the commands inside six emitted Boogie bodies. A publicly bound function also has a compatibility obligation between the contract exposed to callers and the contract supplied by its implementation. This study checks exact emitted compatibility obligations through the ordinary workspace and publication API. It addresses the scalar part of the source correspondence gate in [PLAN §1.3.2](../../../PLAN.md#review-and-verification-gates).

## Relations and experiment

All five workspaces expose `f(n: I64) -> I64` with public precondition $-2 \le n \le 2$ and public guarantee $r = n+1$. Here $n$ is the argument, $r$ is the result value, and error tag zero records successful return. Each workspace binds a provider with a distinct authored contract identity. The provider supplies its own precondition and guarantee. The Toolchain checks the body under the provided contract and checks compatibility through two implications:

1. Every input allowed by the public contract must be allowed by the provider.
2. Given an input allowed by both, every outcome allowed by the provider must satisfy the public guarantee. For these fixtures the outcome comprises an I64 result and the zero error tag.

The flow below follows the captured compatibility procedure. The Toolchain also verifies the body independently under its provided precondition. Admission requires success on both paths.

```mermaid
flowchart LR
    P["Public input precondition and I64 range"] --> Q["Assert provider accepts this input"]
    Q --> H["Choose arbitrary result value and error tag"]
    H --> G["Assume I64 result range and provided guarantee"]
    G --> U["Assert public guarantee"]
    B["Verify the body under its provided contract"] --> A["Publication admission"]
    U --> A
```

The runner selects the exact public binding through the report's mapping from an emitted alias to the implementation and both authored contract identities. The report also contains a separate, provider-only check. The receipt identifies the selected alias and the exact captured file through the verifier's recorded source digest. An independent narrow parser reads the printed declarations and each compatibility command. It translates the nine predicate groups per case to linear integer SMT-LIB, then compares them with hand-written mathematical relations. A satisfiable difference would falsify correspondence for a predicate. Each query quantifies over the whole integer assignment space through satisfiability of the negated equality, with the I64 bounds present where the emitted procedure places them.

The earlier body replay can expose an incorrect implementation even when declared contracts agree. Keeping the two checks distinct exposes a second failure mode where the body meets its own contract and the provider still promises too little to callers. A table of example calls could exercise the five public inputs but would need additional reasoning over all possible outcomes when evaluating the weaker guarantee. The symbolic checks compare the predicate groups and supply concrete falsifiers for the two incompatible declarations.

## Results

| Provider change | Body | Public refinement | Publication |
| --- | --- | --- | --- |
| Wider input interval $[-3,3]$ | Verified | Verified | Published |
| Wider interval and the same guarantee expressed as separate cases for $n<0$ and $n\ge 0$ | Verified | Verified | Published |
| Narrower input interval $[-1,1]$ | Verified | Provider precondition failure | Refused |
| Wider interval and weakened guarantee $n\le r\le n+1$ | Verified | Provider guarantee failure | Refused |
| Wider interval and exact guarantee with a body returning $n$ | Body postcondition failure | Verified | Refused |

Z3 found no mismatch for any of the 45 predicate comparisons. The 22 additional queries checked five inhabited outcome relations, ten domain and outcome disagreement classifications, five detectable omissions of the provider guarantee and two fixed witnesses. The narrower provider rejects public input $-2$. The weaker guarantee admits $(n,r,\mathrm{error})=(0,0,0)$, which violates the public result guarantee. Toolchain projected the corresponding provider-precondition and provider-guarantee failures, and it projected the wrong body as a body-postcondition failure. The two admitted packages retained the requested binding.

These results cover the exact captured one-argument, successful scalar contracts, including interval conjunctions, an equivalent disjunction and one weaker guarantee. The independent check trusts the pinned solver and the small parser for the printed Boolean and linear integer grammar. Broader Contract IR families, failure outcomes with nonzero error tags, caller-side behavioral equivalence, renderer upgrades and same-workspace binding invalidation remain open for this study. The study contributes bounded production evidence to the review gate and proposes no change to language semantics.

## Reproduction

Use Linux x86-64, CPython 3.12.14, Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` built with Rust 1.85.1, Boogie 3.5.5 with .NET 8.0.419, and Z3 4.13.3-1. The [runner](I64-PUBLIC-REFINEMENT-01/run.py), [generated procedures and queries](I64-PUBLIC-REFINEMENT-01/generated/), and [receipt](I64-PUBLIC-REFINEMENT-01/evidence.json) preserve the exact inputs, tool digests, binding identities and observed dispositions. Hash seeds 37 and 91 produced identical captures and JSON. The Mermaid flow was checked against the emitted command order. Hosted rendering was not exercised.

```sh
p=research/formal-verification/RT-33/I64-PUBLIC-REFINEMENT-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$p/run.py" "$LLMLANG_SERVER" "$BOOGIE" "$Z3" \
  --artifacts "$out/generated" > "$out/evidence.json"
cmp "$p/evidence.json" "$out/evidence.json"
diff -r "$p/generated" "$out/generated"
```
