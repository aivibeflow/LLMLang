# RT-00 — Technical audit of the fixed 24-document queue

**Research item:** RT-00, [PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules)

**Status:** Completed for the named claims in the 24-document queue

**Outcome:** The archive preserves the selected reports. Their evidence spans distinct classes and offers different levels of reproduction.

**Decision status:** The quality protocol remains proposed. Historical human review fields retain their recorded values.

**Baseline:** `627c70878863b519a358815f8a96ddbae1303136` for review, `9176a0144c43833b77511af6c1c71bdcea6d6797` for current navigation

**Evidence type:** Source review, archived census checks, independent calculation and targeted executable replay, 2026-12-18

## Method and hypotheses

The [root census](../../quality-audit/2026-11-23-root-census-observations.json) selected three strata of eight reports. The [relocation study](RT-00-QUALITY-RULES-QUEUE-RELOCATION-2026-11-24.md) verified their historical identity and found that warning lists could stay equal after a report changed. This audit asks which specific claims can be recovered from the original files, whether their source supports the interpretation, and which quality gates still need work. A divergent fixture result, a source-pointer mismatch or a wrong evidence classification would refute the corresponding finding.

```mermaid
flowchart LR
    Q["Frozen queue: path and blob"] --> A["Read exact archived text"]
    A --> R["Review one material claim and its gates"]
    A --> M["Recompute identities, counts or model outputs"]
    M --> R
    Q --> N["Locate current report for navigation"]
    R --> D["Publish scoped technical dispositions"]
```

The [identity and calculation ledger](QUEUE-AUDIT-2026-12-18/identities.json) independently hashes all 24 archived files, locates all 24 current basenames and identifies 11 byte-identical and 13 changed destinations. Current paths are navigation. The review input is the earlier source. Two independent calculations compare the historical Scenario count predicates and the cache estimate. The [replay receipt](QUEUE-AUDIT-2026-12-18/replay.json) records eight fresh commands and raw outcomes from the archived tree. The replay uses each study's fixtures and their oracles. The calculations and the report inspection check several scopes through independent methods.

## Per-item dispositions

S, R and O refer to the census's scenario, RT and other-root strata. The numeric suffix is the archived selection rank. The five gate cells follow the [protocol order](../QUALITY-REVIEW-PROTOCOL.md#5-quality-gates-and-authority): traceability, inspectable method, evidence classification, adverse evidence, and decision scope. **P** = pass for the named claim, **F** = gap against the gate, **N/A** = inapplicable as explained in the row. The dispositions are source judgments on bounded claims. The full report names, historical blob IDs and current paths are in the identity ledger.

