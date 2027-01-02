# RT-33 — I64 scalar correspondence over the full numeric domain

The [finite scalar replay](RT-33-SCALAR-BACKEND-CORRESPONDENCE.md) checked three production lowerings and three source faults on small original contract domains. A range-restricted test can miss a checked overflow at the signed endpoints or a signed quotient error for large negative inputs. This follow-up compares the exact captured Boogie commands with an independently written arithmetic observation across the entire I64 range. It also widens the actual contracts where the three reference functions return normally and checks fresh native builds. This separation matters for [PLAN §1.3.2](../../../PLAN.md#review-and-verification-gates) since verifying a backend formula and measuring its native executions supply different evidence.

## Scope and comparison

The archived captures retain the exact Boogie declarations, contract clauses, body and procedure names that the server supplied to the verifier. For this study the replay keeps the helper definitions, body-local declarations and every body statement. It replaces the narrow original precondition with the full inclusive signed range and supplies an independent postcondition over the result value and error code. For each pair it checks the reference and mutant under their respective expected observations. A separate procedure with a pinned input and a false postcondition yields a counterexample in all six replays. Each mutant is also checked against the reference observation at a known distinguishing input. These extra procedures test that the new assumptions admit concrete calls and that the model distinguishes genuine errors from changes in the proof harness.

```mermaid
flowchart LR
    A["Archived exact Boogie commands"] --> S["Full I64 precondition and independent observation"]
    S --> V["Check six universal obligations and nine negative controls"]
    L["Lean theorem for signed quotient residual"] --> S
    T["Fresh source contracts widened on ordinary workspace path"] --> N["Verify, publish and run native O0 and O3"]
    V --> R["Compare evidence and state the proof boundaries"]
    N --> R
```

For the signed quotient, the observation uses the residual $r = n - 3q$ of dividend $n$ and returned quotient $q$. A nonnegative dividend requires $0 \le r < 3$ and a negative dividend requires $-3 < r \le 0$. The [Lean lemma](SCALAR-WIDE-CORRESPONDENCE-01/Quotient.lean) proves existence and uniqueness of this quotient for every mathematical integer. The Boogie replay checks that the captured implementation returns that quotient or its specified checked error. It does not assume the emitted quotient helper has the intended behavior. On checked overflow the comparison observes the error class and makes no claim about the accompanying value slot.

## Results

| Family | Full I64 Boogie source observations | Explicit distinguishing input | Native inputs per optimization |
| --- | --- | ---: | ---: |
| Asymmetric branch | Both bodies overflow at the lowest and highest I64 values. The two branches otherwise return the specified arithmetic, with the faulty condition changing the result at zero. | 0 | 163 |
| Signed quotient | The reference returns truncation toward zero throughout I64. The mutant uses the shifted dividend and overflows at the highest value. | 2 | 165 |
| Saturating increment | The reference preserves the highest I64 and increments every smaller value. The mutant overflows at the highest value. | 9,223,372,036,854,775,807 | 165 |

Boogie and Z3 verify all six symbolic output observations with an input ranging over $2^{64}$ I64 values. This is a solver check of the universal procedure obligations. The six false-postcondition and three mismatched-reference checks each produce the expected postcondition counterexample. The separate Lean theorem checks the arithmetic specification and records its standard logical axioms.

The fresh Toolchain workspaces admit the full I64 domain for quotient and saturation and omit only the two overflowing endpoints for the asymmetric branch. All three widened references verify and publish. The native matrix contains edges, integers near zero and 128 deterministic spread inputs before filtering. It agrees with the independent integer observations on all 986 calls, comprising the same 493 inputs at each optimization. The native workspaces verify the original arithmetic result clauses on widened success domains. They do not exercise native ABI handling of an overflow return.

The earlier per-input probes kept the original contract preconditions and gave local witnesses. The wider rehosting checks every admissible I64 value of each exact captured body against a mathematical observation, under the pinned verifier and its semantics. It does not prove that a general source translation emits the right commands, that the full contract-refinement renderer is correct, or that every native execution is equivalent to the backend. Those questions require separate source and lowering arguments. This study proposes no draft change.

## Reproduction

Use CPython 3.12.14, the locked Toolchain server at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Rust 1.85.1, Boogie 3.5.5 with .NET 8.0.419, Z3 4.13.3-1 and Lean 4.36.0 on Linux x86-64. The [runner](SCALAR-WIDE-CORRESPONDENCE-01/run.py), [symbolic inputs](SCALAR-WIDE-CORRESPONDENCE-01/generated/) and [receipt](SCALAR-WIDE-CORRESPONDENCE-01/evidence.json) preserve solver dispositions, exact tool and input digests, axioms and all native outcomes. The input generator uses initial state `0x5343414c41525631`, multiplier `6364136223846793005` and increment one modulo $2^{64}$. Two Python hash seeds reproduced the same bytes. There are no timing measurements or sample-based correctness estimates. The Mermaid flow was checked against the replay logic. Hosted rendering was not exercised.

```sh
p=research/formal-verification/RT-33/SCALAR-WIDE-CORRESPONDENCE-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$p/run.py" "$LLMLANG_SERVER" "$BOOGIE" "$Z3" "$LEAN" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$p/evidence.json" "$out/evidence.json"
diff -r "$p/generated" "$out/generated"
```
