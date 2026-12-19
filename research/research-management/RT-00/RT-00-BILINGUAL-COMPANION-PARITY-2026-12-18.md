# RT-00 — English and Russian research companions

**Research item:** RT-00, [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus)

**Status:** Completed for the three named pairs and their stated review scope

**Outcome:** The concept has a missing section and narrower explicit treatment of missing conformance evidence in Russian. The formal verification overview and feasibility summary preserve the reviewed technical boundaries in both languages.

**Decision status:** No research proposal or specification change adopted

**Baseline:** `9176a0144c43833b77511af6c1c71bdcea6d6797` (main)

**Evidence type:** Bilingual source review and executable structural cross-check, 2026-12-18

## Question and method

The [previous concept audit](RT-00-B-CONCEPT-TRANSLATION-PROOF-BOUNDARY-2026-11-25.md) compared §18A and found that the Russian concept omits the RT-36 proposal. This pass asks whether the three pairs preserve the same scope, assumptions, evidence dispositions and decision status. A missing applicable clause, different obligation strength or an evidence citation to a different artifact can change what a reader should infer.

The [runner](BILINGUAL-COMPANIONS-01/check.py) enumerates the Russian-named research documents from the pinned tree, verifies the file blobs independently from their bytes, and compares section IDs and inline relative link targets for the three same-stem pairs. It ignores headings in fenced examples and reciprocal links between editions. For the feasibility summary, the direction IDs provide a stable comparison across translated headings. The report review reads the prose separately, including negative statements, conditions, and exact subjects. The audit table pairs these findings directly, so a flow diagram would add no evidence relationships.

## Results

| Source | Structural check | Bilingual source finding and decision consequence |
| --- | --- | --- |
| Concept | 85 shared section/stage IDs. English alone has §18A.9 and its RT-36 link. §3.4 is identical English text in both files. | §18A.9 adds the candidate assumptions and evidence lifecycle. The previously recorded §18A.1 and §18A.4 modality differences still apply to these unchanged blobs. In §5.1 English explicitly leaves missing or unsupported evidence unverified. Russian rejects a declared binding or signature as proof, but does not explicitly state the unsupported-evidence disposition. Russian additionally distinguishes the public name, semantic revision, provider binding and external ABI symbol. The core two-check refinement obligation agrees. §6.5 preserves the four identity/layout layers and the diagnostic for infeasible representation. §15.3 preserves the boundary between a formal specification and intent. [English concept](../../language-design/RT-01/LLMLang-CONCEPT.md) · [Russian concept](../../language-design/RT-01/LLMLang-CONCEPT.ru.md) |
| Formal verification overview | 18 shared numbered headings, two aligned appendices, four relative evidence links per edition. | Both editions separate reference semantics, preservation and proof artifacts, preserve the five statuses and their assumptions, and distinguish model proof from native behavior and human intent. The worked examples preserve the bank-transfer rollback discriminator and conditional byte-transfer argument. Both cover unverified conformance in the public-interface appendix and the RT-36 proposal for explicit assumptions. The separate overview thus retains explicit missing-evidence and conditional-proof boundaries for Russian readers. [English overview](../../formal-verification/RT-07/LLMLang-FORMAL-VERIFICATION.md) · [Russian overview](../../formal-verification/RT-07/LLMLang-FORMAL-VERIFICATION.ru.md) |
| Feasibility summary | 38 matching direction IDs with 91 relative link occurrences per edition and equal destination multiplicities. The two diagrams use the same edge structure. | The 38 paired scope/limit paragraphs preserve the proposed profiles, qualifying assumptions and exclusions. For example, RT-12 keeps name-based interface binding separate from implementation identity and public conformance, RT-19 limits atomicity to cooperating readers and the shared protocol, RT-32 retains source correspondence, and RT-37/38 preserve hardware and multicore limits. RT-19's Russian wording literally describes controlled readers and the English describes readers following the protocol. Both constrain the visibility guarantee. [English summary](../LLMLANG-FEASIBILITY-SUMMARY.md) · [Russian summary](../LLMLANG-FEASIBILITY-SUMMARY.ru.md) |
| Verification coverage matrix | Fourth Russian-named document, with no corresponding English file at the same stem. | Its introduction defines a coverage matrix based on RT-33 obligation forms and semantic domains, with scoped evidence and a separate ADR-018 reference. It serves a distinct purpose from the architecture overview. No English counterpart is presumed. [Coverage matrix](../../formal-verification/VERIFICATION-COVERAGE.ru.md) |

The identical §3.4 content is a control showing the difference between technical parity and complete localization. The §5.1 evidence disposition is a control showing why shared headings and bibliography are insufficient to establish clause parity. The Russian verification overview supplies an aligned statement for that evidence boundary, while the concept's exact wording remains separately inspectable. The [machine-readable ledger](BILINGUAL-COMPANIONS-01/evidence.json) retains all source identities and structural results.

## Reproduction and limitations

Run from the repository root with Git 2.54.0 and Python 3.9.6. The output is deterministic, including the independent blob check. The structural method handles numbered headings and inline relative links. It leaves external links, renderer-specific fragments, links declared through reference definitions, and manual judgments outside its measurements.

```sh
study=research/research-management/RT-00/BILINGUAL-COMPANIONS-01
out=$(mktemp)
python3 -B "$study/check.py" > "$out"
cmp "$study/evidence.json" "$out"
```

Concept sections outside the cited reviews and full stylistic localization remain open. The paired feasibility summary is a dated synthesis whose alignment does not attest current implementation capability. For authorization and proof status, consult the exact [architecture decisions](../../../draft/ARCHITECTURE-DECISIONS.md) and evidence scope. A newly indexed Russian companion, changed wording, or missing obligation in a matched section would reopen the relevant finding. This audit records translation differences without changing any target language or specification.
