# RT-33 — Concrete probes of production scalar Boogie rendering

[PLAN §1.3.2](../../../PLAN.md#132-contract-ir-and-controlled-natural-language-rendering) requires evidence that each backend translation applies to the source-level claim. The [Toolchain verdict replay](../RT-36/RT-36-TOOLCHAIN-VERDICT-REPLAY.md) preserves proof status, conditional boundaries and source-confirmed counterexamples. This experiment captures the actual production scalar verifier's Boogie input and checks the generated body on every legal input for three small source families. It compares exact executable results and independently specified arithmetic, and pairs each source with one fault. It covers a finite production scalar subset.

## What is compared

Use a signed I64 scalar function with a fixed body, public interface and input/return clause. The three functions distinguish the two sides of an asymmetric branch, truncating signed division by three, and a saturating increment near the largest I64. The loopback Toolchain runs its ordinary verification path. A transparent local wrapper saves the exact Boogie text without changing the command operands, and the runner checks the reported source digest and procedure name against the captured bytes. The direct probes preserve the generated body statements and check the captured input requirements. They constrain each input to a single concrete case and supply independently computed expected output or error as the probe's guarantee. The backend checker is the pinned Boogie/Z3 pair, so independence here concerns the source oracle and observed native results. The probe does not introduce a second backend implementation.

```mermaid
flowchart LR
    A["Typed LLMLang source and public contract"] --> T["Toolchain generates exact Boogie body"]
    T --> B["Capture actual verified text and procedure"]
    O["Independent finite value and error oracle"] --> P["Constrain one input and check exact outcome"]
    B --> P
    A --> N["Publish verified reference and call native O0/O3"]
    O --> N
    P --> E["Compare every source, public and native observation"]
    N --> E
```

The source probes expect behavior of the exact body, including faults. The public probes expect the unchanged required result, so failures identify legal inputs at which the source variant violates the public clause. The probes add assertions that every admitted input satisfies the captured preconditions. This prevents an incorrectly narrowed precondition from making a selected input's probe vacuous. The experiment does not prove behavior outside the declared domains or general completeness of the rendered clauses. It does not probe the refinement renderer or a different backend.

| Family | Legal inputs per body | Fault | Failed public probes |
| --- | ---: | --- | ---: |
| Asymmetric branch | 9 | Use `<= 0` for the negative branch | 1 |
| Signed quotient | 19 | Divide `n + 1` instead of `n` | 6 |
| Saturating increment | 5 | Remove the maximum-I64 guard | 1 |

All 66 concrete source probes pass for the generated bodies. The 66 public probes pass for the three reference implementations and reject exactly the eight distinguishing mutant inputs. The ordinary Toolchain verifies and publishes the three references and refuses all three mutants. Independently confirmed source witnesses are input zero with result zero for the branch fault, input two with result one for the quotient fault, and the maximum I64 with an `ArithmeticOverflow` error for the omitted guard. Both native optimization builds match all 33 legal reference inputs, for 66 ABI observations. The overflow case is observed through source witness replay and backend result-error code. The experiment builds native executables from the verified references only.

The source and public verdicts distinguish a wrongly implemented function from faulty rendering. If a concrete backend source probe fails while the native reference and independent arithmetic agree, inspect exact renderer applicability before drawing a proof conclusion. If the generated body and independent reference agree but the public clause is false for a faulty source, report the source-confirmed defect. Extend the approach with signed/numeric and conversion cases before generalizing to all scalar lowering. F64 receipt correspondence, arbitrary stateful translation, logical completeness, and general renderer qualification remain separate. [Verifier status study](../RT-36/RT-36-TOOLCHAIN-VERDICT-REPLAY.md) · [Proof-field applicability](../RT-32/RT-32-PROOF-FIELD-REPLAY.md)

The [full-range follow-up](RT-33-SCALAR-WIDE-CORRESPONDENCE.md) checks the same captured byte-level commands over the entire I64 range and separately widens the verified reference packages for native checks.

## Reproduce

Use the selected Toolchain server at repository revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, CPython 3.12.14, Rust 1.85.1, Boogie 3.5.5, .NET 8.0.419 and Z3 4.13.3-1 on Linux x86-64. The [runner](SCALAR-BACKEND-CORRESPONDENCE-01/run.py), [captured backend sources](SCALAR-BACKEND-CORRESPONDENCE-01/captured/) and [receipt](SCALAR-BACKEND-CORRESPONDENCE-01/evidence.json) retain exact tool, source and result identities. Both Python hash-seed replays reproduce the ledger and all six captured files. These are exact categorical observations. The Mermaid flow was checked against the two actual verification routes. Hosted rendering remains unverified.

```sh
fixture=research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" "$BOOGIE" "$Z3" \
  --captured "$out/captured" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/captured" "$out/captured"
```
