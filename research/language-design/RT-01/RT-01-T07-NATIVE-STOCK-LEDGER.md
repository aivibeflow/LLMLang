# RT-01 — Native stock-ledger qualification for T07

[T07](../../../agent-test-tasks/examples/T07-stock-ledger.md) requires mutable stock state, exact updates on success and an unchanged state on shortage. The [public assignment audit](RT-01-PUBLIC-ASSIGNMENT-PREFLIGHT.md) verifies the published task and its starter description. This experiment supplies an executable, public development fixture on the native LLMLang Toolchain. It addresses the assignment calibration and reference checks in [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).

## Subject and method

The tracked record has four I64 fields. The first three are available, held and sold quantities. The fourth preserves the original total $S$. The candidate transfers between the named categories by mutating an exclusive receiver and returns zero for `OK` or one for `Shortage`. The public domain is $0\le S\le20$ and $1\le q\le20$. The task requires the source quantity to cover the transfer. Every valid transfer subtracts and adds the same quantity, so the total is preserved. The guard preserves nonnegative source stock and a shortage should leave every field unchanged. Conservation alone permits an incorrect transfer to the wrong destination.

```mermaid
flowchart LR
    I["Start with all S units available"] --> E["Enumerate reachable stocks via valid command prefixes"]
    E --> N["Seed each reachable state in a compiled LLMLang record"]
    N --> A["Call each operation for quantities 1 through 20"]
    A --> C["Compare tag and all four fields with independent model"]
    T["Same guarded bodies with a declared invariant"] --> V["Observe the production verifier disposition"]
```

The Python oracle enumerates reachable states by breadth-first traversal from `(S,0,0)`. The native driver also reaches every healthy state through actual candidate calls before using a test-only seeding constructor for the complete one-step checker. A fixture constructor lets the two mutated candidates start from the same reachable states and prevents an earlier faulty transition from contaminating the next observation. Each input is exercised against a native Rust consumer of the actual Toolchain artifact at both optimization settings. This runner models a single product with no replenishment and omits prices, request identifiers and multi-product coordination, which the assignment does not use for this transfer rule.

## Results

All 1,771 states reached by the independent oracle also have successfully replayed native prefixes in the reference. The full matrix has three operations and 20 quantities per state. It contains 106,260 comparisons per implementation and optimization, with 8,855 expected successful transitions and 26,565 shortages for each operation. Both optimization settings yield byte-identical streams for each implementation.

| Implementation | Mismatches per optimization | First disagreement |
| --- | ---: | --- |
| Reference | 0 | Every tag and state matches. |
| Failed hold still debits its source | 26,565 | An empty ledger holding one unit correctly reports shortage with no state change. The mutant reports shortage and leaves available at −1. |
| A successful sale restocks the available pool | 8,855 | From `(0,1,0)`, selling one leaves `(0,0,1)` in the reference. The mutant leaves `(1,0,0)`. |

The six native streams account for 637,560 comparisons. The native fixture packages declare no proof obligations and report `NO_OBLIGATIONS`. A separate package declares a structure invariant for nonnegative stock and conservation, keeps the same guarded operation bodies, and reports `UNSUPPORTED` for the three state operations. The ordinary publication gate returns `VerificationFailed` for that contracted package. This distinction matters when calibrating a formal assignment. Independently checking all concrete states in this domain supplies a bounded reference and two sensitive defect controls. The pinned production verifier does not yet establish the branch-sensitive mutation invariant or the exact per-operation transition contract for this source form.

## Reproduction

Use the locked Toolchain at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.8.1.1`, Rust 1.85.1 and CPython 3.12.14 on Linux x86-64. The [runner](T07-STOCK-LEDGER-01/run.py), [native probe](T07-STOCK-LEDGER-01/drive.rs) and [receipt](T07-STOCK-LEDGER-01/evidence.json) pin the task, exact Toolchain inputs, result counts and first witnesses. The [compressed CSV streams](T07-STOCK-LEDGER-01/generated/) preserve each distinct stream, shared by the two optimization settings when raw bytes agree. Columns are `total, available, held, sold, operation, quantity, tag, new_available, new_held, new_sold, new_total`, with operation codes hold 0, release 1 and sell 2. Hash seeds 37 and 91 reproduce all artifacts. The diagram was inspected against the data flow. Hosted rendering, sealed variants and scored agent trials remain outside this record.

```sh
fixture=research/language-design/RT-01/T07-STOCK-LEDGER-01
out=$(mktemp -d)
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```
