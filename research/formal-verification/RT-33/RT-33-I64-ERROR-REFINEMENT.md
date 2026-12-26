# RT-33 — I64 overflow outcomes in public contract refinement

The [I64 public refinement study](RT-33-I64-PUBLIC-REFINEMENT.md) maps the production Boogie predicates for successful results. An implementation can also terminate with a declared error. This follow-up checks the exact overflow alternatives in four real workspace bindings. It asks whether the provider contract promises only outcomes allowed by the public contract, and whether the body actually meets the provider contract. The distinction matters for the verification gate in [PLAN §1.3.2](../../../PLAN.md#review-and-verification-gates).

## Method

Let $M=2^{63}-1$ be the maximum I64, $n$ the argument, $r$ the result slot, and $e$ the error tag. The same provider body computes checked `n + 1` in each workspace. All four public input domains contain $M-2$, $M-1$ and $M$. All provided input domains also include $M-3$. All authored postconditions allow a successful outcome when $e=0$ and $r=n+1$. The emitted comparisons additionally require the result slot to be an I64. When a contract declares overflow, it allows an outcome with $e=1$ subject to its guard. The error value slot carries no meaning in the public outcome. This is the exact tag mapping for the captured programs with a sole declared error.

```mermaid
flowchart LR
    I["Public input and actual provider binding"] --> C["Check the body against the provided contract"]
    I --> P["Assume an arbitrary outcome from the provided contract"]
    P --> R["Compare its success or overflow alternative with the public contract"]
    C --> A["Publication requires both checks"]
    R --> A
```

The diagram separates the verifier's relational implication from checking the observed execution of the body. The runner resolves the exact public binding from the production report and validates the corresponding generated Boogie by its recorded digest. It parses the nine predicate groups from each file and uses direct linear-integer Z3 queries to compare them with separately specified relations. The remaining queries probe an ordinary successful result, admissible outcomes at $M$, an unknown tag, and possible domain or guarantee violations. An ordinary native sample alone cannot detect an overly permissive declaration when the body happens to produce a valid, stronger result.

## Results

| Public and provided overflow guards | Body | Refinement | Package |
| --- | --- | --- | --- |
| Both allow overflow at $M$ | Verified | Verified | Published |
| Public allows it at $M$ and provider also allows it at $M-1$ | Verified | Guarantee failure confirmed against both contracts | Refused |
| Public has no overflow alternative and provider allows it at $M$ | Verified | Guarantee failure confirmed against source execution | Refused |
| Public allows overflow at $M$ and provider guard requires $n>M$ | Body postcondition failure confirmed against source execution | Verified | Refused |

Z3 found no mismatch in the 36 comparisons of emitted predicate groups and their mathematical specifications. The 22 other queries reproduced all expected classifications. They include two fixed counterexamples for the guarantee refutations. At $M-1$, the widened provider declaration permits overflow, while actual execution returns $M$. The Toolchain records a contract-confirmed counterexample. At $M$, the missing-public-tag case has an actual overflow, and the Toolchain confirms the discrepancy against the source execution. Both differ from a solver model with an unknown tag, which all four contract pairs exclude.

The impossible provider guard illustrates a different limit. At $M$, a successful result would be outside I64, and the provider guard excludes overflow. The refinement implication passes because that provider relation admits no result at this input. The body independently returns overflow and violates its provided contract. The Toolchain refuses publication. A global check that a precondition has a witness cannot establish that the outcome relation is inhabited at every public input.

The observations cover exact one-argument contracts with one checked arithmetic error on the pinned scalar backend. The clause comparisons trust the small parser for the captured grammar and the pinned solver. Multiple errors in one contract, error forwarding through calls, other numeric types and the native ABI are outside this experiment. A corpus-wide translation proof and applicability under renderer changes remain open. The study proposes no language change.

## Reproduction

Use CPython 3.12.14, the locked Toolchain from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Rust 1.85.1, LanguageVersion `2.5.8.1.1`, Boogie 3.5.5 with .NET 8.0.419 and Z3 4.13.3-1 on Linux x86-64. The [runner](I64-ERROR-REFINEMENT-01/run.py), [generated files](I64-ERROR-REFINEMENT-01/generated/) and [receipt](I64-ERROR-REFINEMENT-01/evidence.json) preserve the identity mappings, full confirmations, inputs, tool digests and admission dispositions. Two Python hash seeds, 37 and 91, produce identical receipts and captures. The diagram was inspected against the emitted obligations and publication behavior. Hosted rendering was not exercised.

```sh
p=research/formal-verification/RT-33/I64-ERROR-REFINEMENT-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$p/run.py" "$LLMLANG_SERVER" "$BOOGIE" "$Z3" \
  "$out/generated" > "$out/evidence.json"
cmp "$p/evidence.json" "$out/evidence.json"
diff -r "$p/generated" "$out/generated"
```
