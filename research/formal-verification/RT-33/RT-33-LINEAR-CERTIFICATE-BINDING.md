# RT-33 checked nonnegative combinations of bound rational inequalities

**Tracking** [SMT-09 and SMT-12](../../../plan-smt.md#b-independently-certified-checker), [SMT-23](../../../plan-smt.md#d-theory-modules-and-combination), and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

This study asks whether a single supplied linear-inequality certificate can establish a contradiction for an exact typed query without relying on the solver that reported it. The existing [CPC checker study](RT-33-CPC-SCALAR-CLOSURE.md) validates a different certificate format with an audited upstream runtime boundary. This investigation checks one arithmetic inference directly in the Lean kernel. It exercises an independent checker component and leaves elaboration of solver proofs into that component open.

## Admitted fragment and rule

The pilot admits ordered lists of non-strict bounds of the form $a_i x + b_i y \le c_i$ with integer row coefficients. A valuation has signed numerators $u,v$ and one positive denominator $d$, so row satisfaction reduces to $a_i u + b_i v \le c_i d$. This covers pairs of rational values since the two denominators can be given a common positive multiple. The checker consumes one supplied nonnegative **integer** multiplier $w_i$ per row. It accepts if the weighted column sums both vanish and the weighted upper-bound sum is strictly negative.

$$
\sum_i w_i a_i = \sum_i w_i b_i = 0,\qquad
\sum_i w_i c_i < 0.
$$

Each scale and addition preserves a valuation of the original premises. Acceptance would imply $0 \le d \sum_i w_i c_i < 0$, a contradiction. This is the nonnegative-combination direction of a Farkas certificate. The module checks supplied multipliers. Bounds, a fixed pair of rational variables, and supported rule identifiers are properties of this pilot profile.

The query uses a context label, exact ordered typed rows and an interpretation tag. The certificate repeats the subject. The Lean checker requires structural equality of the subject and declares only the satisfiability interpretation eligible. The wire decoder separately requires one ASCII JSON document of at most 2,048 bytes, at most eight rows or weights and integer tokens with magnitudes at most 32. It rejects duplicate fields, extra or missing fields, unsupported rules and profiles, and wrong scalar types. These limits apply at the wire boundary. The checked combination theorem is independent of those finite limits.

```mermaid
flowchart LR
    Q["Expected typed query and context"] --> B["Exact subject and polarity equality"]
    C["Certificate document"] --> W["Bounded shape and rule validation"]
    W --> B
    B --> K["Lean check of nonnegative weights and ordered sum"]
    K --> U["Checked contradiction for the admitted rational interpretation"]
    Q --> S["Separate SMT-LIB comparison"]
    S --> V["External SAT or UNSAT observation"]
```

The query and certificate use independent roles in the diagram. Query identity includes row order even when permuting the rows preserves the set of models. A regenerated certificate for the permuted subject is eligible. A replay from the original subject is refused.

## Fixture observations

The [machine-readable receipt](LINEAR-CERTIFICATE-BINDING-01/evidence.json) contains all 28 expected query documents, certificate documents, outcomes and exact Lean fixture source. It also contains the five separate SMT-LIB comparison inputs. The cases are synthetic and scope evidence behavior, so there is no estimate of support frequency or runtime cost.

| Disposition | Count | Evidence |
| --- | ---: | --- |
| Checked contradiction | 3 | The direct three-row contradiction, a second contradiction using supplied weights `[1, 2, 1]`, and a newly bound certificate for the reversed first query. |
| Refused by checker | 12 | Stale context, changed order or coefficient, changed or unsupported interpretation, short or extra weights, failure to cancel, zero weights, nonnegative upper bound, a fractional model case, and a sign pattern that would admit an invalid certificate against a satisfiable query. |
| Refused by wire decoder | 12 | Unknown rule or profile, duplicate key, wrong numeric type, integer or row budget excess, oversized input, trailing bytes, and truncation. |
| No certificate | 1 | The same contradictory fixture for which the optional comparators report UNSAT. The independent path has no certificate to admit. |

For the negative-multiplier control, the rows are $x \le 0$ and $x \le 1$. The valuation $x=y=0$ satisfies both. If negative multipliers were allowed, `[1, -1]` would falsely appear to cancel the variable and give a negative right side. The checker rejects it. A separate fixture has the model $(x,y)=(1/2,0)$, which checks that the oracle uses the declared rational domain. The nonnegative upper-bound control gives zero on both sides, so cancellation alone is also insufficient.

The runner independently proves the two distinct contradictory formulas without invoking the certificate checker and proves the three explicit model assignments for the satisfiable cases. The pinned Z3 and cvc5 executables both report the same two UNSAT and three SAT verdicts on the separate SMT-LIB QF_LRA transport. Their agreed verdicts supply comparison evidence. They contribute no premise to the Lean certificate theorem. The 23 Lean axiom reports for the generic results, fixture decisions and oracles list only standard Lean axioms.

## Trust and next boundary

The verified verdict concerns the typed research value supplied to [the Lean checker](LINEAR-CERTIFICATE-BINDING-01/LinearCertificate.lean). General correctness of the Python JSON decoder, Python-to-Lean rendering, production VIR correspondence and compiled LLMLang artifact correspondence remain open. The runner stores full wire text and generated Lean source so the fixture handoff can be independently reviewed. The context label tests equality and staleness on a supplied identity. Authenticating it and resolving real dependency closure remain production obligations.

A single checked rule provides a small independent boundary for an eventual arithmetic proof adapter. Choosing to trust a solver verdict alone would admit the proof-withheld case and gives a different evidence class. Supporting a whole CPC or Alethe proof would need checkable rewrites, premise extraction and rule-level scope beyond this combination. Extending the native checker to consume translated solver artifacts requires a proved or independently validated subject correspondence and the existing migration gates. The grouped SMT-07–12 and SMT-20–31 checklist items remain open.

## Reproduction

The experiment baseline is `8e56c4b1868c2d12cc3ea59edb40cf824d22fb34`. Use Linux x86-64, CPython 3.12.14, Lean 4.36.0, Z3 4.13.3 and cvc5 1.4.2. Supply the executable paths and any required dynamic-library search path for the installed Z3 package. The [runner](LINEAR-CERTIFICATE-BINDING-01/check.py) captures the complete tool versions, executable SHA-256 values, model digest, fixture source and axiom reports. Each optional CLI comparison uses a ten-second timeout. Both Python hash seeds reproduced the receipt byte for byte. The diagram was checked against the implementation paths. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/LINEAR-CERTIFICATE-BINDING-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LEAN" "$Z3" "$CVC5" \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```
