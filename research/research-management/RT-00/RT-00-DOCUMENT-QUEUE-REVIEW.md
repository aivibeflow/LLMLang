# RT-00 — Technical pass over the 24-document quality queue

- **Research item** — [PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules), separate from the [eight-claim handoff](RT-00-HANDOFF-CLAIM-REVIEW.md).
- **Queue baseline** — `627c70878863b519a358815f8a96ddbae1303136`.
- **Review baseline** — `9176a0144c43833b77511af6c1c71bdcea6d6797`.
- **Status** — One headline or boundary claim reviewed per queued document.
- **Decision status** — Proposed review protocol under evaluation.

## Question and method

Do the cited source passages establish a usable, correctly limited claim even in reports that produce structural warnings? Codex reviewed a principal conclusion or an important scope boundary from each selected document. The [source receipt](DOCUMENT-QUEUE-REVIEW-01/sources.json) gives exact paths, verified Git blob identities, and line spans. Adjacent source fixtures, archived results and underlying counts were checked where they could distinguish interpretations. Existing human review fields were untouched.

The original queue selected eight Scenario reports, eight RT reports and eight other root research documents. The alternative of grading warnings alone would conflate literal headings with evidence defects. An exhaustive technical audit would need all material claims in every current document, including nested reports and documents without warnings. The selected-claim method yields concrete scoped evidence and serves as a pilot for that larger audit. It does not estimate corpus-wide quality or scanner precision.

