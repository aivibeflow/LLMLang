# RT-00 — English companion to the historical verification coverage matrix

The [bilingual parity review](RT-00-BILINGUAL-COMPANION-PARITY-2026-12-18.md) found that the Russian verification coverage matrix had no English document at the same stem. Unlike the three existing pairs, its technical categories could only be compared indirectly against separate reports. This follow-up supplies an English companion and checks the scope and evidence references against the intact Russian original. It resolves one access gap in [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus).

## Method and findings

The source is frozen at LLMLang revision `dd18b3dadac0822ffd75243567bcbf175dd5c9d8`. The matrix itself evaluates evidence at revision `00d01dd4b972f319eaf8db80a450e74688fade5e`. Translation retains the older evidence cutoff and the distinction between an accepted backend profile, scoped proof or experiment, and a future implementation route. The two versions keep the same coverage matrix, route alternatives, implementation matrix, routing rules and first-stage exit conditions. Subsequent evidence stays linked from this audit so that the two versions refer to the same historical scope.

```mermaid
flowchart LR
    O["Exact Russian matrix at a pinned revision"] --> T["Translate headings, claim scope and routing rules"]
    T --> P["Pair the coverage and backend matrix rows"]
    P --> C["Compare links, literals and diagram edges"]
    C --> E["Publish the English companion at the same evidence cutoff"]
```

The checker pairs 15 coverage rows and seven backend rows, plus the two table headers. It compares the ordered evidence links per row, inline identifiers and the seven edges of the shared diagram. The translation also includes the caption and prose describing the candidate flow. Named proof scopes in the two documents agree, including the full I64 codec domain, seven binary64 min/max models, eight cleanup graphs, eight projected cancellation schedules, and the native computation premises. Both versions keep the solver's verdict, translation correspondence and proof applicability distinct. The checker binds exact document bytes. Prose correspondence reflects this translation review and awaits independent language review.

Two recent results contextualize the historical matrix. The real scalar and F64 reports demonstrate production routes that were described as implementation work at the older cutoff. The pinned-call replay also checks the difference between a source-confirmed failure and an unconfirmed backend witness. These newer studies do not alter the originally described proof assumptions or extend the translation's evidence cutoff. [Production scalar comparison](../../formal-verification/RT-33/RT-33-SCALAR-BACKEND-CORRESPONDENCE.md) · [Production F64 comparison](../../formal-verification/RT-33/RT-33-F64-BACKEND-CORRESPONDENCE.md) · [Pinned I64 calls](../../formal-verification/RT-33/RT-33-I64-CALL-ERROR.md)

## Reproduction

The [English matrix](../../formal-verification/VERIFICATION-COVERAGE.md) and [Russian matrix](../../formal-verification/VERIFICATION-COVERAGE.ru.md) retain their evidence references. The [checker](VERIFICATION-COVERAGE-COMPANION-01/check.py) compares the source with its exact Git object, checks structure and local paths and produces the [receipt](VERIFICATION-COVERAGE-COMPANION-01/evidence.json). Use CPython 3.12.14 and Git 2.56.1. Hash seeds 37 and 91 agree. Mermaid edges and labels were checked in source. Hosted rendering was not exercised, and the original engineering claims were not rerun for this translation.

The historical reproduction reads the exact Russian source at `dd18b3dadac0822ffd75243567bcbf175dd5c9d8` and the English publication at `c1714d7f67d4ed910fe7c538db3ca0a54d557ccf`. The [companion architecture audit](RT-00-COMPANION-ARCHITECTURE.md) checks the current notes separately and reproduces the same historical receipt.

```sh
fixture=research/research-management/RT-00/VERIFICATION-COVERAGE-COMPANION-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" > "$out"
cmp "$fixture/evidence.json" "$out"
```
