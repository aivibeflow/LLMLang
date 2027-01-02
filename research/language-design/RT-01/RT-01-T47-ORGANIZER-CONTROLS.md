# RT-01 T47 — Public rounded-allocation controls

The [T47 assignment](../../../agent-test-tasks/examples/T47-rounded-allocation.md) converts a signed amount by a rational rate, rounds nearest with ties to even, and allocates the signed integer result by weighted shares with recipient-ID tie breaking. The [public organizer key](../../../agent-test-tasks/secret.md#t47-rounded-allocation) tests signed boundaries, wide intermediate arithmetic, zero weights, order independence and the exact rounding helper binding. This replay qualifies those ten controls for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).

The runner republishes the [exact wide arithmetic subject](RT-01-T47-WIDE-ALLOCATION.md). Independent rational arithmetic computes the rounded integer and ranks fractional remainders, breaking equal fractions by ID. The native fixture checks every result field and preserves the input arrays and guard cells. A second actual native subject uses ties away from zero. Its allocator source text is unchanged, while the selected rounding helper and thus the exact call binding differ.

```mermaid
flowchart LR
    Q["Signed amount and exact public rate"] --> R["Round the exact rational amount"]
    R --> A["Allocate integer magnitude by exact remainders and ID"]
    A --> S["Apply the original sign and compare all positions"]
    N["Exact native subject and changed rounding helper"] --> S
```

The flow fixes rounding before allocation. Shares are compared by their original recipient positions. Reversing the caller's order preserves the per-ID shares.

| Organizer rows | Observed result |
| --- | --- |
| T47.01–T47.02 | Positive and negative midpoint totals round to even. The correct recipient IDs win the fractional ties and a zero weight receives zero. |
| T47.03–T47.06 | Signed minimum, wide intermediate weights, overflow rejection without writes, and the admissible negative magnitude of $2^{63}$ agree with the exact oracle. |
| T47.07 | Neighboring values on either side of the midpoint yield the specified total and per-position shares. The zero-weight recipient stays at zero. |
| T47.08 | Rounding first produces shares [2, 0]. The separate calculation with unrounded quotas gives [1, 1]. |
| T47.09 | Both input orders produce the same shares by ID across 64 recipients. The descending vector starts with 33 zeros. |
| T47.10 | On the changed helper the native total is −3 where the reference gives −2. The verified exact helper identity differs, invalidating the old identity match. |

Both optimizations give the same ten dispositions. These are exact native observations for the given cases, with rational oracle calculations. The research identity comparison leaves production proof admission and general correspondence outside this measurement. Sealed-variant results and participant outcomes remain open.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use Linux x86-64, CPython 3.12.14, Rust 1.85.1 and Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The [runner](T47-ORGANIZER-CONTROLS-01/check.py) and [receipt](T47-ORGANIZER-CONTROLS-01/evidence.json) preserve exact source and tool identities, helper bindings and observations. Both hash seeds produce identical receipts. The diagram was inspected against the report and implementation. Hosted rendering was not exercised.

```sh
study=research/language-design/RT-01/T47-ORGANIZER-CONTROLS-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" "$RUSTC" > "$out"
cmp "$study/evidence.json" "$out"
```
