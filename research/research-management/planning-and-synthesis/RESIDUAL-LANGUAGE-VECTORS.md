# Residual language vectors: conversion, presence, resolution and resource budgets

**Study:** `synthesis-specification-space/c2` · **Outcome:** Bounded extension; c2 remains open  
**Baseline:** `3057e584ee90167d2aa3ad9b9bd0ea0306dc16b8` · **Research tree:** `4fa75dd58e31f3bb812bd563f8bb4f81711a5b3e`  
**Protocol:** [RESIDUAL-LANGUAGE-VECTORS-01](RESIDUAL-LANGUAGE-VECTORS-01/preregister.json), published and verified before computation at `86d82f418c471165a4d91f8e28b66e6034a54554`  
**Evidence:** Finite enumeration with distinct oracles; float operation controls use the local CPython binary64 arithmetic. No maintained LLMLang compilation, execution, or adoption.

## Reconciliation and remaining population

The normalized [option matrix](../RESEARCH-OPTION-MATRIX-01.md#3-normalized-decisions) has 59 unique decision rows. The independently parsed roster agrees exactly with the r4 census: six newly bounded there, 14 with related bounded evidence and 39 then not enumerated. These are areas of choice, not 59 atomic alternatives. The r2–r5 specialization evidence and the shared [coverage-wave appendix](SAME-WORKLOAD-ASPECT-COMPOSITION.md#coverage-wave-evidence-and-dependency-matrix) put bounds on individual projections, not independently combinable production feature switches:

| Existing evidence | Scope retained | Boundary not replayed here |
| --- | --- | --- |
| [r2 schedule](SCHEDULE-SPECIFICATION-SPACE.md) | Labelled order subsets, evidence rosters and complete vs scalar observations | No scheduling/order or concurrency extension; logical budget below is single-agent and sequential |
| [r3 archive reuse](ARCHIVE-REUSE-SPECIFICATION.md) | Provisioned and staged archive identity, missing-input refusal and matched binary comparison | No cache, archive, linker or build-policy simulation in these vectors |
| [r4 owned provider](OWNED-PROVIDER-SPECIFICATION-SPACE.md) | Exact provider/transfer/observation joins, plus the frozen normalized census | No provider-authentication, FFI ownership or output equivalence copied into the new declaration resolver |
| [r5 versioned wire](VERSIONED-OWNED-WIRE-SPECIFICATION.md) | Foreign buffer preserves or settles a specific live owner; touches public evolution, exhaustive matching and sum ABI | The new four-state scalar-presence model has no owner or target ABI. Its observation cannot establish relay or settlement. |
| [f1d75c appendix](https://github.com/aivibeflow/LLMLang/commit/f1d75cb0655d1dbc12253dafab40705516642905) | Exact common-subject, target, provider, observation and authority joins; its original 39-row denominator is retained | Neither a narrower relation nor even matching outputs supplies cross-workload or production closure. |

This tranche touches eleven normalized rows, ten of the prior 39. r5 touches three of those 39, one overlapping the new scalar-presence research title. Thus **27 of the original 39 have neither an r5 nor a new scoped join**, while every one of all 59 retains some broader unresolved questions. The [machine-readable coverage and observations](RESIDUAL-LANGUAGE-VECTORS-01/evidence.json) identify all 27 by name and record, for each of the 59, the prior group, exact narrower additions (if any), existing evidence limit and smallest carried test. A row without an observed family is *unresolved*, never declared semantically incompatible or removed from the whole-language space.

## Exact finite constraints and results

Each axis list in the protocol is exhausted at its registered bounds; everything else is unsampled. The binary64 operands were selected as discriminators, not estimated from a real workload. Full-policy equivalence classes compare the exact full observations on all fixed inputs, not just a digest or one scalar. Portable proofs, architecture decisions, type checking and candidate ranking are not claimed. The five tables together contain 11,328 labelled cells across different scopes; their counts must not be treated as one distribution of language programs.

| Family | Checked observations | Constraints, exclusions and counterexample |
| --- | --- | --- |
| INT, 9,306 cells | Three widths (3, 4, 8), signed/unsigned and every input −258…258, independently checked by representable enumeration and bit extraction. Checked conversion meets every exact-or-explicit-overflow demand (3,102/3,102); wrap and saturation meet only their 560 representable cases each. | Preserving low bits does not justify exact numeric conversion. Wrap gives −2 for signed 3-bit −258; globally 2,729 low-bit matches fail the stronger exact-or-overflow demand. The three full-policy vectors are separate. No lexer, arbitrary widths, arithmetic operators, traps or actual target conversion are in scope. |
| F64, 1,458 cells on 729 input triples | Two parenthesizations matched an independently implemented exact rational round-to-nearest-even check at every intermediate on this bounded domain. The two arrangements differ for 152 of 729 matched triples. | For `(1,1,2^53)`, the left grouping yields `2^53+2`, the right `2^53`. Equality is of finite rational observations with signed zero projected out; no FMA/backend, nondefault rounding mode, NaN, infinity, or subnormal claim. |
| PRESENCE, 24 cells | All 24 have the same defaulted read value. Only 16 preserve exact state. Tagged transport with exact matching is the only policy preserving all four states within this fixture; `fallback-zero` yields one scoped equivalence class across three encodings. | Omitted input becomes explicit null through the one-level map, yet both read as zero. A projection may be valid for one demand and fail another. No actual wire implementation, open enum, descriptor, defaults by version or layout validation. |
| RESOLVE, 108 cells | At fixed same-signature A/B exports independent candidate-set and route-table checks agree. Under explicit typing, 16 calls admit, 8 lack type parameters, 8 are ambiguous, 14 miss, and 8 provide unexpected type parameters. The hypothetical inference comparator adds only the eight missing-type calls. | Choosing a qualifier disambiguates module presence, not the generic application itself. `A` absent, `B` generic and no explicit type is rejected by the explicit policy. Applying the inferred arm as real language policy would contradict the pinned ADR-046 call rule; it is a control, not an available option on that accepted profile. No production resolver or other dispatch behavior tested. |
| BUDGET, 432 cells | 144 combinations/policy. All 144 pre-reserve rows end within the budget with no debt, including 36 refusals before acquisition. Body-first ends debt-free on 67 rows; ignoring cleanup on 36. 95 body-complete rows still have a debt. | With body cost 0, cleanup cost 1, budget 0, body-first reports body completion and a live cleanup debt; the pre-reserve policy does not acquire. Refusal is not successful execution. The model has one sequential cleanup, not nested cleanup, concurrency, clocks, general recursion, VM gas or production scheduling. |

```mermaid
flowchart LR
    A["Exact normalized decision row"] --> S["Frozen finite variables and demand"]
    S --> E["Policy enumerator"]
    S --> I["Independent oracle or decision table"]
    E --> J["Compare exact observation"]
    I --> J
    J --> F["Scoped compatibility / concrete counterexample"]
    J --> U["Record unmeasured axes, no architecture adoption"]
```

For numerical comparisons, the bounded low-bits demand, defaulted read and body completion are intentionally weaker than the exact demands. Negative controls demonstrate all three fail to imply their stronger sibling. Two resolutions with different selected routes are not collapsed into an apparent call success. Cross-family interactions such as numeric literal typing under generic inference and cleanup budget under asynchronous scheduling remain genuinely unresolved because these models lack the shared typed subject and execution semantics. The [evidence file](RESIDUAL-LANGUAGE-VECTORS-01/evidence.json) also retains the untouched syntax, text, representation, type-system, control, resource and diagnostic boundaries rather than assuming independence.

## Reproduction and disposition

From the pinned source revision with these scoped study artifacts available, run:

```sh
PYTHONHASHSEED=37 python3 -B research/research-management/planning-and-synthesis/RESIDUAL-LANGUAGE-VECTORS-01/check.py
PYTHONHASHSEED=91 python3 -B research/research-management/planning-and-synthesis/RESIDUAL-LANGUAGE-VECTORS-01/check.py
```

Both seeds generated identical output on CPython 3.12.16. The checker reads only the listed public source files, requires each exact Git blob and verifies the independent oracles, missing coverage, denominator and false-transfer controls. It uses host binary64 only after checking its representation and rounding assumptions. No production compiler, authoring toolchain, native provider, protected corpus or external service was invoked.

Next, consume the 27 precise residual rows in shared typed workloads rather than taking a Cartesian product of unjoined measurements. For example, pin a parsed multi-module fixture that fixes explicit generic binding, literal spelling/parsing and expected numeric-contract outcomes; then cross source and emitted observations on the same input. Until that and the other residual domain work exist, c2 remains open and there is no new candidate recommendation.
