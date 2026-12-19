# RT-33 — Proof applicability after changing an I64 binding

The [I64 refinement comparison](RT-33-I64-PUBLIC-REFINEMENT.md) checks exact production Boogie clauses from isolated workspaces. The [scalar spelling comparison](RT-33-SCALAR-SPELLING-PROOF-REUSE.md) changes bodies and verifier inputs across fresh workspaces in a shared catalog. This experiment tests whether a passing public binding still authorizes publication after the provider changes inside the same workspace. It supplies a production applicability check for [PLAN §1.3.2](../../../PLAN.md#review-and-verification-gates).

## Input and method

The workspace exposes one I64 interface. Its callers may supply $-2 \le n \le 2$ and are promised the successful value $n+1$. Initially it binds an implementation that returns $n+1$ with a provided contract allowing $-3 \le n \le 3$ and promising $n+1$. The runner keeps the public interface and contract identities fixed. It first binds a different body returning $n$ under the same provided contract, then binds the original source expression under a weaker provided guarantee $n \le r \le n+1$. The package retains each unbound implementation until the explicit cleanup. Every binding change supplies the expected previous implementation to the workspace API.

The diagram follows the single workspace from the original binding to restored publication. Labels distinguish binding-level results from the package's disposition where they differ. Repeated previews on the same revision check which successful obligations remain applicable.

```mermaid
flowchart LR
    A["Revision 1: original provider verifies"] --> B["Revision 2: changed body fails"]
    B --> C["Revision 3: weaker guarantee fails"]
    C --> D["Revision 4: original provider passes again"]
    D --> E["Workspace still refuses an invalid unbound body"]
    E --> F["Revision 5: remove experimental implementations"]
    F --> G["Original obligations reused and package publishes"]
```

Each preview identifies the public check using the report's alias-to-binding mapping and counts generator and solver actions in the Toolchain timing journal. These counts cover the workspace. The reused roles refer only to the selected binding. This distinction matters because the Toolchain checks the provided contract of an unbound scalar implementation still present in the draft. Reuse based only on public interface identity would miss a changed provider. A full cold proof on every revision would discard verified work when the original exact binding returns.

## Observations

| Revision and preview | Selected body | Selected refinement | Selected reused roles | Boogie solver runs | Workspace |
| --- | --- | --- | --- | ---: | --- |
| 1, original | Verified | Verified | None | 1 | Verified |
| 1, repeat | Verified | Verified | Body and refinement | 0 | Verified |
| 2, changed body | Error | Verified | None | 1 | Rejected |
| 2, repeat | Error | Verified | Refinement | 1 | Rejected |
| 3, changed provided contract | Verified | Error | None | 1 | Rejected |
| 3, repeat | Verified | Error | Body | 1 | Rejected |
| 4, original binding restored | Verified | Verified | Body and refinement | 1 | Rejected |
| 5, restored and cleaned | Verified | Verified | Body and refinement | 0 | Verified |

The eight previews account for six generated chunks and six solver runs. The new binding with the changed body returns a source-confirmed body-postcondition failure, and the changed guarantee produces a contract-confirmed public guarantee failure. In each repeat the previously successful procedure is reusable while fresh proof search still finds the failed obligation. Committing with the revision from before the first rebind returns `StaleRevision`. Committing the current revision with either incompatible provider returns `VerificationFailed`.

Restoring the original binding reuses its two verified procedures immediately. The package still refuses publication because the invalid experimental body remains checked under its own provided contract. Removing the two unbound experimental implementations recovers the identical Boogie input digest and permits publication with the original implementation. The separate outcomes show that a valid binding preview alone can be insufficient for source-wide publication.

These results cover an ordinary five-revision workspace on one Toolchain profile. The Boogie theorem checks and the source-confirmed failures provide distinct evidence. Applicability with imported providers, transitive assumptions, backend and renderer updates, or stateful and error-bearing contracts requires further work. This experiment makes no proposal to change publication policy.

## Reproduction

Use the exact locked Toolchain from LLMLang `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.8.1.1`, Rust 1.85.1, CPython 3.12.14, Boogie 3.5.5 with .NET 8.0.419 and Z3 4.13.3-1 on Linux x86-64. The [runner](I64-BINDING-REUSE-01/run.py) records the stable report fields and categorical journal counts in [the receipt](I64-BINDING-REUSE-01/evidence.json). Its source changes come from the public refinement fixtures. Hash seeds 37 and 91 reproduced the same receipt. The diagram was checked against the revision sequence and outcome fields. Hosted rendering was not exercised.

```sh
fixture=research/formal-verification/RT-33/I64-BINDING-REUSE-01
out=$(mktemp)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" "$BOOGIE" "$Z3" > "$out"
cmp "$fixture/evidence.json" "$out"
```
