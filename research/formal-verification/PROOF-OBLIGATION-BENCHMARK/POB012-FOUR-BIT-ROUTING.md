# POB-012 signed four-bit checked addition through the ordinary scalar route

- **Registry study:** `contract-corpus-routing`, criterion c3.
- **Experiment:** POB012-FOUR-BIT-ROUTING-01.
- **Baseline:** `4e83e8b1adfdd86ceccb1ecab65e0848e76400a5`.
- **Evidence:** Exact ordinary source, solver inputs, publication result and finite native execution.
- **Decision status:** No arithmetic rule, type or verification-policy change.

## Question and profile

[POB-012](cases/POB-012.json) requires the exact signed four-bit
sum when representable and an overflow outcome otherwise. All 256
pairs of integers from −8 to 7 are in scope. The abstract bench
mutation wraps the value instead of returning overflow. The
[preregistered protocol](POB012-FOUR-BIT-ROUTING-01/protocol.json)
asks whether both the input and outcome transfer to actual ordinary
Toolchain evidence.

The [actual implementation](POB012-FOUR-BIT-ROUTING-01/bodies.json)
takes and returns I64. It widens the computation relative to the
abstract four-bit machine and encodes overflow as 8, outside the
valid result interval. The scoped input sum lies between −16 and
14, so the underlying I64 arithmetic does not overflow. Internally,
the candidate branches on the wide sum and uses the same provided
and public contract. This is a scalar representation of the
abstract overflow outcome rather than a new language type or a
native LLMLang error effect.

| Test | Observed result and independent check |
| --- | --- |
| Inspect exact provided and public contracts and the generated body/refinement input. | The source and all rules match the selected SPG objects. Real Boogie captures retain both signed operand bounds and the disjoint exact-result/overflow predicates in the declared outcome. The ordinary reference verifies both body and public refinement. |
| Compare O0/O3 artifact calls with independent exact integer sum and interval membership. | Both ordinary native artifacts match all 256 pairs. Each returns 192 exact sums and 64 overflow codes. The native artifacts are `unchecked`; the earlier ordinary source gate verified the positive body. |
| Change the body to wrap while retaining the original contracts. | The ordinary verifier rejects body conformance and the first commit refuses. Its source-confirmed witness is ((7,7)), where the mutated body returns −2 instead of the overflow code 8. The independent mathematical wrap oracle disagrees on exactly 64 pairs, 28 positive-overflow and 36 negative-overflow cases. The altered package is never built. |

```mermaid
flowchart LR
    S["Stored exact source and signed operand interval"] --> B["Actual Boogie body and public checks"]
    B --> P["Publish the checked scalar adapter"]
    B --> R["Refuse the wrap body"]
    P --> N["Run native C export at O0 and O3"]
    O["Independent wide sum, interval and wrap oracle"] --> N
    O --> R
```

The captured [reference](POB012-FOUR-BIT-ROUTING-01/captured/reference.bpl)
and [mutant](POB012-FOUR-BIT-ROUTING-01/captured/mutant.bpl) inputs
have body procedures with different branch results and the same
public/provided predicates. Equal public and provider declarations
make refinement hold even when the provided body fails. The
independent oracle computes signed wrapping by a modular integer
formula, while the variant adds or subtracts 16 under its explicit
range tests. This separately checks the mismatch count and the
value in the confirmed source witness.

## Reproduction and limits

Use CPython 3.12.14, the exact prepared server built from
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, and the
[ordinary verifier environment](TOOLCHAIN-ROUTING.md#reproduction-and-result-counts).
The [runner](POB012-FOUR-BIT-ROUTING-01/check.py) pins the
benchmark case, authoring helpers and proof capture. The
[first](POB012-FOUR-BIT-ROUTING-01/raw-37.json) and
[second](POB012-FOUR-BIT-ROUTING-01/raw-91.json) receipts retain
all 512 native observations per replay. The
[comparison](POB012-FOUR-BIT-ROUTING-01/evidence.json) shows that
all solver inputs, signed observations and source verdicts match
across both runs. The complete O3 artifact matches. O0 has a
different whole-file digest at the same size; the cause has not
been isolated.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB012-FOUR-BIT-ROUTING-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$out/captured-$seed" > "$out/$seed.json" || exit 1
  diff -qr "$study/captured" "$out/captured-$seed" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" > "$out/evidence.json"
```

No timings were measured. The native calls provide exhaustive
input coverage for this fixture without proving a general source
translator or native artifact identity. The remaining
[corpus routing families](../../research-management/registry/stage-1.json)
are open. Hosted diagram rendering and separate reviewer sign-off
were outside this run.