| Item | Material claim and primary evidence | Q1–Q5 | Result and remaining limit |
| --- | --- | --- | --- |
| S1 Durable invocation results | Ten shared/separate SQLite transaction traces distinguish a recoverable commit from a lost result. Experimental. | F / P / P / P / P | Four model tests and native output pass. The report names a prospective SQLite baseline and leaves the original executable source/environment unverified. The fresh SQLite 3.54.0 probe covers the same boundaries on this host. |
| S2 Verification reuse | Cache trust depends on the verifier, configuration, assumptions and semantic closure. Candidate design and prior-art reasoning. | F / P / P / P / P | Altering semantic inputs or proof assumptions without changing the key would discriminate the candidate; no execution or proved cache-soundness claim. The survey's internal references lack exact immutable input IDs. |
| S3 Foreign reservation outcomes | A shared/exclusive role model distinguishes absent, retained and uncertain resources, and supports a bounded native SQLite comparison. Model and experiment. | F / P / P / P / P | Five tests and the writable/read-only backup probes pass. The native error does not observe all outcomes allowed by the uncertain model. Original SQLite library/build identity is incomplete. |
| S4 Numeric semantics | Different overflow, rounding and division policies can change observable results across build profiles. Prior art. | F / P / P / P / P | The fixture lists min/-1, NaNs and overflow as discriminators. Those cases are future LLMLang work; some language references are living sources. |
| S5 Unicode identifiers | Repertoire, normalization and confusable diagnostics are independent choices. Prior art. | F / P / P / P / P | The candidate lexer corpus distinguishes normalization and equality separately. Source references bound specific rules, but the report does not pin all document and compiler versions. No selected lexer or executed corpus. |
| S6 Closure capture | Capture mode, invocation count and lifetime can differ for escaping closures. Prior art. | F / P / P / P / P | The report describes a once-only, move-capture case as a discriminating fixture. Pinned compiler/library versions and an LLMLang run are missing. |
| S7 Typed errors | A closed error set affects caller compatibility when a new variant is added. Prior art and proposed policy. | F / P / P / P / P | The shared API fixture compares wrapping, propagation and public evolution. No exact common implementation or tool freeze accompanies it; the policy remains a candidate. |
| S8 Async cancellation | Cancellation request, observable termination and completed cleanup can occur at different times. Prior art. | F / P / P / P / P | The acquisition/await/cancel/cleanup scenario distinguishes these states. Source versions and a matched runnable comparison remain incomplete. |
| R1 Wasm byte views | 32,400 comparisons on LLVM/lld 19.1.7 and Node agree across O0 and O3 on two bounded operations. Archived experimental claim. | P / P / P / P / P | The matrix gives 2 × 25 × 18 × 18 × 2 comparisons and the host checks output sentinels. Tool invocation and digests are pinned in the report. The exact Linux toolchain was not rerun in this audit. |
| R2 DEP-006 type identity | Changing represented signature types changes selected semantic identities in the finite SPG. Experimental. | P / P / P / P / P | The report supplies mutation examples and SHA-256 inputs. The fresh combined SPG suite corroborates fixture behavior. It does not settle inline versus referenced identity or production scope. |
| R3 RT-03/04 traces | Recursive and small-step evaluators agree on the finite ordered trace fragment, with separate path and resource analyses. Model. | F / P / P / P / P | Thirty cross-profile and differential tests pass. The historical report cites sources but leaves its original execution identity open; the recheck covers two named suites rather than all appended studies. |
| R4 Scenario crosswalk | The 137 broad paths include 136 strict reports and one Stage 0 pilot. Observation. | P / P / P / P / P | Separate set comparison at `3fb0a1ac` recovers the one broad-only file. The missing ordinal does not identify intended content. |
| R5 Canonical merge | Candidate merge admission requires reconstruction from the merged tree's source closure. Research design and linked bounded fixture. | P / P / P / P / P | A warm historical store can hide a missing object. The proposal identifies its unresolved schemas. ADR-014 settles repository responsibilities within its own scope. |
| R6 Content-role triage | Eleven reviewed prototype paths increase recorded role coverage from 242 to 253 out of 289. Source census. | P / P / P / P / P | The role table and totals preserve 36 unreviewed paths. A test file without a run contributes to role coverage only, and the report states this adverse interpretation explicitly. |
| R7 Ordered SPG lowering | A value can remain 5 after event reordering while the trace changes. Finite experimental result. | P / P / P / P / P | Sixteen ordered-lowering and representation tests pass, including the 140-input observation family and negative control. The production LLVM boundary remains outside. |
| R8 Reference workloads | Python and C host references match 34 CLI observations each. Experimental harness calibration. | P / P / P / P / P | Both references pass the fresh 34-case runs. Historical source identity is qualified, and the retained floor-division failure is an in-scope negative control. No LLMLang backend ran. |
| O1 LLVM architecture | LLVM is an optional code generator whose target, runtime and semantic preconditions need explicit validation. Candidate synthesis. | F / P / P / P / P | The proposed pipeline states hazards and compares routes. The report lacks a frozen implementation or external document revision for all its premises. |
| O2 RT-04-01 evidence graph | The audit links native fixtures to runners, CI jobs and artifacts. Source/provenance observation. | P / P / P / P / P | Exact tree and CI records bound the graph. It records a navigation gap and stale suite count. Edges describe evidence routes, not scientific validity for all fixtures. |
| O3 Token efficiency | Compact context and fewer correction loops are plausible cost-saving mechanisms. Hypotheses and advice. | F / F / F / F / P | The note proposes measuring real tokenization, but ranks some ideas without a matched workload or a claim-level result class. No accepted architectural choice follows. |
| O4 Quality rule proposal | The proposed wording can express mixed evidence and scope. Qualitative source review. | F / P / P / F / P | The artifact table localizes format gaps. It neither pins every sampled source blob nor observes reviewer speed/accuracy with a comparison group. |
| O5 Semantic relationships | Partial supersession and companion reports are distinct from exact duplicates. Source census and document judgments. | P / P / P / P / P | The fixed baseline, report pairs and scoped sections support the classifications. The finding of no confirmed contradiction does not certify consistency. |
| O6 November repository audit | The audit reports focused fixes to evidence/status mismatches and test defects. Historical technical observation. | F / F / P / P / P | Reviewed inventory and test excerpts are descriptive. The start tree and complete executable test context remain unavailable from the report alone; full-suite conclusions remain open. |
| O7 Cache speedup estimate | 88.35%, 58.95% and 98.10% estimated avoided work lead to the tabulated conditional speedups. Analytical model. | P / P / P / P / P | Independent exact-fraction calculation matches all 12 cells, including cold-build slowdown. Cost shares and hit fractions are assumptions; no LLMLang performance was measured. |
| O8 Semantic traceability | Stage and prototype roles track cited artifacts across several dated tree snapshots. Source inventory. | P / P / P / P / P | The report names distinct pins, evidence levels and scoped supersession. Path roles and published CI jobs cannot certify every underlying claim. |

## Disagreements and negative results

The warning queue includes strongly bounded reports and weakly scoped notes. R4 originally had ten structural warnings, yet the whole count discrepancy is checkable from a single revision and two predicates. O7's seven warnings do not invalidate its arithmetic. Its assumptions and negative cold-build case carry the interpretation. O3 has deeper gaps: a statement about likely savings cannot become a measured result using heading evidence. R1's documented toolchain and totals are inspectable, even though no exact local LLVM run was available. S1 and S3 have feasible current executions and unresolved original environment provenance at the same time.

The independent crosswalk and cache calculations share the source predicates or model inputs. The source and executable checks do not convert proposals into authorization or broaden runtime correspondence. Keep revisions, per-claim outcomes and affected decisions in review records. A later project-wide rule needs separately recorded approval.

## Reproduction

Run with Git 2.54.0 and Python 3.9 or later for the static checks. The observed replay uses CPython 3.12.12 and Apple Clang 21.0.0 on macOS 27.0.1 arm64. The SQLite library identity is printed by the native probe. Replays retain raw outcomes and exact archived source; timings and library versions can differ.

```sh
study=research/research-management/RT-00/QUEUE-AUDIT-2026-12-18
out=$(mktemp -d)
python3 -B "$study/check.py" > "$out/identities.json"
cmp "$study/identities.json" "$out/identities.json"
python3 -B "$study/check.py" --replay > "$out/replay.json"
```

The audit covers the named claims in these 24 documents. Other claims in the same reports, independent human review, exact Wasm target reproduction and generalization beyond the bounded fixtures remain open. The separate eight-claim handoff has its own review. No specification change follows. Mermaid source was checked without rendering.