A result passes a gate only for the claim as scoped here. **P** means pass, **F** means the reviewed support is deficient, **U** means an underlying check remains unreviewed, and **–** means the specific claim is descriptive and a negative experiment is inapplicable as explained. The columns use [Q1–Q5](../QUALITY-REVIEW-PROTOCOL.md#5-quality-gates-and-authority) in order: source traceability, inspectable method, evidence classification, falsifying or negative coverage, and decision boundary. For source comparisons, a scoped negative or contrasting case can satisfy Q4 without executing a compiler. The table conveys the evidence relationships and outcomes directly.

| ID | Document and reviewed result | Gates | Evidence, limit or disagreement |
| --- | --- | --- | --- |
| D01 | Scenario 130, durable invocation results | P P P P P | Local SQLite process exits with a retained key cover receipt recovery and conflicting replay. The SQLite source ID identifies the prospective run. Original identity and cross-service recovery are outside the claim. The handoff check independently matches the prospective ID on this host. |
| D02 | Scenario 04, exact verification-reuse key or checked transfer | P P P P P | Candidate invariant, with explicit distinctions between proposition, scope, implementation and context. Different verifier inputs can change applicability while the semantic subject stays equal. Opt-in proof transfer must establish the relevant relation separately. |
| D03 | Scenario 128, consuming failure in SQLite backup finish | P P P P P | The native observation compares writable and read-only destinations while observing a retired source with a destructor callback. Failure does not imply the handle remains usable. The comparison preserves the reported SQLite 3.46.1 source ID and excludes general reconciliation authority. |
| D04 | Scenario 45, arithmetic overflow comparison | F P P P P | Source comparison distinguishes wrapping, trapping and profile-conditioned checks, and includes minimum signed division as a separate case. Rolling references provide no durable tag for all statements. The proposed numeric discriminator remains pending. |
| D05 | Scenario 52, normalization versus visual confusables | F P P P P | Unicode equivalence and visual similarity are distinct relations. The document includes normalized-spelling and confusable examples and separates compiler grammar from diagnostics. Some language references are rolling, and the proposed fixtures have no pinned multi-language execution. |
| D06 | Scenario 56, capture policy versus escape safety | F P P P P | The escaping borrowed reference and shared mutable capture distinguish lifetime constraints from capture syntax. The source comparison is dated, with rolling editions left insufficient for exact quotation replay. |
| D07 | Scenario 41, widening a public error contract | F P P P P | The supplemental table distinguishes source, binary and behavioral compatibility. Java checked declarations and Go wrapping support different scopes. The referenced versions do not establish all future caller behaviors, and the old-client discriminator is proposed. |
| D08 | Scenario 40, cancellation versus completion | F P P P P | The official API comparison separates cancellation signals, wait/join, and close or flush. A child ignoring cancellation discriminates the policies. Temporal references are dated but not uniformly pinned. |
| D09 | RT-13, LLVM WebAssembly byte-view preservation | P P P P P | Two operations × 25 ordered pairs × 18 × 18 operands gives 16,200 observations per build. Status, sentinel, pointer-offset or byte comparison and slab preservation are explicitly named. Supplied descriptors delimit the claim. No shared-memory or arbitrary-provenance conclusion follows. |
| D10 | DEP-006, exact type dependencies in a bounded SPG | P P P P P | The setup pins the recheck revision and gives 16 SPG tests and 10 ownership-result tests. It reports distinct behavior for order within an event trace versus order of alternative traces. Inline versus referenced contracts and the general hash envelope remain open. |
| D11 | RT-04/03, cross-profile traces and independent evaluation | P P P P P | The model and independently structured small-step evaluator share a finite grammar. The path model intentionally omits the value/feasibility proof. Open-row acceptance is an annotation fixture rather than proof of runtime handler coverage. |
| D12 | RT-00 scenario crosswalk, 137 broader paths versus 136 reports | P P P P P | Independent set construction at `3fb0a1ac8f652cacf21c486b1b0cc26789b2ad2f` reproduced both counts and found the Scenario 130 claim-traceability pilot as the only broad-only entry. This leaves Scenario 16's identity unknown. |
| D13 | RT-24, repository-wide merge consistency proposal | P P P P P | The proposed contract demands typed semantic admission beyond Git cleanliness and explicitly keeps decisions about encoding open. MERGE-01 in the separate handoff provides a tested example of its stronger false implication. |
| D14 | RT-00 content-role triage, 242 → 253 of 289 | P P P – P | The three role-table deltas sum to eleven. The 36 unresolved paths reflect that historical snapshot. Those role classifications make no new execution claim. |
| D15 | RT-09, ordered SPG lowering | P P P P P | Two arithmetic forms × two call modes × five constants × seven inputs yields the documented 140 comparisons. Event reversal keeps the arithmetic result and invalidates the trace. Exact replay covers Python lowering and execution, with machine code outside scope. |
| D16 | RT-01, CLI host-reference calibration | F P P P P | The input specifications and publication runner snapshot are identifiable, but the initial runner's exact execution identity is absent. Later CI retests the references at 34/34 each, with the historical floor-division witness still preserved. This is host reference calibration. |
| D17 | LLVM backend architecture, proposal | P P P P P | The document gives alternatives and separates IR well-formedness from contract preservation, including overflow and poison hazards. The proposed division of lowering and validation responsibilities has no general proof claim. |
| D18 | RT-04-01 family evidence graph | P P P P P | The report explicitly distinguishes Required CI discovery from native workflows, a mismatched distro SQLite run, and later pinned native and LLVM jobs. Family role and workflow links do not qualify every source file or establish general ownership semantics. |
| D19 | Token efficiency, proposed context reduction | F F P F P | Guidance motivates compact contexts but lacks a baseline model, fixed task mix, measured token counts, and a comparative negative control. Its caution that compact text can tokenize poorly prevents converting the proposal into an observed advantage. |
| D20 | Research quality rules, warning-first pilot proposal | P P P P P | The method separates evidence classes and explicit authority, with source and test limitations retained. Its examples justify trial use within the corpus and provide no adoption or effect-size result. |
| D21 | Scenario relationship review, bounded supersession | P P P P P | The first pass compares candidate pairs and exact blobs. Scenarios 35, 39 and 97 share cleanup and ownership but answer three different questions. The first pass leaves corpus-wide contradiction and semantic orphan classification open. |
| D22 | Repository audit, focused reconstructed suite | F F P P P | 53 discovered is consistent with 52 passes plus one real-Z3 skip. The source was reconstructed without an exact checkout and the report does not provide complete runner and input identities. It explicitly limits its scope and preserves the missing integration result. |
| D23 | Compilation cache estimate, sequential cost model | P P P P P | Avoided work R and overhead O give break-even exactly at R = O. The cost shares are assumptions. A hit with incomplete dependency closure is a correctness defect outside the model, and parallel critical paths can change wall-clock benefit. |
| D24 | Semantic traceability history, family-level evidence boundary | P P P – P | Retained native and Logos run IDs establish separately named evidence slices. Their reuse depends on exact source correspondence. The report's taxonomy counts and proposed ADR status are dated historical entries. Its mapping conclusion does not claim semantic validation. |

## Quality-rule disposition

All 24 historical queue entries had structural warnings. A report can pass the scoped technical gates despite a warning. D09 and D15 provide complete commands and bounds without requiring a particular heading template. True gaps also occur among reports with superficially similar warnings. D16 has recoverable publication bytes but no exact original runner identity. D19's token-efficiency assertion is proposed and needs measurements. D22's exact historical source and executable environment remain incomplete.

The restricted sample does not measure false negatives. An unflagged report may still combine an incorrect claim and a plausible structure. Keep warning-only checks as navigation for reviewers, retain explicit source, target and command metadata for empirical claims, and bind proposed specification changes to a specific claim and its counterexample. Run design approval as a separately authorized project process. The per-claim material map across the whole pinned corpus remains necessary before synthesis.

## Reproduction and limits

Use a full Git checkout with the pinned objects, Git 2.56.1 and CPython 3.12.14. The script independently computes each Git object digest from the raw bytes and compares it to the queue selection. Its output does not assign gate verdicts. Reconstruct the scope comparison by reading the cited ranges and the probes discussed above. Original experiment and external source availability vary per item.

```sh
fixture=research/research-management/RT-00/DOCUMENT-QUEUE-REVIEW-01
out=$(mktemp -d "$PWD/.rt00-queue.XXXXXX")
python3 -B "$fixture/sources.py" > "$out/sources.json"
cmp "$fixture/sources.json" "$out/sources.json"
```

The two-detector crosswalk result can be repeated by enumerating `git ls-tree -r --name-only 3fb0a1ac8f652cacf21c486b1b0cc26789b2ad2f -- research/` and comparing a case-insensitive occurrence of `SCENARIO-` followed by digits with the stricter root prefix `research/RESEARCH-SCENARIO-` followed by digits. Other numerical checks in the table use the reported counts and fixture input products. No human outcomes were collected and no rule was adopted.
