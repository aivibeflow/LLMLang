# RT-33 — Confirming I64 overflow failures across a pinned call

The [overflow refinement study](RT-33-I64-ERROR-REFINEMENT.md) checks one implementation and its public binding. A modular caller uses the contract required at the call and may face a backend counterexample permitted by that contract even when replaying the actual callee succeeds. This study checks the production Boogie treatment of four pinned calls. It addresses the distinction between a source-confirmed failure and `UNKNOWN` in [PLAN §1.3.2](../../../PLAN.md#review-and-verification-gates).

## Method

Let $M=2^{63}-1$. Each workspace contains an exact callee returning checked `n + 1` and a caller that forwards its argument and outcome. The caller admits $M-2$, $M-1$ and $M$. The same callee body and provided contract are used throughout. Its contract allows the return value $n+1$ on success and an `ArithmeticOverflow` outcome at $M$. The study changes the contract pin in the caller's source, or the caller's own guarantee, as indicated in the table. Both the implementation and the required contract hash are stored in the source call.

The diagram follows the exact generated caller body. The caller checks the required input condition, uses a result from the required declaration and propagates a nonzero error tag. A report can validate a failed obligation by replaying the concrete source call. The production report preserves a backend error whose counterexample that replay cannot confirm.

```mermaid
flowchart LR
    I["Caller input and exact callee pins"] --> P["Assert the required call precondition"]
    P --> D["Use an outcome from the required declaration"]
    D --> F["Forward success value or error tag"]
    F --> C["Check the caller's promised outcome"]
    C --> W["Replay a failing input on the actual source body"]
    W --> R["Source-confirmed rejection or unconfirmed UNKNOWN"]
```

The runner maps the generated procedure names back to exact implementation and contract IDs. It checks the captured caller command sequence, including the assertion before the call and the early return when the temporary error tag is nonzero. It separately compares five emitted predicates per fixture with hand-written linear integer relations. Additional Z3 queries compare two ways to evaluate the caller obligation. The first considers arbitrary outcomes satisfying the required call contract. The second uses the independently specified concrete increment, which returns success at $n<M$ and reports overflow at $M$. This comparison explains an abstract failure even when replay of the concrete source cannot confirm one. In both paths the caller's output is the forwarded result value on success or tag with the initial value slot on error.

## Results

| Variant | Revealing input and observation | Workspace | Publication |
| --- | --- | --- | --- |
| Caller and required declaration both allow overflow at $M$ | Overflow is forwarded and admitted. | `VERIFIED` | Published |
| Caller omits overflow from its own guarantee | At $M$, replay confirms that the caller returns overflow. | `REJECTED` with `body-postcondition` | Refused |
| Required call input excludes $M$ | At $M$, replay confirms that the caller invokes the callee outside the required domain. | `REJECTED` with `callee-precondition` | Refused |
| Required guarantee also admits overflow at $M-1$ | The abstract outcome violates the caller guarantee. At that input the exact callee returns $M$ successfully, and the source replay cannot confirm the postcondition failure. | `UNKNOWN` with an unconfirmed backend witness | Refused |

The callee body, its refinement against the required declaration and the caller's own public refinement all verify in each variant. The first three rows differ in caller body evidence. In the fourth, the caller body has a Boogie error with a source-unconfirmed postcondition witness. The public workspace response retains the unconfirmed witness in the detailed backend check and reports no source-confirmed failure. The publication gate refuses all three adverse variants. Z3 found no mismatch in the 20 emitted-predicate comparisons and reproduced the 18 call and outcome controls. In the fourth case it independently found an abstract overflow that violates the caller's guarantee and ruled out a violation in the scoped concrete execution relation.

Calling the exact provider and checking only concrete outcomes could show that the fourth caller succeeds under this provider. The modular check makes the claim under the pinned required contract, which permits more behavior. Tightening that contract or checking a distinct exact-body claim are different proof tasks. A solver failure in the modular check does not establish that the actual program exhibits the candidate failure. These results apply to a direct I64 forwarder, its fixed callee, one declared error and the pinned profile. Multi-call bodies, alternate providers, native code correspondence and general source translation remain open.

## Reproduction

Use the locked LLMLang Toolchain at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.8.1.1`, Rust 1.85.1, CPython 3.12.14, Boogie 3.5.5 with .NET 8.0.419 and Z3 4.13.3-1 on Linux x86-64. The [runner](I64-CALL-ERROR-01/run.py), [generated sources and queries](I64-CALL-ERROR-01/generated/) and [receipt](I64-CALL-ERROR-01/evidence.json) preserve the exact procedure identities, source confirmations and independent outcomes. Python hash seeds 37 and 91 produce identical captures. The diagram was checked against the emitted call sequence. Hosted rendering was not exercised.

```sh
fixture=research/formal-verification/RT-33/I64-CALL-ERROR-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" "$BOOGIE" "$Z3" \
  "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```
