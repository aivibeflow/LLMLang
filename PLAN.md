# LLMLang Research and Development Plan

The [study registry](research/research-management/registry/README.md) tracks goals,
criteria and reports by stable ID. Each checklist row links to its record.
[Results by study](RESEARCH.md#study-reports-by-id) include partial evidence.
The archived CLI delivery checklist and the synthesis deliverables have their
own records. Counts include work of different sizes and scopes.

## 1. Plan scope

Agents can complete the research programme through the final compatibility audit and recommendations without recruiting participants, requesting decisions or waiting for approval. Start with the [research index](research/README.md), check the [research register](RESEARCH.md) and current [architecture decisions](draft/ARCHITECTURE-DECISIONS.md), then pick the remaining question in the relevant stage. An open issue can describe work already covered by an accepted decision or an experiment.

Use the [ADR crosswalk](research/research-management/ACCEPTED-ADR-RESEARCH-BASELINE.md) as a dated guide. Respect each accepted decision within its stated scope. Investigate gaps and record any proposed change as a question for the project. This plan gives agents no authority to adopt a design, edit the specification to implement a recommendation, approve evidence on behalf of someone else or authorize a release.

The stages express dependencies. Work in parallel on independent questions. When another study needs a choice that has no accepted answer yet, run the relevant alternatives under explicit assumptions and carry the differences into synthesis. Use [§2](#autonomous-research) for research completion even where an older issue, study or linked implementation plan calls for a decision or a participant.

### Implementation plans

[Package migration support](draft/adr/079-release-only-package-migration.md)
applies to all plans. Support package migration only between released
versions. Build current development packages with the current toolchain.
Agents adapt minor format differences in the same change and revalidate
affected dependencies. Earlier development revisions require no legacy
build, migration path or CI matrix. Archived evidence and focused codec
fixtures do not extend support.

| Work | Scope and handoff |
| --- | --- |
| [Unified imports and identity](plan-adr.md) | U001–U149 track the adoption of ADR-073/074/075 and the separate ADR-080 word types and size spelling. Check the profile before using a new identity or replay rule. |
| [Structures](plan-classes.md) | C01–C08 cover types, ordinary functions and invariants. C11 checks the integrated examples. |
| [Threads](plan-threads.md) and [libc](plan-libc.md) | T06 and T11 supply the in-process runtime. L04 and L06 consume it before cross-library checks. L07 feeds T15. T16a–c are optional. |
| [Synchronous I/O and cleanup](plan-stdlib-io.md) | IO01–IO06 check file behavior, IO07–IO08 check cleanup and IO09 adds coroutine constraints. |
| [Bootstrap](plan-bootstrap.md) | B0–B5 distinguish the seed, independent rebuilds, full release and server. |
| [Verifier soundness](plan-verification.md) | The proposed sequence starts with the ordinary server’s decision for a small fragment and connects source guarantees to independent system and binary proofs. |
| [Dafny parity](plan-dafny.md) and [Lean](plan-lean.md) | D00–D08 define the shared corpus. LEAN-00–06 begin with the P01 specification and executable fixture. |
| [TLA+](plan-tla.md) | TLA-01–05 check the model, implementation correspondence and trace evidence alongside T15. |

Read each task's scope in its numbered section. The register gives its
direct prerequisites for acceptance, applicable ADR numbers, edition or
target profile, positive case, negative control, evidence and remaining work.
A dash means no entry. The local section describes conditional checks such
as suspension or a particular ABI. A scoped edge such as `D05:P01`
requires only that deliverable. `LL-020` names the production decision below.
For libc, L01–L07 map to steps 1–7. The unified plan retains its numbered
audit table and evidence vocabulary. Prefix those numbers with U across plans.

Use `planned` for outstanding work, `ready` when prerequisites are met,
`in_progress` for active work, `blocked` with the missing input in Remaining,
and `partial` for bounded evidence with open criteria. Use `done` only with
reproducible evidence for the declared scope, including the negative case,
and no remaining work. Cite the revision, commands and observed results
in the task section or a linked report. Keep historical results scoped to
their original inputs. These implementation states are separate from the
research vocabulary below. Run `python3 tools/check_plans.py` after edits.

The following proposed plans connect contribution checks to broad distribution. Begin contract experiments during bootstrap. The release decision requires both self-hosted components and independent checks of their contracts.

| Plan | Deliverable |
| --- | --- |
| [Contract quality](plan-contract-quality.md) | CQ01–CQ07 cover requirement fidelity, completeness, mutation controls, independent author and auditor studies and coverage of critical contributions. |
| [Self-hosted SAT/SMT](plan-smt.md) | SMT-01–40 cover independent checking, native search and theory modules, integration, measured parity and independently justified bootstrap. |
| [Trusted toolchain](plan-trusted-toolchain.md) | TT01–TT07 protect the checker and independently qualify the compiler, the native server and release recovery. |
| [Adoption](plan-adoption.md) | A01–A09 progress from experiments and limited trials to independent evidence and a decision on broad distribution. |

#### Verifier soundness register

The [verification plan](plan-verification.md#3-compose-the-proofs) defines
the arguments and failure controls for V1–V7. These tasks address the
first checked fragment. The two proof chains can proceed in parallel
against a fixed typed query interface.

| ID | Status | Depends on | ADRs | Edition / profile | Acceptance | Negative control | Evidence | Remaining |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| V1 | planned | - | 082 | Source and contract | Reconcile parser and independent decoder | Reject a substituted contract | - | Prove resolution preserves meaning |
| V2 | planned | V1 | 082 | Typed verification IR | Simulate all source behaviors including faults | Detect a lost error tag | - | Prove lowering simulation |
| V3 | planned | V2 | 082 | Condition generation | Prove path coverage and safety | Detect a deleted overflow path | - | Prove generator soundness |
| V4 | planned | - | 083 | Typed solver queries | Prove exact encoding and polarity | Reject an extra premise | - | Prove query correspondence |
| V5 | planned | V4 | 083 | Certificate checking | Check proof rules against the exact query | Reject an unrelated certificate | - | Prove checker soundness |
| V6 | planned | V1, V2, V3, V4, V5 | 082, 083 | Server admission | Bind every obligation and assumption to the same subject | Reject stale evidence and preserve the active package | - | Derive premises from admission |
| V7 | planned | V6 | 082, 083 | Lean composition | Derive the source theorem and audit axioms | Replay a refusal on a clean checkout | - | Establish executable or validator correspondence |

## 2. Status vocabulary

Track the investigation, strength of its evidence and decision status separately. Preserve the status of historical runs.

- **Not started** or **In progress** — an investigation has no substantial results yet or still has executable work.
- **Researched**, **Prototyped** or **Partially validated** — analysis, a working experiment or limited validation exists. Report the exact scope.
- **[Completed for current scope](research/research-management/RESEARCH-TAXONOMY.md#3-required-research-artifact)** — the report meets the checklist below for the declared scope. Include the outcome, even when it is negative, conditional or inconclusive.
- **Decision pending** — [§9.1](#open-design-questions) carries an unanswered architecture question. This can coexist with completed research.
- **Accepted** — cite the separate, explicit decision and the scope it covers. A completed study or a merged report cannot confer this status.

### Autonomous research

Start with the linked study ID and agree on its tests before running the study.
Record separate evidence for every completed criterion. Retain unmet tests in
the registry and keep the item open. Use the [registry instructions](research/research-management/registry/README.md)
to publish new evidence without overwriting concurrent work. Publish the
protocol, inputs, controls and budget in a reachable commit before measuring.
For held-out trials publish the development selection separately before
evaluation. Check each actual budget against a known valid completion.
Recompute acceptance and paired uncertainty from the raw attempts, including
failures and retries. Keep an exploratory result open when chronology,
independent checks or required measurements cannot be established.

For each question, use the [report template](research/templates/REPORT-TEMPLATE.md) or an equivalent section in the relevant study. A research task is complete when an agent can check every item below.

1. **Define the test.** Pin the source revision, RT or LL identifier, applicable decisions, scope, alternatives, comparison criteria and a result that could disprove the hypothesis. State what earlier work already establishes.
2. **Do the work.** Run the feasible comparisons and negative controls. Preserve commands, inputs, versions, raw results, failures, bounds and assumptions. For source or proof studies supply the exact references and checkable reasoning. Fix recoverable setup problems and retry.
3. **Check the result.** Have a separate agent reconstruct the claim from the pinned inputs, or use an independently derived oracle, proof or counterexample. Record the method, shared dependencies, disagreements and resolution. A repeat with the same code checks reproducibility only. If a disagreement survives a targeted check, report both outcomes and narrow the conclusion.
4. **Account for every criterion.** Link evidence for each finding. Where an external input is unavailable, perform the alternative in [§8.3](#external-evidence-and-approval-dependencies), record the failed or unavailable check, and supply a runnable follow-up with expected observations. Leave the unsupported claim explicitly unmeasured or conditional. Missing data alone cannot close an investigation while a relevant technical check is feasible.
5. **Publish the result in the repository.** Report the strongest supported conclusion, alternatives, costs, risks, confidence and what would change the recommendation. Link the report from the relevant index and [RESEARCH.md](RESEARCH.md). Update affected dependencies and leave any architecture questions in [§9.1](#open-design-questions). Continue to the next task.

Use all stage criteria to test the relevant claims. Record each result as met, failed, conditional or unmeasured with a reason and evidence. A negative finding can finish the study while the corresponding implementation fails its acceptance test. A participant study without observations supplies no human outcome. Keep product approval, operational authorization, physical conformance and release qualification separate even after every study is complete.

## 3. Stage overview

The last column describes what goes into synthesis. Use the detailed tests in each stage to establish which claims hold. Keep unmet implementation and release conditions visible in the report.

| Stage | Name | Evidence for synthesis |
|---|---|---|
| 0 | Research inventory and evidence hygiene | Indexed corpus, technical review outcomes, claim provenance and reproduction gaps |
| 1 | Semantic foundation and identity | Compared SPG representations, identity boundaries and contract relations, with consequences for callers |
| 2 | Formal semantics and verification foundation | Reference semantics, replayable proof attempts, counterexamples and exact trust boundaries |
| 3 | Dependency graph, incremental computation and cache | Change tests for dependency completeness, invalidation and unsafe reuse |
| 4 | Semantic storage, versioning and Git integration | Identity and conflict comparisons on recorded histories, reconstruction and recovery tests, deferred integration work |
| 5 | Types, execution model, runtime and POSIX | Reference and target traces for a typed subset, including errors and unsupported cases |
| 6 | Translation, backends and optimization | Two backend paths compared against the same reference, with discrepancies and coverage limits |
| 5–6 | RT-37 firmware and RT-38 kernels | Firmware before kernel, with separate model, emulator and hardware findings |
| 5–7 | Native interoperability and bidirectional FFI | Import and export results, assumptions and missing evidence for each target in §6.6 |
| 7 | Scale, ecosystem, collaboration and adoption | Workload measurements, recovery and trust tests, agent results and limits on adoption claims |

---

# Stage 0 — Research inventory and evidence hygiene

[Research results](RESEARCH.md#stage-0--research-inventory-and-evidence-hygiene)

**Order:** first; can run alongside maintenance of existing prototypes.  
**Purpose:** establish what the current research corpus actually proves and what remains open.

### 0.1 Reconcile the research corpus

**Estimated research complexity:** **2/10** — repository-wide inventory, duplicate/orphan audit, traceability, and reproducibility checks.

The [plan-baseline inventory and provenance report](research/research-management/RT-00/RT-00-CURRENT-PLAN-BASELINE.md) pins the exact corpus, records the current Scenario 16 search, and rechecks the historical publication cohort. Its remaining evidence limits apply to the criteria below.

- [x] Rebuild the inventory from a pinned Git tree. Check duplicate and superseded material, missing links, contradictions, translation parity, external URLs and upstream snapshot completeness. Identify the revision and the claims affected by each discrepancy or inaccessible source. The [changed-role queue replay](research/research-management/RT-00/RT-00-CHANGED-ROLE-QUEUE-REPLAY.md) resolves the original 24 deferred role records and verifies eight later stale manifest identities at a frozen checkpoint. The [verification archive route audit](research/research-management/RT-00/RT-00-VERIFICATION-ARCHIVE-ROUTES.md) records 32 public package header observations and exact shared tool identities across selected receipts. See the [pinned inventory and scoped discrepancy review](research/research-management/RT-00/RT-00-CORPUS-RECONCILIATION-2026-12-18.md). The [bilingual companion review](research/research-management/RT-00/RT-00-BILINGUAL-COMPANION-PARITY-2026-12-18.md) compares all three named pairs at the pinned tree. The [corpus citation audit](research/research-management/RT-00/RT-00-CORPUS-CITATION-REACHABILITY.md) indexes 1,205 distinct HTTP(S) targets, repairs two source references and records endpoints the current host could not validate. The [relationship replay](research/research-management/RT-00/RT-00-RELATIONSHIP-DELTA-REVIEW.md) compares 683 candidates at the research branch pin, corrects a stale ADR-014 status and links three detached items. The [branch inventory and concept review](research/research-management/RT-00/RT-00-BRANCH-INVENTORY-AND-CONCEPT-REVIEW.md) verifies 4,676 artifact identities and reviews all 85 shared concept sections. The [ADR status review](research/research-management/RT-00/RT-00-ADR-STATUS-REFERENCES.md) records 19 scoped occurrences, updates six references and replays the recovered RT-19 baseline. The [baseline pin audit](research/research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md) resolves 133 distinct metadata pins, repairs the RT-11 reference and replays the RT-11 and RT-24 publications. The [identity corpus review](research/research-management/RT-00/RT-00-IDENTITY-CORPUS-BOUNDARY.md) adjudicates 16 presentation and identity references against the accepted design and the measured scalar profile. The [ADR authority wording screen](research/research-management/RT-00/RT-00-ADR-AUTHORITY-SCREEN.md) reviews 28 explicit cues from the pinned research tree and repairs five references. The [latest pinned inventory](research/research-management/RT-00/RT-00-BRANCH-INVENTORY-AND-CONCEPT-REVIEW.md#latest-checkpoint-and-repeated-proof-inputs) verifies 4,904 artifacts and resolves the added exact repetition through direct replay of four I64 procedure obligations. The [MCP schema follow-up](research/research-management/RT-00/RT-00-MCP-SCHEMA-PORTABILITY.md) checks the exact snapshot with two draft 2020-12 validators and distinguishes its named request checks from an older negotiated Toolchain request. The [REAPI import follow-up](research/research-management/RT-00/RT-00-REAPI-IMPORT-CLOSURE.md) compiles the exact copied source through 14 upstream-locked imports and checks all 23 resulting dependency edges. The [English verification coverage companion](research/research-management/RT-00/RT-00-VERIFICATION-COVERAGE-COMPANION.md) matches all 22 substantive rows, the original evidence links and the candidate routing diagram of the previously unpaired Russian matrix. The [continuation relationship review](research/research-management/RT-00/RT-00-RELATIONSHIP-CONTINUATION-REVIEW.md) records 97 added candidate pairs, assesses seven and verifies four known missed links. The [relationship cue comparison](research/research-management/RT-00/RT-00-RELATIONSHIP-CUE-EXTENSION.md) tests three cumulative rules and records the review burden of recovering four known predecessor links. The [local link and anchor replay](research/research-management/RT-00/RT-00-LATEST-LINK-ANCHOR-REPLAY.md) checks all 13,990 occurrences in its pinned document set and repairs two stale headings. Its [T26 checkpoint](research/research-management/RT-00/RT-00-LATEST-LINK-ANCHOR-REPLAY.md#t26-checkpoint) checks 14,223 occurrences with zero first-party errors. The [external citation continuation](research/research-management/RT-00/RT-00-CITATION-CONTINUATION.md) checks 31 new request URLs and verifies the exact Git blob for each of four replacements. The [T69 inventory](research/research-management/RT-00/RT-00-BRANCH-INVENTORY-AND-CONCEPT-REVIEW.md#t69-checkpoint) verifies 5,364 tracked artifacts, compares the four added duplicate groups and records zero first-party offline anchor errors in the separate scan. The [wording overlap review](research/research-management/RT-00/RT-00-TEXT-OVERLAP.md) compares 997,578 eligible pairs, reviews all ten selected relationships and replays two exact companion prototype suites. The [MCP fragment follow-up](research/research-management/RT-00/RT-00-PINNED-SNAPSHOT-ROUTES-2026-11-25.md#rendered-mcp-fragment-follow-up) checks the unresolved underscore anchor in two available renderings and records the blocked official site request. Corpus-wide semantic review remains open. The [direct document navigation audit](research/research-management/RT-00/RT-00-DOCUMENT-NAVIGATION-CLOSURE.md) verifies explicit linked reachability for all 1,495 pinned documents after adding 65 thematic and snapshot index links. The [verification citation delta](research/research-management/RT-00/RT-00-VERIFICATION-CITATION-DELTA.md) checks 22 added request URLs and pins five public source alternatives for transport-failed routes. The [companion architecture audit](research/research-management/RT-00/RT-00-COMPANION-ARCHITECTURE.md) checks all four named pairs, aligns current verification decision notes and replays the historical matrix receipt. The [streamed inventory checkpoint](research/research-management/RT-00/RT-00-STREAMED-INVENTORY-CHECKPOINT.md) verifies 5,770 artifacts and explicit-link reachability for all 1,536 documents at the pinned revision. The [PC99 report relationship audit](research/research-management/RT-00/RT-00-PC99-REPORT-RELATIONSHIPS.md) distinguishes the compact QEMU and padded Bochs boot modules while confirming both kernel identities. The [supersession and contradiction audit](research/research-management/RT-00/RT-00-CORPUS-SUPERSESSION-CONTRADICTION.md) screens 1,544 documents and records adjudication and unresolved candidate links separately. The [plan authority relationship audit](research/research-management/RT-00/RT-00-PLAN-AUTHORITY-RELATIONSHIPS.md) adjudicates 26 of the previously queued strong-cue pairs and retains the remaining 112. The [runtime gate relationship audit](research/research-management/RT-00/RT-00-RUNTIME-GATE-RELATIONSHIPS.md) reviews 29 more strong-cue pairs and independently replays both historical RT-04 test cohorts. The [full pinned artifact roster](research/research-management/RT-00/RT-00-FULL-CORPUS-INVENTORY.md) materializes and verifies the byte identities of all 5,928 tracked research paths at its checkpoint. The [verification boundary audit](research/research-management/RT-00/RT-00-VERIFICATION-BOUNDARY-RELATIONSHIPS.md) adjudicates 51 more pairs, replays the historical process fixture and distinguishes checked source correspondence from checker and acceptance gates. The [final strong-cue tranche](research/research-management/RT-00/RT-00-STRONG-CUE-QUEUE-CLOSURE.md) completes the 32 remaining exact priority pairs and retains the unbound and adjacency-only work. The [scenario adjacency audit](research/research-management/RT-00/RT-00-SCENARIO-ADJACENCY.md) adjudicates 83 frozen scenario-bearing adjacency pairs and retains 411 other adjacency pairs. The [unbound cue recovery](research/research-management/RT-00/RT-00-UNBOUND-CUE-RECOVERY.md) revalidates all 379 source blocks and adjudicates eight uniquely recovered references. The [Toolchain adjacency review](research/research-management/RT-00/RT-00-TOOLCHAIN-ADJACENCY.md) adjudicates 18 more exact relationships and independently reconstructs edit-order preservation and cache-count observations. The 393 other adjacency pairs remain outside its cohort. The [final semantic cue review](research/research-management/RT-00/RT-00-SEMANTIC-CUE-REVIEW.md) checks the 32 exact pairs and 222 complementary cue blocks, completing c4. The [scoped attribution replay](research/research-management/RT-00/RT-00-ATTRIBUTION-DISCREPANCY.md) identifies three historical link-run contexts and distinguishes two QF_LIA decoder wire revisions. Citation, upstream and other discrepancy tracking stays open under c5. The [omitted snapshot target replay](research/research-management/RT-00/RT-00-OMITTED-SNAPSHOT-TARGETS.md) pins all 38 missing relative occurrences in the OCI and Alive2 cohort and rechecks the referenced OCI anchors. The [external citation backlog](research/research-management/RT-00/RT-00-CURRENT-CITATION-BACKLOG.md) binds 59 new targets to affected text, records four transport failures and checks references to five historical source replacements. The [historical citation reconciliation](research/research-management/RT-00/RT-00-CITATION-HISTORICAL-BACKLOG.md) maps all 1,308 current rendered request URLs to four dated observations and preserves affected sources after moves or edits. The [Actions artifact provenance review](research/research-management/RT-00/RT-00-CITATION-ACTIONS-ARTIFACTS.md) checks the exact run association and current metadata for all 31 cited artifact redirects in the defined cohort. The [Actions archive byte replay](research/research-management/RT-00/RT-00-CITATION-ACTIONS-ARCHIVE-BYTES.md) verifies exact digests for the 31 cited archives through the connector file handoff after the CLI route fails. The [language-design adjacency review](research/research-management/RT-00/RT-00-LANGUAGE-ADJACENCY.md) binds 24 residual references to original and current source and independently recomputes exact T41 read and T51 receipt claims. The [bilingual execution assurance review](research/research-management/RT-00/RT-00-BILINGUAL-EXECUTION-ASSURANCE.md) checks all eleven section slices in concept §§14–17, including two modality differences and the scope of later verification decisions. The [Outstanding corpus discrepancy ledger](research/research-management/RT-00/RT-00-CORPUS-C5-LEDGER.md) accounts for the exact report inventory, citation acquisition and recorded external gaps and joins three historical scan artifacts. Remaining scope is recorded by revision. The [first E scan recovery](research/research-management/RT-00/RT-00-E-EXACT-SCAN-RECOVERY.md) verifies the missing exact archive and replays all 82 error coordinates and 1,167 exclusions at the pinned historical tree.
  The [RT-13 remaining adjacency audit](research/research-management/RT-00/RT-00-RT13-ADJACENCY.md) rechecks twelve exact relations in the prior queue and retains 357 unmatched positions.
  The [RT-07 adjacency audit](research/research-management/RT-00/RT-00-RT07-ADJACENCY.md) rechecks seventeen exact historical relationships and refines the Logos proof-availability boundary.
  The [RT-05 adjacency audit](research/research-management/RT-00/RT-00-RT05-ADJACENCY.md) independently compares eleven historical relationships and preserves the remaining queue.
  The [RT-12 adjacency audit](research/research-management/RT-00/RT-00-RT12-ADJACENCY.md) checked seven relationships and identified a gap in the provenance of archived scale timings.
  The [residual adjacency audit](research/research-management/RT-00/RT-00-RESIDUAL-ADJACENCY-BATCH.md) confirms all 308 endpoints remain reachable, with 116 changed contexts needing reread.
  The [first semantic tranche](research/research-management/RT-00/RT-00-RESIDUAL-ADJACENCY-SEMANTIC-TRANCHE.md) adjudicates 47 of those relationships, leaving 275 for semantic review.
  The [index and provenance tranche](research/research-management/RT-00/RT-00-INDEX-AND-PROVENANCE-RELATIONSHIPS.md) adjudicates 48 more relations and independently checks the archived role-tuple partition; 227 relations still need review.
  The [cross-study scope tranche](research/research-management/RT-00/RT-00-RESIDUAL-CROSS-STUDY-SCOPE.md) adjudicates 151 more relationships, leaving 76, and independently recounts archived F64 observations without treating them as a new run.
  The [final adjacency handoff](research/research-management/RT-00/RT-00-FINAL-RESIDUAL-C5-HANDOFF.md) accounts for 329 relationships with 327 scoped dispositions and two unrecovered organizer pointers.
  The [targeted public-source review](research/research-management/RT-00/RT-00-C5-RESIDUAL-SOURCE-REVIEW.md) recovers two original Lean logs and records remaining citation, bilingual, provenance and restricted-source limits.
  The [frozen discrepancy register](research/research-management/RT-00/RT-00-C5-CITATION-CLAIM-REGISTER.md) records 726 gap requests against 1,170 exact local occurrences and cross-references the remaining named translation, coverage and custody gaps. Recording does not recover the sources or validate the affected claims.
  [Study `corpus-reconciliation`](research/research-management/registry/stage-0.json)
- [x] Search available history, references and archives for [Scenario 16](research/research-management/RT-00/RT-00-SCENARIO-16-ARCHIVE-2026-12-18.md). The two pinned histories and the GitHub archive yielded no authoritative subject assignment. The numbering gap remains open.
  [Study `scenario-16-history`](research/research-management/registry/stage-0.json)
- [x] Audit the [eight historical records](research/research-management/RT-00/RT-00-HISTORICAL-RUN-PROVENANCE-2026-12-18.md). Verify publication and source identities, preserve the two source-only dispositions and give the six executable replays fresh run identities. Original run linkage remains unverified. Consult the [broader provenance census](research/research-management/RT-00/RT-00-STRUCTURED-PROVENANCE-CENSUS-2026-11-25.md) for other residual corpus gaps.
  [Study `historical-run-provenance`](research/research-management/registry/stage-0.json)

### 0.2 Establish research quality and decision rules

**Estimated research complexity:** **3/10** — mostly methodological analysis and consistency checks.

The [24-document queue review](research/research-management/RT-00/RT-00-DOCUMENT-QUEUE-REVIEW.md), [eight-claim handoff review](research/research-management/RT-00/RT-00-HANDOFF-CLAIM-REVIEW.md), and [representative baseline replays](research/research-management/RT-00/RT-00-PLAN-BASELINE-REPLAYS.md) supply current evidence for this stage. The full material claim map remains open.

- [ ] Map each material claim in the pinned corpus to its source, evidence class, reproduction result, limits, falsifiers and affected decisions. Include reports without structural warnings. Check that the source actually supports the claim and that proposed designs remain distinct from accepted decisions. The [current three-report pilot](research/research-management/RT-00/RT-00-CLAIM-DELTA-2026-12-18.md) maps two reproduced finite experiments and a browser proposal control. The [SGLang comparison audit](research/research-management/RT-00/RT-00-SGLANG-COMPARISON-CLAIM-REPLAY-2026-12-18.md) checks source capabilities, bounded prefix matching and the schema/contract distinction. The [Pactern comparison audit](research/research-management/RT-00/RT-00-PACTERN-COMPARISON-CLAIM-REPLAY-2026-12-18.md) reproduces scalar verdicts and verifies the source boundary for managed approval. The [seven-study continuation review](research/research-management/RT-00/RT-00-CONTINUATION-CLAIM-REVIEW.md) independently recomputes published counts, outcomes and scoped falsifiers from exact receipts. The [branch source identity audit](research/research-management/RT-00/RT-00-BRANCH-RECEIPT-PROVENANCE.md) checks 741 receipts and replays six scoped provenance fixes. The [source resolution follow-up](research/research-management/RT-00/RT-00-RECEIPT-SOURCE-RESOLUTION.md) checks 747 receipts, verifies six producer aliases and three historical pins, and reproduces the LLVM provenance correction. The [eight-study claims comparison](research/research-management/RT-00/RT-00-NATIVE-COMPARATIVE-CLAIMS.md) checks exact receipts, independent denominator counts and selected native and proof conclusions. The [correspondence claim audit](research/research-management/RT-00/RT-00-CONTINUATION-CORRESPONDENCE-CLAIMS.md) independently derives cache, receipt and wake observations and checks the exact scalar and Lean subject artifacts. The [Dafny result-stream audit](research/research-management/RT-00/RT-00-DAFNY-ABI-ORACLE-AUDIT.md) independently reconstructs the ordered finite digests and fault projections for 465,048 archived P01–P05 outcomes. The [receipt source continuation](research/research-management/RT-00/RT-00-RECEIPT-CONTINUATION.md) resolves 178 recognized flat source fields and checks 26 generated-artifact identities in the changed receipt cohort. The [public policy claim audit](research/research-management/RT-00/RT-00-PUBLIC-POLICY-CLAIM-AUDIT.md) independently recomputes T14–T17 observations and verifies their exact proof and receipt inputs. The [T40, T41 and T43 order and trace audit](research/research-management/RT-00/RT-00-ORDER-AND-TRACE-CLAIM-AUDIT.md) checks 24 pinned Git blobs, durable milestones and independently predicted observation streams. The [T44–T55 formal claim audit](research/research-management/RT-00/RT-00-FORMAL-PUBLIC-CLAIMS.md) checks eleven further studies against 111 exact inputs. The [all-file-type source audit](research/research-management/RT-00/RT-00-RECEIPT-ALL-FILE-TYPES.md) independently resolves 178 additional archived fields and preserves 189 remaining candidate sets. The [archived producer-path audit](research/research-management/RT-00/RT-00-RECEIPT-PRODUCER-PATHS.md) verifies 61 previously ambiguous source roles in eleven complete receipt maps. The [extended producer map audit](research/research-management/RT-00/RT-00-RECEIPT-PRODUCER-MAPS.md) resolves 86 further fields across 49 complete maps. The [historical producer input audit](research/research-management/RT-00/RT-00-RECEIPT-PRODUCER-HISTORY.md) verifies the final 42 source roles and closes the original 189-field provenance cohort. The [recent verification claim audit](research/research-management/RT-00/RT-00-RECENT-VERIFICATION-CLAIMS.md) independently checks six claim groups across 196 exact Git inputs. The [SMT and X64 claim audit](research/research-management/RT-00/RT-00-SMT-X64-CLAIM-AUDIT.md) reconstructs seven reports and independently reproduces both published stock C hashes by applying each normalization to a fresh artifact. The [late verification claim audit](research/research-management/RT-00/RT-00-LATE-VERIFICATION-CLAIMS.md) independently reconstructs bounded DIMACS/LRAT, scalar cache applicability and exact Bochs endpoints from 44 pinned input files. The [independent external verification replay](research/research-management/RT-00/RT-00-LATEST-EXTERNAL-VERIFICATION.md) checks package-member identity, named Boogie query results, historical Carcara format refusals and complete model labels for three public SMT-LIB submissions. The [recent implementation claim census](research/research-management/RT-00/RT-00-RECENT-IMPLEMENTATION-CLAIM-CENSUS.md) checks 30 material claims in five exact added reports and corrects the BAML reproduction dependency versions. The [unflagged RT-13 claim audit](research/research-management/RT-00/RT-00-RT13-UNFLAGGED-CLAIM-AUDIT.md) reviews 29 claim groups in five reports, recomputes archived traces and repeats 16 native descriptor launches. The [four-closure Q3 review](research/research-management/RT-00/RT-00-Q3-FOUR-CLOSURE-REVIEW.md) independently recomputes five recent criterion results and identifies the missing provider-policy test. The [three-receipt scope review](research/research-management/RT-00/RT-00-PUBLISHED-SCOPE-REVIEW.md) independently checks quote reachability, certificate scope and nominal owner admission. The [recent observation claim review](research/research-management/RT-00/RT-00-RECENT-OBSERVATION-CLAIMS.md) independently rechecks cleanup traces, sequence-query outcomes and selected Lean rollback identities. The [Stage 7 authoring boundary review](research/research-management/RT-00/RT-00-STAGE7-AUTHORING-BOUNDARIES.md) independently rechecks local review, rollback and Git recovery evidence. The [ESP32 application image claim replay](research/research-management/RT-00/RT-00-ESP32-APP-IMAGE-CLAIM.md) checks all exact initialized DMA buffer bytes and distinction between identical buffer contents and mismatched ELF identity. The [owned provider profile audit](research/research-management/RT-00/RT-00-OWNED-PROVIDER-PROFILE.md) checks all six legal initial states and exact native ownership consumers under both optimization levels. The [split-debug consumer claim replay](research/research-management/RT-00/RT-00-SPLIT-DEBUG-CONSUMER-CLAIM.md) rechecks linked debug origins with correct, missing and crossed companions. The [Published claim delta review](research/research-management/RT-00/RT-00-PUBLISHED-CLAIM-DELTA.md) locates 50 material claim groups in 13 pinned reports and independently recomputes selected exact boundaries. The [RT-25 claim inventory](research/research-management/RT-00/RT-00-RT25-CLAIM-AUDIT.md) links 44 claims in 15 exact documents to source evidence, including unflagged reports, and separately rederives 25 claims. The [RT-20 migration claim audit](research/research-management/RT-00/RT-00-RT20-MIGRATION-CLAIM-AUDIT.md) joins 23 source-bound claim units in six reports with exact maintained inputs and independently rederived call, state and commit observations. The [RT-28 migration claim audit](research/research-management/RT-00/RT-00-RT28-CLAIM-AUDIT.md) rechecks all six RT-28 reports and repeats 2,178 native tag and output observations.
  The [RT-35 direct-claim audit](research/research-management/RT-00/RT-00-RT35-CLAIM-AUDIT.md) records all 41 claim groups in that stratum and distinguishes finite and SQLite reruns from archive recounts.
  The [values, cleanup and accounting claim audit](research/research-management/RT-00/RT-00-VALUES-CLEANUP-ACCOUNTING-CLAIM-AUDIT.md) separates six fresh SQLite statement-lifetime cases and 16 local pipe cases from finite and archived findings.
  The [workspace recovery claim audit](research/research-management/RT-00/RT-00-WORKSPACE-RECOVERY-CLAIM-AUDIT.md) classifies 49 claim groups from 23 direct reports and distinguishes archived receipt recovery from the absent ordinary combined publication route.
  The [paired CSV inventory](research/research-management/RT-00/CSV-CLAIMS-01/REPORT.md) finds 67,464 matching replies with differing state across 2,757,426 archived pairs. Whole-corpus claim review remains open.
  [Study `corpus-claim-evidence`](research/research-management/registry/stage-0.json)
- [x] Review the [24-document queue](research/quality-audit/2026-11-23-root-census-observations.json) and [eight-claim handoff](research/quality-audit/2026-11-23-independent-review-handoff.md) as two separate technical audits. Have another agent or an independently implemented check assess the underlying evidence against Q1–Q5 of the [proposed protocol](research/research-management/QUALITY-REVIEW-PROTOCOL.md#5-quality-gates-and-authority). Record per-item findings, disagreements and shared assumptions. Preserve the historical human review fields unchanged. The [24-document technical audit](research/research-management/RT-00/RT-00-QUEUE-TECHNICAL-AUDIT-2026-12-18.md) records the first disposition. The [eight-claim technical audit](research/research-management/RT-00/RT-00-HANDOFF-TECHNICAL-AUDIT-2026-12-18.md) records the second disposition. Historical human review remains open.
  [Study `technical-review-cohorts`](research/research-management/registry/stage-0.json)
- [x] Replay representative parallel allocator workloads on available targets, RT-32 with Lean 4.36.0, RT-13 with the pinned LLVM tools and RT-19 crash recovery and concurrent publication. Where a persistent implementation is unavailable, exercise failure schedules on the model and identify which implementation claims remain untested. The [RT-25 macOS replay](research/runtime-and-systems/RT-25/RT-25-DARWIN-CONCURRENT-REPLAY-2026-12-18.md) adds the bounded producer/consumer fixture on a second target. The [RT-32 Lean replay](research/formal-verification/RT-32/RT-32-DARWIN-SPG-OBSERVATION-REPLAY-2026-12-18.md) adds the two SPG observation bindings on macOS arm64. The [RT-13 LLVM replay](research/compiler-and-translation/RT-13/RT-13-DARWIN-WASM-REPLAY-2026-12-18.md) regenerates both memory32 artifacts on macOS arm64. The [RT-19 macOS replay](research/toolchain-and-collaboration/RT-19/RT-19-DARWIN-RECOVERY-REPLAY-2026-12-18.md) reproduces the local coordinator exits and filesystem schedules. A comparable macOS LLMLang packet workload and broader production recovery remain outside these observations. The [five-provider Linux replay](research/runtime-and-systems/RT-25/RT-25-ALLOCATOR-HOST-LINK-REPLAY.md) checks native ownership and bounded pressure on the current host. The linked macOS, Lean, LLVM and publication results record their narrower platform boundaries. The [parallel LLMLang packets replay](research/runtime-and-systems/RT-25/RT-25-LLMLANG-PARALLEL-PACKETS.md) checks exact transferred-buffer frees and workload observations on all five available pinned Linux allocator profiles.
  [Study `cross-platform-replays`](research/research-management/registry/stage-0.json)
- [x] Compare the proposed evidence labels and review rules against the audit findings. Report false alarms, missed issues and a recommendation on linking proposed specification changes to exact claims. Leave policy adoption separate. The [scoped warning and evidence synthesis](research/research-management/RT-00/RT-00-QUALITY-LABELS-AND-WARNINGS-2026-12-18.md) records five selected false alarms, a zero-warning reproduction discrepancy and the claim-transfer recommendation. The [registry completion audit](research/research-management/RT-00/RT-00-REGISTRY-COMPLETION-EVIDENCE.md) independently reviews six recently met criteria against their recorded scope.
  [Study `evidence-label-review`](research/research-management/registry/stage-0.json)

**Exit criteria:** index every research artifact at the audit revision, classify each major claim and publish the two audit records. Link each unresolved question to [open design questions](PLAN.md#open-design-questions) or a research item and document [evidence limits](#external-evidence-and-approval-dependencies).

---

# Stage 1 — Semantic foundation and identity

[Research results](RESEARCH.md#stage-1--semantic-foundation-and-identity)

**Order:** after the Stage 0 inventory. Later stages depend on these results.

**Purpose:** compare models of a LLMLang program and the inputs that determine its identities.

### 0.3 Research taxonomy and cross-aspect dependency map

Use the [research taxonomy](research/research-management/RESEARCH-TAXONOMY.md) and [dependency map](research/research-management/RESEARCH-DEPENDENCY-MAP.md) to track affected areas and edges.

Continue validating and revising dependency edges as research produces evidence.

## 1.0 Intent, requirements, and human-validated formalization (RT-02)

**Estimated research complexity:** **7/10** — Scenarios 15, 17 and 18 cover the core workflow. Test whether a reconstructed explanation preserves the formal model and whether that model preserves the source requirement.

The [fixed-packet and CF-006 evidence](research/language-design/RT-02/RT-02-REVIEW-PACKET-AND-WITHDRAWAL-CHECKS.md) covers both deterministic source comparisons, the automated four-view information comparison and the synthetic approval replay. This documents the bounded technical comparison described in the [research register](RESEARCH.md#10-intent-requirements-and-human-validated-formalization-rt-02). A bounded live drafting comparison covers both corpora. Participant outcomes remain unmeasured.

- [x] Trace formal clauses to frozen requirements and clarifications for order confirmation and CF-006 withdrawal. The order fixture fixes expected traces and seeded errors across 19 cases. Absent, dangling and conflicting source references leave eligibility unknown. The withdrawal evaluator maps clauses to three source sentences and checks 3,402 observations per case. It detects an omitted failure frame and an unsupported restriction on the initial balance. [Evidence](research/language-design/RT-02/RT-02-CLAUSE-ROUNDTRIP-AND-MUTATION-2026-11-25.md)
  [Study `requirement-clause-provenance`](research/research-management/registry/stage-1.json)
- [x] Compare deterministic, model-assisted and hybrid reconstruction from typed clauses while reserving the source request and expected outcomes for an independent evaluator. Run the same typed-only inputs through a pinned model and hybrid fallback. Record runner and model revisions, settings, budgets, raw outputs, leakage controls, parse failures and source disagreements for both corpora. [Evidence](research/language-design/RT-02/RT-02-REVIEW-PACKET-AND-WITHDRAWAL-CHECKS.md) The [Inherited live source-blind reconstruction](research/language-design/RT-02/RT-02-INHERITED-SOURCE-BLIND.md) checks six live typed-only drafts across both corpora and independently detects four genuine source disagreements. The exact deployment identity remains unavailable. The [Pinned local source-blind reconstruction](research/language-design/RT-02/RT-02-PINNED-SOURCE-BLIND.md) runs both exact corpora through verified local weights and tokenization. All six unreadable drafts fall back, leaving two source agreements and four independently identified typed/source disagreements.
  The [prospectively registered replay](research/language-design/RT-02/RT-02-SOURCE-BLIND-PREREGISTERED.md) records six unreadable drafts across both corpora and preserves the two source agreements and four disagreements through checked fallback. Independent controls qualify generator execution and contamination refusal.
  [Study `source-blind-reconstruction`](research/research-management/registry/stage-1.json)
- [x] Determine which discrepancies the prompt, formal clauses, reconstructed text and text augmented with scenarios and provenance expose on identical cases. The automated check fixes denominators of four eligible, nine differing and six unknown cases. Reconstructed text distinguishes all nine differences by disposition. The expanded view also distinguishes all six unknowns. An independent trace check exposes all eight model mutations and distinguishes a rendering error. The 304 packets yielded zero participant observations. Human performance remains unmeasured. [Evidence](research/language-design/RT-02/RT-02-CONTROLLED-REVIEW-PROTOCOL-2026-11-25.md)
  [Study `review-view-discrimination`](research/research-management/registry/stage-1.json)
- [x] Check that a synthetic approval authorizes only the reviewed revision, evidence, scope, round and reviewer grant. The 28 controls include an exact repeat and changes to individual approval inputs. Stale records fail and an applicable approval still leaves failed, unsupported or unknown formal checks blocking admission. The proposed workflow checks reconstruction, source agreement, scoped approval and formal evidence separately. The controls exercise synthetic records only. [Evidence](research/language-design/RT-02/RT-02-EXACT-HUMAN-APPROVAL-2026-11-25.md)
  [Study `approval-revision-binding`](research/research-management/registry/stage-1.json)

**Evidence limits:** the synthetic controls and clause-level comparisons characterize the fixed order and withdrawal inputs, the controlled grammar and the exact review-binding model. The linked report records the workflow recommendation and its evidence limits.

## 1.1 Semantic Program Graph and program representation

**Estimated research complexity:** **10/10** — the complete SPG model must reconcile graph structure, object lifecycle, identity, evolution, and downstream consumers.

The [mixed artifact archive](research/semantic-representation/RT-05/RT-05-MIXED-ARTIFACT-ARCHIVE.md) completes the closed scalar comparison across all listed artifact roles and exact export/import. The [integrated replay](research/semantic-representation/RT-05/RT-05-INTEGRATED-IDENTITY-REPLAY.md) covers the existing identity and recursive group fixtures. A production schema, arbitrary proof and foreign artifacts, and native storage cost remain open.

- [x] Compare reuse and invalidation when operations, interfaces, contracts, types, implementations, tests, models and proofs are stored together or separately. Repeat edits and round trips with recursive and foreign references and actual proof artifacts in a common repository schema. Measure native storage costs separately from logical bytes. [Evidence](research/semantic-representation/RT-05/RT-05-MIXED-ARTIFACT-ARCHIVE.md) The [mixed native archive](research/semantic-representation/RT-05/RT-05-MIXED-NATIVE-ARCHIVE.md) reconstructs recursive, foreign and independently checked Lean proof artifacts in three partitions, separating new encoded address bytes from SQLite page growth.
  [Study `spg-artifact-layouts`](research/research-management/registry/stage-1.json)

## 1.2 Semantic identity, hashes, and canonical encoding

**Estimated research complexity:** **8/10** — foundational identity and hash boundaries affect caching, dependencies, proofs, merge, and artifact storage.

**Terminology prerequisite:** Review [`draft/GLOSSARY.md`](draft/GLOSSARY.md) before changing this section or related RT-20/RT-24/package identity work. Use the glossary spelling `ImplHash` and preserve the distinct proposed identities `OpHash`, `ImplHash`, `CCHash`, optional `CandidateSetHash`, and conformance-evidence identity. The glossary is a proposal, not an accepted schema or hash-envelope decision.

The [JSON and CBOR comparison](research/semantic-representation/RT-05/RT-05-CBOR-IDENTITY-AND-MIGRATION.md) supplies exact dual-suite vectors and reversible typed migration for LL-004. The [integrated identity and lifetime comparison](research/semantic-representation/RT-05/RT-05-INTEGRATED-IDENTITY-REPLAY.md#identity-policy-comparison-at-lifetimes-and-recursive-edges) records scoped LL-001 and LL-002 payload, authority, recursion, rename and archive-policy evidence. The corresponding architecture questions remain open, including production encoding, historical retention and the general OpHash envelope.

- [x] Compare canonical wire formats and digest suites with independent encoders and publish exact migration vectors for LL-004. Python and Node agree on JSON and CBOR bytes and SHA-256 and SHA-512 digests for 374 typed inputs. Migration back recovers the original JSON bytes. Both CBOR encoders share normalization. The separate closure replay checks 20 migration controls, including interrupted staging and mismatched aliases. ADR-030 covers repository dumps. The results leave the production identity format undecided. [Evidence](research/semantic-representation/RT-05/RT-05-CBOR-IDENTITY-AND-MIGRATION.md)
  [Study `identity-wire-migration`](research/research-management/registry/stage-1.json)
- [x] Compare who allocates identifiers, how namespaces survive renames, splits and merges, and which historical versions each retention policy permits callers to execute under LL-002. The comparison distinguishes deterministic content addresses, authored IDs and catalog-issued IDs. The catalog checks live allocations, retired IDs and competing requests in 36 ordered pairs. Exact publication pairs match expected resolutions at all 112 checkpoints under two archive policies. Alias and latest-ID lookups yield wrong targets or denials. These are modeled permissions to execute. [Evidence](research/semantic-representation/RT-05/RT-05-INTEGRATED-IDENTITY-REPLAY.md)
  [Study `identifier-lifetime-policy`](research/research-management/registry/stage-1.json)
- [x] Specify candidate OpHash and ImplHash inputs for LL-001 and compare dependency boundaries under recursion, equivalent renames and provider changes. Check the proposed operation envelope on recursive provider changes where call pins, public names and interpretation profiles vary independently. Preserve exact implementation binding under ADR-020. [Evidence](research/semantic-representation/RT-05/RT-05-INTEGRATED-IDENTITY-REPLAY.md) The [recursive operation envelope](research/semantic-representation/RT-05/RT-05-RECURSIVE-OPERATION-ENVELOPE.md) checks independent variation of names, exact pins, selected providers and interpretation profiles through both maintained candidate encoders.
  [Study `operation-implementation-identity`](research/research-management/registry/stage-1.json)

## 1.3 Contracts and compatible implementations

**Estimated research complexity:** **6/10** — requires formal compatibility/refinement criteria and evidence rules, integrated with identity and call binding.

Compare contract and operation semantics against native behavior. Report which authorities and compatibility evidence each proposed implementation-selection policy would require.

### 1.3.1 Public interfaces and verified provider binding (RT-05/20; proposed)

The [plan-baseline public profile check](research/semantic-representation/RT-05/PUBLIC-INTERFACES-AND-CONTRACT-REFINEMENT.md#plan-baseline-check-of-public-profiles-and-exact-binding) completes the bounded signature, precondition, ordered-effect and stale-evidence cases with finite Lean and native C comparisons. General protocol, liveness and resource semantics retain separate coverage requirements.

- [x] Test exact provider binding against incompatible signatures, stronger preconditions, changed effects and stale evidence under ADR-020. Extend the observation model to protocol progress and resource lifetimes. Test whether a provider can preserve the returned value while violating a promised progress or cleanup obligation. [Evidence](research/semantic-representation/RT-05/PUBLIC-INTERFACES-AND-CONTRACT-REFINEMENT.md) The [native lifetime replay](research/semantic-representation/RT-05/RT-05-PUBLIC-PROVIDER-LIFETIMES.md) distinguishes missing protocol progress and two descriptor leaks across 40 executions with the same return value.
  [Study `public-provider-binding`](research/research-management/registry/stage-1.json)

<a name="contract-ir-and-controlled-natural-language-rendering"></a>

### 1.3.2 Contract IR and controlled natural-language rendering

**Goal.** Build a versioned, backend-independent Contract IR that can express the contract families in the verification coverage matrix. For every supported clause, produce controlled natural language (CNL) suitable for review. CNL is a human-readable syntax with a formal grammar, typed vocabulary, and defined interpretation. FRETISH provides a model for scoped temporal clauses. Function contracts, state changes, resource ownership, and proof assumptions need additional clause forms. [Verification coverage](research/formal-verification/VERIFICATION-COVERAGE.ru.md) · [FRETISH comparison](research/language-design/RT-02/RT-02-FRETISH-REQUIREMENT-BACKEND-COMPARISON-2026-11-25.md)

**Product coverage target.** Publish a validated profile for every contract family below, with explicit applicability limits, a reference semantics, a checked rendering path, and at least one verification or evidence route for the supported slice. Track expressibility, renderability, and verification coverage separately. A clause can be expressible and renderable even when the Toolchain cannot discharge its proof obligations. An unsupported clause or unresolved premise must remain visible and must block unconditional admission wherever policy requires it.

```mermaid
flowchart LR
    A["Fixture requirements and clarifications"] --> B["Typed Contract IR"]
    B --> C["Render controlled natural language"]
    C --> D["Parse and elaborate"]
    D --> E["Compare normalized Contract IR"]
    B --> E
    E --> H["Check exact revision against source scenarios"]
    A --> H
    B --> F["Generate typed proof obligations"]
    F --> G["Check body and contract refinement"]
    H --> I["Test admission policy with fixture records"]
    G --> I
```

The CNL round trip checks that the review text preserves the formal contract. Independent source scenarios test whether the contract matches the modeled requirements. Machine verification checks the implementation and binding under stated assumptions. Track the three outcomes separately at the exact revision. The simulation cannot grant approval or establish human understanding. [RT-02 reconstruction and human validation](research/language-design/RT-02/RT-02-REQUIREMENT-RECONSTRUCTION-AND-HUMAN-VALIDATION.md) · [ADR-020](draft/adr/020-immutable-objects-and-implhash-calls.md)

<a name="work-packages-and-exit-criteria"></a>

#### 1.3.2.1 Work packages and exit criteria

| Order | Work package | Deliverable and exit criterion |
|---|---|---|
| 1 | Define the semantic foundation and coverage matrix | Specify typed binders, values and numeric models, pre-state and post-state, outcomes, traces, termination and environmental assumptions. For each family below record admitted constructs, observations, and conditions for meaning, rendering and verification. Include a small executable reference model or independently checkable semantics for every supported slice. |
| 2 | Define the Contract IR schema and identity | Specify versioned nodes, type checking, exact references, composition and canonicalization. Separate semantic content from source anchors, review metadata and prose. Define `ContractHash` inputs, version compatibility and migration rules. Check deterministic normalization, rejection of invalid references and preservation of order where observable. Reuse SPG types and identities where applicable. |
| 3 | Deliver a scalar end-to-end slice | Implement typed preconditions, outcome-specific postconditions, explicit arithmetic and overflow semantics, and a pure function with success and error cases. Generate separate obligations for implementation-to-provided-Contract conformance and provided-to-public refinement. Migrate the legacy Boogie + Z3 slice to native VCG + direct SMT under ADR-082; cross-check a shared family in Lean. Reject a matching signature with a strengthened public precondition and reject a body that violates its own contract. [ADR-018](draft/adr/018-formal-verification-backends.md) |
| 4 | Build a formal CNL frontend and renderer | Specify the grammar, clause templates, operator precedence, quantifier scope, controlled terminology and presentation version. Render every supported node deterministically. Parse and type-check emitted text independently. Use a clause identifier and explicit scope for each clause. Require `elaborate(parse(render(contract))) = normalize(contract)` for the supported profile under the same vocabulary and revision context. Treat this as structural agreement under specified normalization. Provide a grammar-directed argument or mechanized result where feasible, backed by positive fixtures and negative mutations. |
| 5 | Expand by contract family | Add state and frames, modular calls and loops first. Then add supported slices for effects, ownership and lifetimes, temporal protocols, foreign assumptions and resource models. Every addition supplies semantics, IR nodes, CNL syntax and rendering, positive and negative cases, a verification route or explicit evidence policy, and documented exclusions. |
| 6 | Build review and exact-revision admission | Produce a review packet with controlled prose, clause-to-source traceability, resolved and unresolved assumptions, scenario tables, counterexamples and a semantic diff. Apply the §1.0 approval tests to the packet, contract, source and profile revisions. Preserve the distinction between approval of meaning and proof outcomes. |
| 7 | Integrate and publish support | Integrate parsing, rendering, verification and binding in the Toolchain. Test an independent consumer, reproducible runs with pinned versions, retained evidence, incompatible schemas, partial translations and stale approvals. Publish the coverage matrix and state the limits of each review method. |

<a name="contract-family-coverage"></a>

#### 1.3.2.2 Contract family coverage

The development scope includes every class in the [verification coverage matrix](research/formal-verification/VERIFICATION-COVERAGE.ru.md). The rows below are required work, including the later profiles. The evidence routes describe an implementation sequence. A route counts as supported only for its declared semantics and evidence policy. Backend selection follows [ADR-018](draft/adr/018-formal-verification-backends.md).

The [MVP release record](https://github.com/aivibeflow/LLMLang/blob/138ba12f754967c9fbc6c0adbf29fc8d591836a3/draft/llmlang_mvp/RELEASE.md#contract-ir-coverage-for-plan-13) maps the executable scalar and bounded trace coverage to these families. The broader models and evidence routes below remain part of the roadmap.

| Contract family | Required Contract IR and controlled natural language | Profile and validation boundary |
|---|---|---|
| Preconditions and admissibility | Typed inputs, domains, ranges, nullability, validated references, required input state, quantifier bounds and admissibility of a callee's arguments. Distinguish caller obligations from provider promises. | Migrate scalar Boogie + Z3 checks to native VCG + direct SMT. Test boundaries and contradictory or vacuous preconditions. |
| Functional postconditions | Relate inputs and pre-state to success values, error values and post-state. Include existence, uniqueness, ordering, collection contents and other admitted quantified properties. | Start with scalars, then add supported aggregate and collection models. Document theories and quantifier limits for each backend. |
| Invariants and algebraic laws | State, representation and loop invariants, inductive invariants over data structures and algebraic laws with their domain and side conditions. | Generate initialization, preservation and use obligations. Use Lean for supported induction and algebraic models. |
| Machine arithmetic and representation | Integer width and signedness, overflow and narrowing policies, supported floating-point modes, byte order, data layout and codec properties. Render exact units, modes and exception cases. | Check arithmetic in the selected numeric model. Validate byte encodings, floating-point and layout claims against the declared target profile. |
| Frames, effects and order | Read and write sets, dependency on the pre-state, unchanged locations, allowed events and required event order. Distinguish a permitted effect from a required one. | Begin with explicit frames on a closed state model. Add shared state and ordered effects only with defined observations and alias semantics. |
| Ownership, aliasing and lifetimes | Acquire, borrow, transfer and release resources, permitted aliases, lifetime and validity constraints, exactly-once cleanup and matching allocator or provider obligations. | Start with closed ownership and cleanup models. Require explicit assumptions for resources handled by external code. |
| Errors, cancellation, cleanup and failure atomicity | Separate success, error, cancellation and partial completion. Specify error causes, cleanup order, preserved state, rollback and residual external effects on each outcome. | Test failures at relevant transition points. Claim atomicity only for the modeled scope and observable effects. |
| Termination of loops and recursion | Distinguish partial correctness from termination. Express explicit well-founded measures, strict decrease, bounds and mutually recursive groups. | Generate annotated loop obligations in the native VCG with direct SMT; retain Boogie for optional comparisons. Extend with Lean for supported well-founded recursion and composition. |
| Protocols and state transitions | Initial, intermediate and terminal states, guarded transitions, legal event sequences, invariants, and obligations across calls or sessions. | Check finite protocol models with stated bounds. For inductive claims, provide separate proof obligations and a model correspondence. |
| Time, concurrency and progress | Scope, trigger, response, exceptions, time units, inclusive or exclusive deadlines, safety and liveness, scheduling and fairness assumptions, and supported concurrency or memory models. Distinguish complete executions and prefixes. | Compare supported temporal forms against FRETISH with exact trace and end-of-trace semantics. Evaluate TLA+ as a candidate with explicit model bounds. Use checked proofs where policy requires stronger evidence. |
| Authority and information flow | Principals, permissions, capability scopes, delegation and revocation, authorized reads and writes, confidentiality or noninterference, and permitted release of information. | Validate exact policy and state revisions. For properties comparing executions, state the compared inputs, observations and attacker model. Keep unsupported policies and assumptions explicit. |
| Cost and resource budgets | Input-size measures, time, memory, I/O or operation-count units, worst-case or amortized bounds, termination assumptions, exact provider and hardware or runtime model. Include lower bounds and optimality claims where explicitly modeled. | Start with abstract operation counts and Lean-checkable bounds. Treat native latency and memory as separate claims with explicit platform and measurement assumptions. |
| Refinement, equivalence and preservation | Compare public and provided Contracts, or two exact implementations or transformations, under an explicit observation model. Include outcomes, state, ordered traces and applicable assumptions. | Check input-domain inclusion and preservation of public guarantees. Use Lean for supported relational and translation claims. |
| Modular and foreign contracts | Represent public, required and provided Contracts, exact callee identity, conditional caller reasoning, separate body conformance, and environment or foreign assumptions. Present ABI applicability separately. | Check against the exact binding and discharge premises before reporting unconditional guarantees. Require separate evidence for the native ABI boundary. |
| Evidence applicability and assumption closure | Record how a result applies to the exact clause, profile, subjects, dependencies, assumptions, translator, backend and evidence artifact. Render open premises and case scope in the review packet. | Keep this in linked evidence and admission records. Verify dependency closure, invalidate stale evidence and prevent evidence metadata from changing `ContractHash`. |

For each family, publish exact versioned coverage entries for the constructs, observation model, translation grammar, test corpus and verification route. Include positive fixtures, boundary cases, counterexamples and unsupported cases. Track each family through semantics, typed IR, lossless CNL rendering and evidence admission. For research, report the tested coverage and gaps for every family and recommend which extensions merit inclusion. Claim support only for validated profiles.

<a name="review-and-verification-gates"></a>

#### 1.3.2.3 Review and verification gates

The [finite Contract IR review comparison](research/formal-verification/CONTRACT-CNL-REVIEW-PROFILE.md) supplies typed sentence and hybrid trace-row profiles for CF-002, POB-006 and POB-009, a mutation comparison, timed round trips and a coverage boundary for every family. Broader grammar and Toolchain evidence admission remain open.

- [ ] Use the [contract formalization corpus](research/formal-verification/CONTRACT-FORMALIZATION-CORPUS/README.md) to test fidelity to requirements and the [proof-obligation benchmark](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/README.md) to test obligation generation, routing and evidence admission. [Scoped corpus and composition qualification](research/formal-verification/CONTRACT-FORMALIZATION-CORPUS/COMPOSITION-QUALIFICATION.md). The [ordinary POB-013 and POB-024 replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/TOOLCHAIN-ROUTING.md) compares exact Boogie obligations and distinguishes source counterexamples from partial and unsupported admission. Benchmark-wide obligation and route comparison remains open. The [POB-010 arithmetic replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB010-ARITHMETIC-ROUTING.md) checks exact body and refinement procedures, 500 native observations per replay and a source-confirmed subtraction failure. The [POB-014 option replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB014-OPTION-ROUTING.md) distinguishes verified scalar tagging, unsupported typed option proof and the real present-zero mismatch. The [POB-012 checked-add route](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB012-FOUR-BIT-ROUTING.md) verifies the exact range and tagged overflow result across all 256 pairs and refuses the real wrap-on-overflow body. The [POB-015 defined division](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB015-DEFINED-DIVISION.md) checks 25 exact rational cases and separates verified scalar, unsupported typed option and rejected zero-as-value proof routes. The [POB-018 nearest-even replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB018-NEAREST-EVEN.md) exercises all 15 rational half-grid values and rejects the exact away-from-zero body. The [POB-016 call precondition replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB016-CALL-PRECONDITION.md) distinguishes legal calls from an illegal negative argument even when the native scalar square agrees. The [POB-019 finite mass replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB019-EXACT-MASS.md) checks four actual call occurrences and separates exact mapper conformance from the independently assumed measure. The [POB-021 wire default replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB021-WIRE-DEFAULT.md) checks absent and explicit false across immutable reader revisions. The [POB-007 composition replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-007-TRANSFER-COMPOSITION.md) checks exact finite frame and rollback claims across Boogie, Why3 and Lean. The [POB-009 bounded service replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB009-BOUNDED-PROGRESS.md) separates fair and total schedules and catches a completion result that omits its service event. The [POB-017 durable retry replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB017-DURABLE-RETRY.md) checks all 31 histories in a native and SQLite fixture and detects the incorrect credit despite a preserved duplicate reply. The [POB-008 FIFO route](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB008-SEQUENTIAL-FIFO.md) checks all 121 histories. The [POB-023 countdown replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-023-BOUNDED-COUNTDOWN-TRACE.md) checks exact native six-step prefixes and preserves the unsupported linked-monitor proof outcome. The [frozen case and route index](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/CASE-ROUTE-INDEX.md) audits 13 exact ordinary route families in the 40-case roster and distinguishes them from finite model coverage. The [POB-006 ownership replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB006-NATIVE-OWNERSHIP-CLEANUP.md) compares exact scope-exit timing in all eight input cases and records the ordinary verification assumption. The [POB-025 guarded index](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB025-GUARDED-INDEX.md) compares three exact slice bodies and records unresolved typed verification. The [POB-026 conditional arithmetic](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB026-CONDITIONAL-ARITHMETIC.md) distinguishes a checked range from exact arithmetic and records widened caller-domain refusal. The [POB-028 managed frame](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-028-MANAGED-FRAME/README.md) records refusal of the extra write and overlapping admission roles in the ordinary region route. The [POB-033 local journal recovery](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB033-JOURNAL-RECOVERY.md) checks persisted state after process exit and recovery. The [strict F64 replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-036-STRICT-F64.md) distinguishes preservation of NaN and infinity from the independently observable signed-zero change. The [three-voter quorum replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB030-QUORUM-AGREEMENT.md) separates majority and agreement obligations and checks the exact non-equivocation premise. The [POB-037 commit-marker replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-037-COMMIT-MARKER.md) checks SQLite reopen cuts and separates marker correctness from committed-value recovery. The [inert-generation replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-038-INERT-GENERATION.md) compares full and weakened contracts against all 36 pairs of numeric descriptor states. The [POB-040 logical work replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-040-LOGICAL-WORK.md) separates work from outer item count using native observer traces and a checked scalar refusal. The [40-case route census](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/CURRENT-ROUTE-CENSUS.md) distinguishes 25 ordinary evidence anchors including POB-040 from remaining gaps and prioritizes five aggregate traversal and ordering cases. The [POB-001 bounded sum replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-001-BOUNDED-SUM.md) records scalar proof and refusal across the 40-list cohort and separates native typed behavior from unsupported typed proof. The [POB-002 first-match replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-002-FIRST-MATCH.md) checks the ordinary typed first-match route and distinguishes an explicit modeled failure from the unsupported last-match route. The [POB-003 bounded sort replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-003-BOUNDED-SORT.md) checks ascending ordering and multiplicity separately across the finite roster and retains the unsupported typed proof outcome. The [POB-004 reversal frame replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-004-REVERSAL-FRAME.md) admits the bounded scalar and fixed-state frame and rejects an isolated outside write while preserving native slice observations. The [POB-005 tree rotation replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-005-TREE-ROTATION.md) checks all ten finite typed tree constructions, rejects both structural faults and retains the symbolic proof boundary. The [POB-020 sequentially consistent counter replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-020-SC-COUNTER.md) checks both atomic increment placements under their assumptions and matches the split-update counterexample against the independent schedule oracle. The [POB-027 conditional reassociation replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-027-CONDITIONAL-REASSOCIATION.md) checks grouping and exact result independently and confirms distinct effects of widening body and public domains. The [POB-031 periodic progress replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-031-PERIODIC-PROGRESS.md) checks local scheduler transitions and independent bounded completion on all admitted recurring periods. The [POB-032 publication visibility replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-032-PUBLICATION-VISIBILITY.md) checks twelve exact finite rows and records actual initialized publication and earlier-flag controls on the hosted route. The [POB-035 overlapping queue replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-035-OVERLAPPING-QUEUE.md) tests FIFO behavior and admissibility of a proposed order separately in the ordinary scalar proof route. The [POB-011 inert public output replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-011-PUBLIC-OUTPUT.md) checks equal public results and distinct fidelity and precondition refusals. The [POB-022 abstract trace replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-022-ABSTRACT-TRACE.md) distinguishes public value from encoded abstract step count across two exact calls. The [POB-033 ordinary journal replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-033-ORDINARY-JOURNAL.md) checks prior capture and rollback obligations and joins 30 archived persistent histories. The [POB-029 owned budget replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-029-OWNED-BUDGET.md) compares the stock scalar boundary and real descriptor settlement under an explicit fixture cap. The [POB-034 public tag replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-034-PUBLIC-TAG.md) compares exact finite allow and refusal policy outcomes on inert public labels. The [40-case obligation-level audit](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/C3-OBLIGATION-AUDIT.md) distinguishes 34 exact and 14 conditional bounded obligations from eight strict projections at the audit checkpoint. The [POB-023 linked countdown replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-023-LINKED-COUNTDOWN.md) checks all complete six-step traces through ordinary pinned calls and preserves the unsupported original while monitor. The [POB-006 ordered process replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB006-ORDERED-PROCESS.md) exercises required process-case admission on real descriptor closure at both boundaries and preserves the symbolic primitive assumption. The [POB-025 typed index witnesses](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-025-TYPED-INDEX-WITNESSES.md) checks the exact shifted selected address and returned byte, including equal bytes at different safe positions. The [POB-039 ordinary joint gate replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-039-ORDINARY-JOINT-GATE.md) checks joint histogram and finite product comparison in actual ordinary source over all 256 rosters. The [POB-040 exact source scanner replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-040-SOURCE-SCANNER.md) binds count and budget proofs to the same executable finite scanner and retains the original unsupported while boundary. The [residual obligation audit](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/C3-RESIDUAL-REVIEW.md) reclassifies five of eight gaps in the bounded roster and preserves the process-only cleanup and unsupported typed index routes. The [POB-006 symbolic cleanup replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB006-SYMBOLIC-CLEANUP.md) checks the one-acquisition ordinary profile and the finite source projection while the close effect remains assumed. The [POB-025 typed copy address replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB025-COPY-ADDRESS.md) distinguishes equal-value wrong-address behavior from the still unsupported exact direct typed slice obligations. The [POB-006 emitted MIR replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB006-EMITTED-MIR.md) derives native cleanup trace expectations from actual emitted MIR and independently distinguishes loss, duplicate and stricter order controls.
  The [residual route audit](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/C3-ROUTE-BLOCKERS.md) records the exact cleanup, typed-index and selection proof gaps; archival execution is not a fresh proof.
  The [maintained Toolchain replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/C3-MAINTAINED-TOOLCHAIN-01/REPORT.md) reaches ordinary MCP with byte-identical clean builds; the three remaining source-bound assertions were not emitted.
  [Study `contract-corpus-routing`](research/research-management/registry/stage-1.json)
- [x] For every supported clause form, test omitted and inserted clauses, changed quantifiers or polarity, shifted deadlines, wrong pre-state or post-state references, swapped assumptions and guarantees, and silently weakened effects. Reject partial or lossy rendering as a complete review packet. A correct rendering of a wrong contract must still fail any applicable comparison with approved requirements or scenario oracles. [Bounded grammar and automated review matrix](research/formal-verification/CONTRACT-CNL-MUTATION-MATRIX.md). The [full-form mutation replay](research/formal-verification/CONTRACT-CNL-FULL-FORM-MUTATIONS.md) checks 7,992 attempts across all 60 finite forms and both presentations, including syntactic refusals, exact roster comparison and independent scenario outcomes.
  [Study `contract-clause-mutations`](research/research-management/registry/stage-1.json)
- [x] Verify implementation conformance and refinement separately. Check that the provider accepts all inputs and states admitted by the public contract, preserves its guarantees, and carries applicable assumptions. Bind evidence to both Contracts, the interface revision, the selected `ImplHash`, the semantic profile and relevant tool versions. The [Toolchain verdict replay](research/formal-verification/RT-36/RT-36-TOOLCHAIN-VERDICT-REPLAY.md) checks both obligations independently on the bounded F64 domain and pins the accepted receipt inputs.
  [Study `provider-contract-refinement`](research/research-management/registry/stage-1.json)
- [ ] Keep `UNKNOWN`, `UNSUPPORTED`, tool errors, conditional evidence and source-confirmed counterexamples distinguishable. Require a checked correspondence between each backend translation and the source claim. Test invalidation after changes to the contract, binding, assumptions and applicable renderer or verifier versions. The [Toolchain verdict replay](research/formal-verification/RT-36/RT-36-TOOLCHAIN-VERDICT-REPLAY.md) distinguishes these outcomes and independently checks timeout reuse. The [deadline publication replay](research/formal-verification/RT-36/RT-36-TOOLCHAIN-DEADLINE-PUBLICATION.md) checks the first actual commit under three process-identity cases, the preserved UNKNOWN attempts and successful retry for the same revision. The [Lean proof-field replay](research/formal-verification/RT-32/RT-32-PROOF-FIELD-REPLAY.md) checks fresh output of two candidate renderers and two exact Lean versions. The [production scalar correspondence replay](research/formal-verification/RT-33/RT-33-SCALAR-BACKEND-CORRESPONDENCE.md) checks exact Boogie output with per-input probes, source witnesses and native execution. The [full-range scalar replay](research/formal-verification/RT-33/RT-33-SCALAR-WIDE-CORRESPONDENCE.md) checks six exact captured command bodies over the full I64 domain and compares 986 native calls under widened contracts. The [I64 public contract refinement replay](research/formal-verification/RT-33/RT-33-I64-PUBLIC-REFINEMENT.md) checks 45 predicate groups and verifies admission and refusal across five real Toolchain bindings. The [production F64 replay](research/formal-verification/RT-33/RT-33-F64-BACKEND-CORRESPONDENCE.md) checks captured Z3 assertions against a finite bit-pattern oracle and probes ABI availability. The [F64 native bridge replay](research/formal-verification/RT-33/RT-33-F64-NATIVE-BRIDGE.md) verifies the unsigned-word adapter and checks 49,198 native bit observations. The [F64 arithmetic replay](research/compiler-and-translation/RT-13/RT-13-LLMLANG-F64-ROUNDING.md) checks separately rounded values, four source-refuted regrouping cases, and an unrestricted proof timeout. The [scalar verdict reuse replay](research/formal-verification/RT-33/RT-33-SCALAR-SPELLING-PROOF-REUSE.md) shows actual reuse across equivalent lowered spellings, refinement-only reuse on repeated rejected bodies and verdict invalidation after a verifier image change. The [I64 binding proof reuse replay](research/formal-verification/RT-33/RT-33-I64-BINDING-REUSE.md) checks eight previews across five workspace revisions, including stale admission refusal and restoration of the original checked binding. The [I64 overflow refinement replay](research/formal-verification/RT-33/RT-33-I64-ERROR-REFINEMENT.md) checks 36 emitted predicate groups and distinguishes actual overflow, a weaker declared outcome and an impossible provider guard. The [I64 call error replay](research/formal-verification/RT-33/RT-33-I64-CALL-ERROR.md) distinguishes a real overflow, a violated required precondition and a modular counterexample that yields `UNKNOWN` after source replay. The [two-error order replay](research/formal-verification/RT-33/RT-33-I64-TWO-ERROR-ORDER.md) checks exact emitted bodies over the full I64 numerator domain and distinguishes a changed first error from a weakened provider declaration. The [I64 call premise reuse replay](research/formal-verification/RT-33/RT-33-I64-CALL-PREMISE-REUSE.md) distinguishes an unused declaration from a changed consumed premise and checks restoration through publication. The [T16 refund correspondence](research/language-design/RT-01/RT-01-T16-PARTIAL-REFUND.md) checks three emitted quotient bodies with 60 ground procedures and distinguishes checked source failures from cumulative journal behavior. The [T26 transitive contract replay](research/language-design/RT-01/RT-01-T26-TRANSITIVE-REBATE.md) checks all five exact call edges at both reconciliation roots and distinguishes confirmed precondition failure from an unconfirmed modular result. The [T41 loaded sum replay](research/language-design/RT-01/RT-01-T41-NATIVE-READ-ORDER.md) checks 11,181 exact native input reads and first-failure results across three O3 projections. The [T41 loaded arithmetic replay](research/language-design/RT-01/RT-01-T41-LOADED-ARITHMETIC.md) binds signed guard proofs to the exact O3 layouts and proves the modeled overflow branch condition is false after both checks. Its [source composition](research/language-design/RT-01/RT-01-T41-LOADED-ARITHMETIC.md#composition-with-the-checked-source-prefixes) equates the normalized word loop with the exact source prefix model and checks both address encodings. The [T50 linked instruction-step replay](research/language-design/RT-01/RT-01-T50-STEP-CORRESPONDENCE.md) independently decodes and checks all 61 instruction starts in one exact ELF entry on 17,004 hardware steps and proves the unsigned premise for the single unobserved internal edge. General source-to-backend correspondence and production renderer integration remain open. The [checked scalar VIR decoder](research/formal-verification/RT-33/RT-33-NATIVE-VIR-LEAN-DECODER.md) checks exact stored source strings and modeled lowering within the restricted grammar. The broader production correspondence remains open. The [cold certificate deadline replay](research/formal-verification/RT-33/RT-33-VCG-STATE-CERTIFICATE-DEADLINE.md) distinguishes exact imported proof reuse, a binding-version change and solver timeout during the first commit. The [production FP8 classification replay](research/formal-verification/RT-33/RT-33-FP8-CLASSIFICATION-CORRESPONDENCE.md) checks both encodings over all input bytes and rejects body swaps while preserving the typed public contracts. The [exact-layout dual ABI replay](research/formal-verification/RT-33/RT-33-EXACT-LAYOUT-DUAL-ABI.md) checks both Rust and C call observations while retaining whole-archive and code-member identity separately. The [Rust metadata path replay](research/formal-verification/RT-33/RT-33-EXACT-RUST-METADATA-PATH.md) isolates source path and compiler working directory as contributors to whole-archive variation for the exact checked fixture. The [production correspondence matrix](research/formal-verification/RT-33/RT-33-PRODUCTION-CORRESPONDENCE-MATRIX.md) pins nine source profiles and checks dispatch and publication for the exact paired I64 reference and mutation. The [same-version F32 verifier replay](research/formal-verification/RT-33/RT-33-F32-VERIFIER-ARTIFACT-REUSE.md) measures fresh queries after switching the exact solver artifact and checks matched fresh catalogs. The [guarded-index linked ELF replay](research/formal-verification/RT-33/RT-33-POB025-CDYLIB-IDENTITY.md) distinguishes equal executable bytes and bounded ABI observations from the changed loadable file bytes. The [sequence-provider rebinding replay](research/formal-verification/RT-33/RT-33-SEQUENCE-PIN-REUSE.md) compares exact call obligations with a fresh provider check and observes refusal of the wrong byte. The [Record claim reuse replay](research/formal-verification/RT-33/RT-33-RECORD-CLAIM-REUSE.md) distinguishes a claim edit with unchanged solver wire from version-only reuse and checks against fresh results. The [F16 signed-zero claim replay](research/formal-verification/RT-33/RT-33-F16-ZERO-CLAIM-BOUNDARY.md) compares exact body and public obligations, rejects the broadened claim with unchanged body-query bytes, and checks both accepted native profiles across their admitted inputs.
  The [F80 copysign study](research/formal-verification/RT-33/RT-33-F80-COPYSIGN-CORRESPONDENCE.md) checks source-grounded solver roles, ordinary publication and exact native observations.
  [Study `backend-claim-correspondence`](research/research-management/registry/stage-1.json)
- [x] Use the §1.0 comparison to isolate the effect of adding scenarios and provenance to controlled prose. Report false acceptance, missed defects, abstentions and elapsed time by requirement class and method. Reserve claims of human benefit for participant data gathered under the [controlled review protocol](research/language-design/RT-02/RT-02-CONTROLLED-REVIEW-PROTOCOL-2026-11-25.md). [Bounded grammar and automated review matrix](research/formal-verification/CONTRACT-CNL-MUTATION-MATRIX.md). The [matched scenario and provenance review](research/language-design/RT-02/RT-02-CONTROLLED-REVIEW-FACTORIAL.md) compares four automated review methods on 33 matched order and withdrawal cases, with independently checked decisions, abstentions and 4,488 wall-clock samples. Participant outcomes remain unmeasured.
  [Study `review-scenarios-provenance`](research/research-management/registry/stage-1.json)

**Design choice to evaluate.** Compare a single extensible CNL grammar with a shared clause grammar plus typed tables or traces for effects and temporal protocols. Both candidates must cover every formal clause in their declared profiles. Free-form summaries may aid navigation. Approval applies to the exact checked review packet and its formal revision. Use failures from the [round-trip mutation pilot](research/language-design/RT-02/RT-02-CLAUSE-ROUNDTRIP-AND-MUTATION-2026-11-25.md) to test the distinction between rendering fidelity and agreement with requirements.

## 1.4 Core language semantics (RT-03)

**Estimated research complexity:** **7/10** — substantial remaining work on source correspondence, effects, paths, calls, cancellation, resources, and independent review.

- [x] Compare profiles A–D on identical programs. For each profile, connect typed calls, resource returns, cleanup, bounded recursion, actor progress and branch conditions to the parsed source. Check branch coverage against the extracted control flow and expose effect order and payloads. [Bounded parsed source comparison](research/language-design/RT-03/RT-03-PARSED-RESOURCE-PROFILES.md).
  [Study `parsed-resource-profiles`](research/research-management/registry/stage-1.json)
The [hosted semantic evidence recheck](research/language-design/RT-03/RT-03-04-HOSTED-SEMANTIC-EVIDENCE-RECHECK.md) replays exact solver resource limits, source cleanup and independent interpreter comparisons. Complete the remaining source composition for cross-call ownership, asynchronous cancellation, divergent cleanup and termination budgets, preserving unknowns.

- [ ] Preserve satisfiable, infeasible and unresolved paths across mutation, revision changes and resource exhaustion before extending the expression fragment. Compose cross-call unwinding, transfer and return of ownership, asynchronous cancellation, divergent cleanup and exhausted termination budgets in one parsed workload. Check revisions and keep timeouts and unknown paths visible. [Evidence](research/language-design/RT-03/RT-03-04-HOSTED-SEMANTIC-EVIDENCE-RECHECK.md) The [native ownership and cleanup replay](research/language-design/RT-03/RT-03-PARSED-OWNERSHIP-CLEANUP.md) observes real cross-call unwind and cancellation in the same package, tracks the divergent control as unknown and separates the program counter from the missing analyzer budget. The [exact cleanup analysis budget replay](research/language-design/RT-03/RT-03-PARSED-CLEANUP-ANALYSIS-BUDGET.md) distinguishes real scalar solver exhaustion from the absent cleanup termination obligations. The [parsed cleanup panic replay](research/language-design/RT-03/RT-03-PARSED-CLEANUP-PANIC.md) observes the ordinary destructor, outer cleanup and process outcomes through two exact provider bindings. The [ordinary cleanup process budget replay](research/language-design/RT-03/RT-03-PARSED-CLEANUP-PROCESS-BUDGET.md) exercises the exact revised fuel and reaches a required ordinary process timeout after cancellation and ownership return. Maintained termination analysis of the composed cleanup remains open. The [Source-loop budget analysis](research/language-design/RT-03/RT-03-PARSED-CLEANUP-TERMINATION.md) derives bounded finite work and a conditional cleanup cycle from both source revisions, with independent Lean facts and matched archived native paths. Maintained admission stays open.
  [Study `source-paths-and-cleanup`](research/research-management/registry/stage-1.json)
- [x] Cross-check profile observations against an independent model and identify when each evaluation order and effect model is defensible. Cross-check the combined failure and cancellation workload with an independent interpreter or formal model. Report any disagreement in effect order, resource disposition or progress and revise the recommendation under the tested assumptions. [Evidence](research/language-design/RT-03/RT-03-PARSED-RESOURCE-PROFILES.md) The [combined profile replay](research/language-design/RT-03/RT-03-PROFILE-FAILURE-CANCELLATION.md) checks cancellation and cleanup failure with an independent model across all four candidates, preserving ordered effects, unsettled ownership and bounded progress.
  [Study `execution-profile-oracles`](research/research-management/registry/stage-1.json)

### 1.4.1 Type, effect, ownership, and capability alternatives (RT-04)

**Estimated research complexity:** **8/10** — several mutually constraining systems must form one coherent static and runtime model.

- [x] Compare candidate capability issuers and trust policies on platform-specific grant, transfer and concurrent revocation scenarios. Identify operations each policy would admit or reject. [Linux descriptor and Cortex-M3 revocation replay](research/language-design/RT-04/RT-04-PLATFORM-ISSUER-REPLAY.md). The [matched issuer schedules](research/language-design/RT-04/RT-04-MATCHED-ISSUERS.md) compare two issuer processes and three trust policies with a separate oracle for grant, transfer and withdrawal.
  [Study `capability-issuers`](research/research-management/registry/stage-1.json)
- [x] Test complete parsed call graphs, control flow and path conditions jointly with effect-row unification and handler coverage. The [native cancellation visibility comparison](research/language-design/RT-04/RT-04-CANCELLATION-VISIBILITY.md) completes the bounded before/after rollback discriminator, and the [hosted semantics recheck](research/language-design/RT-03/RT-03-04-HOSTED-SEMANTIC-EVIDENCE-RECHECK.md) records current source and scope evidence. [Bounded parsed effect-row fixture](research/language-design/RT-04/RT-04-PARSED-EFFECT-ROW.md).
  [Study `parsed-effect-rows`](research/research-management/registry/stage-1.json)
- [x] Vary candidate hash-bearing fields one at a time. Compare proof reuse against fresh checks and report unsafe reuse or unnecessary invalidation. Reconcile the findings with RT-05 identity and RT-07 proof boundaries, then recommend which fields and proof-transfer rules to retain. The [scoped action replay](research/toolchain-and-collaboration/RT-11/RT-11-REGISTRY-ACTION-BOUNDARIES.md) covers registry, edition, proof tool, local edits and bound premises. The [proof-field matrix](research/formal-verification/RT-32/RT-32-PROOF-FIELD-REPLAY.md) compares 14 one-field changes with fresh proof checks and a finite observation oracle. It recommends exact identities and scoped transfer evidence, with general production transfer rules still open.
  [Study `proof-reuse-fields`](research/research-management/registry/stage-1.json)

## 1.5 Prior-art study for semantic representation and identity

Compare the candidate models to published alternatives on the same rename, recursive-call and replacement cases. Identify the assumptions needed to transfer a result.

The [Unison identity replay](research/toolchain-and-collaboration/RT-15/RT-15-UNISON-IDENTITY-REPLAY.md) checks term identity across renames, replacement and recursive-component edits. It links the matching LLMLang scalar rebind evidence and records a symmetry case rejected by the pinned UCM.

- [x] Determine which published identity rules preserve LLMLang references through rename, recursion and replacement. Run the matching recursive and rename cases on LLMLang candidates, including symmetric members. Compare encodings and check that each member and affected caller resolves as expected. [Evidence](research/toolchain-and-collaboration/RT-15/RT-15-UNISON-IDENTITY-REPLAY.md) The [recursive identity transfer](research/toolchain-and-collaboration/RT-15/RT-15-RECURSIVE-IDENTITY-TRANSFER.md) compares exact Unison archive observations with two LLMLang candidate encodings and checks affected callers under symmetric and symmetry-breaking edits.
  [Study `recursive-identity-transfer`](research/research-management/registry/stage-1.json)

**Exit criteria:** publish the cross-checked semantic object model, identity table, canonicalization proposal, contract compatibility vocabulary and evidence model. Link remaining choices and recommendations to [open design questions](PLAN.md#open-design-questions).

---

# Stage 2 — Formal semantics and verification foundation

[Research results](RESEARCH.md#stage-2--formal-semantics-and-verification-foundation)

**RT-36 — Formal verification assumptions, trust boundaries and conditional proof management (P0; research proposed).** [RT-36 — Formal Verification Assumptions, Trust Boundaries and Conditional Proof Management](research/formal-verification/RT-36/RT-36-FORMAL-VERIFICATION-ASSUMPTIONS-AND-TRUST.md); [Issue #436](https://github.com/aivibeflow/LLMLang/issues/436). Exit: typed premise and authorization model, status/closure semantics, independently checked conditional/discharge pilot, exact binding and revocation tests, adversarial benchmark, reproducible evidence and a separate technical review under [§2](#autonomous-research). Keep local theorem checks, system closure and policy admission distinct.

- [ ] Determine when a conditional theorem can support a claim about the selected implementation. Independently replay premise discharge and revocation against exact bindings under competing policies. Record local proof, transitive closure and publication outcomes separately for stale, missing and conflicting evidence. [Evidence](research/formal-verification/RT-36/RT-36-TOOLCHAIN-VERDICT-REPLAY.md) The [local proof and revocation replay](research/formal-verification/RT-32/RT-32-CONDITIONAL-PROOF-PUBLICATION-AUTHORITY.md) separates Lean, exact transitive evidence and SQLite publication across two policies. Production issuer authority remains open. The [portable provider closure replay](research/formal-verification/RT-32/RT-32-PORTABLE-PROVIDER-CLOSURE.md) separates a verified local caller from target-wise admission and refusal for a delegated provider. The [ordinary provider premise lifecycle](research/formal-verification/RT-32/RT-32-ORDINARY-PORTABLE-PREMISE-LIFECYCLE.md) separates unchanged local verification from fresh proof context admission across provider revisions and checks missing, conflicting and stale inputs. The [Two-edge premise authority replay](research/formal-verification/RT-32/RT-32-TWO-EDGE-PREMISE-AUTHORITY.md) checks exact stored caller and edge identities in two Lean builds and separates independent local rotation and withdrawal outcomes by premise.
  The [premise-impact study](research/formal-verification/RT-36/RT-36-PREMISE-IMPACT.md) tests selective invalidation against a fresh oracle in a bounded model; issuer and live publication replay remain open.
  [Study `conditional-proof-authority`](research/research-management/registry/stage-2.json)

**RT-33 — Proof backend selection and verification orchestration (P0; comparative experiments in progress).** Investigate a backend-independent Contract IR / proof-obligation pipeline that classifies obligations and selects or combines Lean, SMT, TLA+, or other engines using explicit capability profiles. Define conservative abstention, translation correspondence, trust boundaries, cross-backend evidence composition, result states, provenance, and incremental invalidation. Evaluate using the contract formalization corpus plus state-transition/concurrency cases. This generalizes RT-32; it does not make Lean the universal verifier or select any backend as normative. See [RT-33](research/formal-verification/RT-33/RT-33-PROOF-BACKEND-SELECTION-AND-ORCHESTRATION.md) and [issue #390](https://github.com/aivibeflow/LLMLang/issues/390). The [kernel-checked symbolic correspondence](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/SYMBOLIC-TRANSITION-CORRESPONDENCE.md) covers every register-state boundary in the Lean transition model for arbitrary integer inputs. The [Lean-owned SMT query experiment](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/SYMBOLIC-SMT-QUERY.md) emitted the proved typed mismatch predicate as SMT-LIB for three controls and replayed the solver model. Source representation, general SMT-LIB denotation, and checked certificates remain open.

**RT-33 benchmark expansion:** establish a multi-label Proof Obligation Benchmark that separates obligation forms from semantic domains, covers boundary/negative/conditional/composed cases, and evaluates obligation generation, backend planning, translation correspondence, verification, evidence aggregation, and abstention independently. Start with a small representative seed set; the up-to-80-case matrix is a coverage target, not a fixed quota. See [benchmark](research/formal-verification/RT-33/PROOF-OBLIGATION-BENCHMARK.md) and [case template](research/formal-verification/RT-33/PROOF-OBLIGATION-BENCHMARK-TEMPLATE.md). Proposed [executable seed corpus](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/README.md) and follow-up experiments are tracked under LL-029.

**Order:** after the semantic objects and contract boundaries from Stage 1 are stable enough to formalize.  
**Purpose:** make language meaning precise and ensure that verification claims are independently checkable.

## 2.0 Automatic complexity inference and resource verification (RT-34)

**Priority:** P0 foundations and pilot, P1 advanced domains. Compare candidate cost models and check how closely they describe the implementation. [RT-34](research/formal-verification/RT-34/RT-34-AUTOMATIC-COMPLEXITY-INFERENCE.md) · [Benchmark plan](research/formal-verification/RT-34/RT-34-COMPLEXITY-BENCHMARK.md) · [Issue #412](https://github.com/aivibeflow/LLMLang/issues/412).

The [CX-19 independent adjudication](research/formal-verification/RT-34/RT-34-CX19-INDEPENDENT-ADJUDICATION.md) completes the 14-case pointwise comparison and records two additional checked incompleteness controls. Cost extraction for real programs and broader profile correspondence remain open.

- [x] Derive expected labels for all 14 provisional CX-19 cases from cost rules, assumptions and witnesses before comparing analyzer verdicts. The independent table agrees with all 14 recorded dispositions, retaining conditional, excluded and unknown cases. Both derivations share the abstract cost rules. Neither derives them from arbitrary LLMLang programs. [Evidence](research/formal-verification/RT-34/RT-34-CX19-INDEPENDENT-ADJUDICATION.md)
  [Study `cx19-independent-labels`](research/research-management/registry/stage-2.json)
- [x] Compare cost inference methods on independently labeled cases and distinguish finite agreement from proof over the stated input domain. The 14-case matrix separates proof and refutation precision, false proofs, missed violations, conditional results, abstentions and exclusions. Treating finite agreement as proof would yield four false proofs. The delayed violation first appears at 33, beyond the sample ending at 12. Two separate Lean controls expose an unproved valid inequality and a first violation at 71 beyond the symbolic search limit of 64. [Evidence](research/formal-verification/RT-34/RT-34-CX19-INDEPENDENT-ADJUDICATION.md)
  [Study `cx19-inference-comparison`](research/research-management/registry/stage-2.json)

**Dependencies:** RT-03/04 semantics and types, RT-07/08 evidence, RT-05/11 identities and caching, RT-26 enforcement and RT-32/33 proof generation and orchestration.

**Exit criteria:** publish reproducible comparisons, the outcome of cost proof checks with explicit bounds and assumptions, evidence of source correspondence and recommendations for each supported cost model. Identify where correspondence remains unproved.

## 2.1 Formal semantics of the language

**Estimated research complexity:** **8/10** — requires a precise executable semantics and correspondence with source programs.

Specify candidate rules for composing language fragments. Compare the source, reference semantics and backend observations for the same programs and isolate mismatches. The [CF-007 and CF-008 qualification](research/formal-verification/CONTRACT-FORMALIZATION-CORPUS/COMPOSITION-QUALIFICATION.md) checks scoped composition laws and discriminating source-model mutations. Actual lowering and foreign assumptions remain separate.

- [x] Check that composing verified fragments preserves the observations of the original program. For the same composed inputs compare the reference trace with the lowered program through short writes, failure and retry. Isolate any mismatch and identify which foreign contracts the result assumes. [Evidence](research/formal-verification/CONTRACT-FORMALIZATION-CORPUS/COMPOSITION-QUALIFICATION.md) The [ordinary native CF-008 replay](research/formal-verification/CONTRACT-FORMALIZATION-CORPUS/CF-008-NATIVE-PREFIX.md) checks 5,186 exact traces and premature success under staged foreign calls. The [ordinary native CF-007 replay](research/formal-verification/CONTRACT-FORMALIZATION-CORPUS/CF-007-NATIVE-COMPOSITION.md) checks 432 archived finance inputs and detects 80 additional floor-fee discrepancies in exact call arguments.
  [Study `fragment-composition`](research/research-management/registry/stage-2.json)

## 2.2 Proof architecture and proof boundary

**Estimated research complexity:** **8/10** — includes trusted computing base, assumptions, evidence scope, and compositional proof boundaries.

Check frontend correspondence and enumerate trusted dependencies for each proof route. Reproduce the [Logos verdict audit](research/formal-verification/RT-07/RT-07-LOGOS-VERDICT-PROOF-2026-11-25.md). Compare a proof that relies on native computation with a restricted set of independently checked rules. Report affected claims, unsupported cases and a recommendation on trust. The [resumed Logos rebuild and comparison](research/formal-verification/RT-07/RT-07-LOGOS-VERDICT-PROOF-2026-11-25.md#resumed-build-and-restricted-comparison) reproduce both proof boundaries and the exact source-composition axiom receipt.

- [x] Identify the trust needed for the pinned Logos verdict and a restricted affine proof. The resumed build reproduced the full source verdict and its native axioms. The restricted checker used only standard Lean axioms, identified unsupported controls and documented the resulting policy choice. [Evidence](research/formal-verification/RT-07/RT-07-LOGOS-VERDICT-PROOF-2026-11-25.md)
  [Study `logos-proof-dependencies`](research/research-management/registry/stage-2.json)

## 2.3 Lean, Logos, SMT, and solver integration

**Estimated research complexity:** **8/10** — solver behavior, proof evidence, timeout/UNKNOWN handling, and source binding must be validated.

Extend source correspondence and exercise each certificate profile with valid, mismatched and malformed proofs. Record exactly which upstream assumptions each verdict requires and how the verdict changes when trust is withheld. The [bounded CPC and affine replay](research/formal-verification/RT-07/RT-07-CERTIFICATE-TRUST-REPLAY.md) records exact valid, mismatched and malformed outcomes, and compares the archived full verdict assumptions under three explicit policies.

- [ ] Check how far each certificate verdict establishes the source claim. For each admitted certificate profile trace source terms through the encoder and parser. Replay valid proofs and malformed or mismatched controls with each required premise withheld, and identify unsupported translations. [Evidence](research/formal-verification/RT-07/RT-07-CERTIFICATE-TRUST-REPLAY.md) The [Alethe construction premise replay](research/formal-verification/RT-07/RT-07-ALETHE-CONSTRUCTION-PREMISES.md) checks essential bounds and exact source mutations for one copied-field profile. Other certificate profiles remain open. The [zip Boolean certificate replay](research/formal-verification/RT-07/RT-07-ZIP-BOOLEAN-CERTIFICATE.md) joins exact source and encoder assertions to the certificate and verifies a cold package recheck. The [Logos native axiom origins audit](research/formal-verification/RT-07/RT-07-LOGOS-NATIVE-AXIOM-ORIGINS.md) maps 2,118 exact native axioms to compiled origin modules and records why the standard policy refuses both roots. The [nested construction certificate replay](research/formal-verification/RT-07/RT-07-NESTED-CONSTRUCTION-CERTIFICATES.md) checks distinct left and right obligations with identical proof bytes and refuses stale and malformed evidence. The [ordinary certificate profile inventory and first-event replay](research/formal-verification/RT-07/RT-07-CERTIFICATE-ADMISSION-PROFILES.md) distinguishes two admitted certificate formats and checks cold replay of the same proof against separate exact first-event obligations. The [mixed boolean and numeric alethe premises replay](research/formal-verification/RT-07/RT-07-ALETHE-MIXED-STATE-PREMISES.md) checks exact ordinary state construction and a cold independent certificate replay, with separate controls for the copied Boolean and unsigned lower bound. The [Mutable cursor certificate boundary](research/formal-verification/RT-07/RT-07-MUTABLE-CURSOR-CERTIFICATE-BOUNDARY.md) separates a cold independently checked Boolean certificate from an ordinary integer cursor obligation that requires a fresh solver run, and checks exact native O0 and O3 observers.
  [Study `certificate-source-correspondence`](research/research-management/registry/stage-2.json)

## 2.4 Verified SPG-to-Lean pipeline (RT-32)

**Estimated research complexity:** **9/10** — requires a sound connection between authoritative LLMLang semantics, typed SPG, generated Lean terms, proof obligations, and independently checked evidence.

**Research brief:** [RT-32 — Verified SPG-to-Lean Pipeline](research/formal-verification/RT-32/RT-32-VERIFIED-SPG-TO-LEAN-PIPELINE.md). Coordinate with RT-03/05/07/08/09/11/24. This is a Toolchain/formal-verification research goal, not a new LLMLang surface-language feature or a decision to make Lean the runtime.

Test candidate decoders for production inputs, check source correspondence across profiles and compare issuer and deployment options under rotation, revocation and replay.

**Criteria for a verified translation.** A non-trivial function is translated from SPG without a separately authored Lean implementation; generated obligations cover its declared contract and termination; the Lean kernel checks the proof; source-to-Lean correspondence covers the admitted subset; adversarial fixtures reject incorrect or stale evidence; provenance binds proofs to exact semantic and toolchain identities; conditional caller proofs remain visibly unproven until every dependency is discharged through compatible checked evidence.

- [ ] Verify that the Lean proof applies to the exact program represented by the SPG. Generate contract and termination obligations directly from a production SPG example. Check source correspondence and kernel acceptance for the declared profile, with a changed body as a negative control. Replay stale, rotated and revoked issuer evidence against the same caller. Withhold closure while any exact callee obligation lacks compatible evidence. [Evidence](research/formal-verification/RT-32/RT-32-GENERATED-MUTUAL-TERMINATION-2026-11-24.md) The [ordinary Toolchain countdown](research/formal-verification/RT-32/RT-32-PRODUCTION-SPG-COUNTDOWN.md) checks exact stored SPG obligations in Lean. Both ordinary proof obligations remain unsupported in the publication route. The [stored callee issuer study](research/formal-verification/RT-32/RT-32-STORED-CALLEE-ISSUER-BOUNDARY.md) binds one ordinary persisted call and two actual Lean kernels, and compares eleven offline applicability cases. Deployed issuer retirement remains open. The [published acyclic SPG replay](research/formal-verification/RT-32/RT-32-PRODUCTION-ACYCLIC-RANK.md) checks source-derived contract and rank obligations for two ordered calls and compares all three native inputs. The issuer transition criterion remains open. The [stored callee checker replay](research/formal-verification/RT-32/RT-32-STORED-CALLEE-CHECKER-REPLAY.md) pins one unchanged callee obligation across independently captured checker queries and checks missing-checker refusal with retained historical runs.
  [Study `spg-lean-translation`](research/research-management/registry/stage-2.json)

## 2.5 Correctness of optimization and translation

**Estimated research complexity:** **9/10** — semantic preservation across lowering and optimization needs version-pinned corpora and independent validation.

**Prior art:** Lean, SMT solvers, TLAPS, Dafny, K Framework, Vellvm, Alive2.

Extend source, graph and backend correspondence and integrated CI coverage. Compare proof policies on preserved cases and on transformations that change observable effects.

**Criteria for a preservation claim.** A small, executable reference semantics; at least one end-to-end, independently checked proof path with explicit assumptions; a documented trusted computing base; reproducible CI validation.

- [ ] Determine when an optimization preserves source values, errors and ordered effects. Connect the source and graph to the optimized artifact on the same executable reference cases. Reproduce an independent end-to-end proof in CI, list trusted steps and report which effect-changing controls each policy rejects. [Evidence](research/compiler-and-translation/RT-13/RT-13-LLVM-CHECKED-ADD-SYMBOLIC-2026-11-25.md) The [ordinary compiler checked-add replay](research/compiler-and-translation/RT-13/RT-13-PRODUCTION-CHECKED-ADD.md) binds exact SPG, generated Rust and observed ELF effects on 4,596 inputs per artifact. The new callback slot observation reveals early stores; same-revision end-to-end proof in hosted CI remains open. The [ordinary read-occurrence replay](research/compiler-and-translation/RT-13/RT-13-PRODUCTION-READ-OCCURRENCES.md) compares one exact graph dependency with two native read effects under both optimization levels. The [linked read-occurrence slice replay](research/compiler-and-translation/RT-13/RT-13-PRODUCTION-READ-OCCURRENCE-SLICES.md) joins simultaneous optimized IR and exact linked export bytes with independent native traces. The [T41 binary arithmetic path replay](research/language-design/RT-01/RT-01-T41-BINARY-ARITHMETIC-PATHS.md) independently decodes both exact archived ELF paths and preserves separate arithmetic and ordered-read controls. The [Independent T41 archived proof replay](research/language-design/RT-01/RT-01-T41-HOSTED-REPLAY.md) reproduces both seeds and rejects changed proof identities locally and through an independent read-only PR workflow with verified archive bytes.
  The [F80 copysign study](research/formal-verification/RT-33/RT-33-F80-COPYSIGN-CORRESPONDENCE.md) checks the selected O3 word operation with Lean and both linked artifacts on a bounded native carrier.
  The [archived F80 byte decoder](research/formal-verification/RT-33/F80-OPTIMIZED-BYTE-DECODER-01/REPORT.md) checks the exact linked symbol span and its signed-zero control; the source-to-loaded proof and matching hosted evidence remain open.
  The [ordered error and record replay](research/compiler-and-translation/RT-13/OPTIMIZED-SOURCE-CORRESPONDENCE-01/REPORT.md) checks the selected scalar and record bodies against optimized linked bytes and exposes an allowed change from error to success. Hosted proof remains open.
  [Study `optimization-preservation`](research/research-management/registry/stage-2.json)

---

<a name="dafny-language-and-verification-transfer-study-cross-cutting-stage-2"></a>

## 2.6 Dafny language and verification transfer study (cross-cutting; Stage 2)

- [x] Use [P01–P05](plan-dafny.md#3-shared-acceptance-corpus) to compare equivalent obligations and proof guidance. Run matched agent trials with pinned settings where available. Always compare the required annotations, diagnostics and ability to reject the supplied mutations. Record unsupported cases. Report agent performance separately. Leave human readability unmeasured. The [Dafny reference corpus](research/formal-verification/RT-07/RT-07-DAFNY-ACCEPTANCE-CORPUS.md) checks all five cases and their faults with both bundled Z3 versions. The [P02–P05 transfer boundary study](research/formal-verification/RT-07/RT-07-DAFNY-TRANSFER-BOUNDARIES.md) checks 15 Lean obligations and witnesses, plus four native comparisons. The [native P01 overlap replay](research/formal-verification/RT-07/RT-07-DAFNY-P01-NATIVE-OVERLAP.md) compares the typed copy with the entry-state oracle at both optimizations and checks the direction and frame obligations in Lean. The [P02 native search replay](research/formal-verification/RT-07/RT-07-DAFNY-P02-NATIVE-SEARCH.md) proves completeness for the recursive model and compares exact indices, a finite omission fault and the Dafny progress control with the production loop. The [P04 native link replay](research/formal-verification/RT-07/RT-07-DAFNY-P04-NATIVE-LINK.md) checks independent reciprocity and frame controls and proves local preservation for the abstract update. The [P05 recursive tree replay](research/formal-verification/RT-07/RT-07-DAFNY-P05-NATIVE-TREE.md) checks exact native self-binding, prior-child rank and checked count conversion with the Dafny wrong-subtree control. The [P03 native sort replay](research/formal-verification/RT-07/RT-07-DAFNY-P03-NATIVE-SORT.md) checks ordering, multiplicity and frame over 79,456 executions per variant and optimization. The [P05 flat-arena proof](research/formal-verification/RT-07/RT-07-DAFNY-P05-ARENA-PROOF.md) connects two exact recursive subjects to the mathematical count and rank under an explicit physical-cell representation. The [P01 snapshot proof](research/formal-verification/RT-07/RT-07-DAFNY-P01-SNAPSHOT-PROOF.md) proves the copy and frames for the exact two-phase body and exhibits the shifted-write fault. The [P03 ordered-pass proof](research/formal-verification/RT-07/RT-07-DAFNY-P03-ORDERED-PASSES.md) checks the minimum scan, exact physical stores, all budgeted frame and permutation obligations, and final ordering for the interpreted reference subject. The [P02 signed-loop proof](research/formal-verification/RT-07/RT-07-DAFNY-P02-SIGNED-LOOP.md) ties the exact three typed subjects to signed midpoint arithmetic, the read trace and the two lower-update faults. The [P04 flat-arena proof](research/formal-verification/RT-07/RT-07-DAFNY-P04-ARENA-PROOF.md) binds the exact two-store and unilateral subjects to signed cell addresses, their physical frame, and the reciprocity boundary between the two stores. The [guidance and diagnostic comparison](research/formal-verification/RT-07/RT-07-DAFNY-GUIDANCE-DIAGNOSTICS.md) completes the scoped technical comparison with 24 single-hint deletions on both Dafny profiles and fresh Toolchain reports for all five matched reference and fault pairs. General source proofs and matched live agent comparisons remain open. The live comparison is unmeasured under [§8.3](#external-evidence-and-approval-dependencies).
  [Study `dafny-proof-guidance`](research/research-management/registry/stage-2.json)

**Deliverable:** construct-by-construct transfer matrix, candidate contract and syntax proposal, reproducible example corpus, and recommendation on Dafny reuse versus an independent LLMLang verifier. Show which translations preserve the properties of each example and identify the assumptions behind each recommended transfer. The [P01–P05 evidence comparison](research/formal-verification/RT-07/RT-07-DAFNY-NATIVE-TRANSFER.md) records corresponding clauses, negative controls and the scoped reuse recommendation across the exact Dafny and LLMLang observations.

## 2.7 Native Verification IR and certified VCG

**Decision:** [ADR-082](draft/adr/082-native-verification-ir-and-vcg.md) accepted; implementation, proof and migration **open**.
**Coordination:** RT-07, RT-32, RT-33, RT-36, LL-028 and LL-029; [research protocol](research/formal-verification/RT-33/NATIVE-VCG-RESEARCH.md).

- [x] VCG-01: inventory existing scalar/state/native obligations and failure/publication behavior; freeze pinned positive/negative fixtures. Define scope and independent semantic oracle. The [frozen scalar baseline](research/formal-verification/RT-33/RT-33-NATIVE-VCG-BASELINE.md) replays 25 exact inputs and individual legacy procedure dispositions. The [state and native route inventory](research/formal-verification/RT-33/RT-33-NATIVE-VCG-ROUTE-INVENTORY.md) binds the exact route sources, seven maintained production scenarios and the archived native, temporal and admission controls for the initial comparison profile.
  [Study `vcg-01-baseline`](research/research-management/registry/stage-2.json)
- [x] VCG-02: define versioned typed VIR derived from SPG; compare existing relational query IR, checked arithmetic, source/contract identities and semantics. Formalize unsupported construct rejection in the initial scalar profile. The [restricted typed SPG replay](research/formal-verification/RT-33/RT-33-NATIVE-VIR-SPG.md) and [checked Lean decoder](research/formal-verification/RT-33/RT-33-NATIVE-VIR-LEAN-DECODER.md) bind exact stored scalar subjects to the checked model. The [versioned subject admission replay](research/formal-verification/RT-33/RT-33-VIR-SUBJECT-BINDING.md) independently tests 19 refusal controls against fresh production readback and compares the typed source view with the relational Query IR.
  [Study `vcg-02-typed-vir`](research/research-management/registry/stage-2.json)
- [x] VCG-03: implement local native generation for the initial scalar profile; compare WP, SP and a single-assignment join, prove the basic local rules and check non-vacuity and complete enumeration. The [checked local path model](research/formal-verification/RT-33/RT-33-NATIVE-VCG-PATHS.md), [transformer comparison](research/formal-verification/RT-33/RT-33-NATIVE-VCG-TRANSFORMERS.md) and [first-order generator](research/formal-verification/RT-33/RT-33-NATIVE-VCG-SYMBOLIC-PATHS.md) provide checked generation and 246 independent transport observations. The [source attribution evidence](research/formal-verification/RT-33/RT-33-VCG-SOURCE-ATTRIBUTION.md) binds all emitted paths for the three exact stored subjects and independently checks four fault controls. Production integration remains in the later stages.
  [Study `vcg-03-local-generation`](research/research-management/registry/stage-2.json)
- [ ] VCG-04: implement modular calls, pinned provider and public refinement, frame/effect rules, loops and recursion with separate termination obligations. Expand by admitted profile. The [pinned I64 call rule](research/formal-verification/RT-33/RT-33-NATIVE-VCG-CALL.md) independently checks a single pure forwarding call across four exact archived contracts, including the difference between a permitted abstract failure and a concrete outcome. The [loop obligation study](research/formal-verification/RT-33/RT-33-NATIVE-VCG-LOOP.md) checks separate frame, progress and rank obligations on the exact archived T42 source interpretations. The [recursion study](research/formal-verification/RT-33/RT-33-NATIVE-VCG-RECURSION.md) checks well-founded call edges for the two exact flat-arena sources and distinguishes distinct argument obligations under the same self-edge. The [projected exclusive call study](research/formal-verification/RT-33/RT-33-VCG-PROJECTED-CALL.md) completes the initial modular profiles with exact source and contract bindings for ordered read boundaries, writes, frames and exit checks. General proofs for arbitrary modular bodies and production integration remain open. **Remaining work.** Exercise the native generator on the admitted call, loop and recursion inputs. Compare its emitted obligations with the checked rules for provider conformance, public refinement, frames, effects and separate termination checks. Verify that a missing obligation or a changed provider, write path or rank invalidates the corresponding result. The [exact two-call study](research/formal-verification/RT-33/RT-33-VCG-TWO-CALL-SITES.md) separates a source-confirmed second-call failure from an unconfirmed wider abstract premise and checks 55 detached obligations. Native loop, recursion, frame and rank coverage remain open. The [returned-field replay](research/formal-verification/RT-33/RT-33-VCG-RETURNED-FIELD.md) follows exact body and public roles and checks all 65,536 native inputs for the same returned-field relation. The [vector-tail frame replay](research/formal-verification/RT-33/RT-33-VCG-VECTOR-TAIL-FRAME.md) checks generic append and a concrete caller against independent length, prefix and nominal tail observations and preserves the unsupported generic caller boundary. The [Cross-parent state write replay](research/formal-verification/RT-33/RT-33-VCG-CROSS-PARENT-WRITES.md) joins exact generated obligations with two write steps and independently rejects missing or mismatched write-scope evidence. The [Ordinary lazy split loop replay](research/formal-verification/RT-33/RT-33-VCG-SPLIT-LOOP-RANK.md) checks four emitted loop arms and independent rank and progress controls. Separate ordinary termination and recursion obligations remain open.
  The [repeated staged observation study](research/formal-verification/RT-33/RT-33-VCG-REPEATED-OBSERVATION.md) checks exact separate observation roles and a failed intermediate-state obligation with the same final state.
  The [ordinary filter budget study](research/formal-verification/RT-33/RT-33-VCG-FILTER-BUDGET.md) checks a native loop result and distinguishes emitted counterexamples from exhausting the supported generation scope.
  The [ordinary modular VCG comparison](research/formal-verification/RT-33/RT-33-VCG-MODULAR-WAVE.md) checks state and iterator mutations, while exact recursion refuses at authoring and omission controls remain auditor-only.
  [Study `vcg-04-modular-generation`](research/research-management/registry/stage-2.json)
- [x] VCG-05: implement solver-independent typed VCs and direct Z3/cvc5 adapters. Bind query polarity/assumptions and replay witnesses, including unknown, timeout, crash and malformed evidence. The [direct scalar SMT replay](research/formal-verification/RT-33/RT-33-NATIVE-VCG-DIRECT-SMT.md) compares 23 explicitly scoped queries, 22 replayed SAT values and two response-class controls using the reused typed terms. The [process follow-up](research/formal-verification/RT-33/RT-33-NATIVE-VCG-PROCESS.md) checks concurrent tool replies, separate failure dispositions and cold recovery on fixed queries. The [symbolic solver follow-up](research/formal-verification/RT-33/RT-33-NATIVE-VCG-SYMBOLIC-SMT.md) binds 40 path questions and independently replays all 34 witnesses, including explicit admission and overlap faults. The [independent exact wire audit](research/formal-verification/RT-33/RT-33-VCG-SMT-WIRE-AUDIT.md) completes the initial scalar profile by checking all 40 request bindings, 34 raw SAT projections and ten refusal controls. Certified UNSAT admission and production integration remain later stages.
  [Study `vcg-05-direct-smt`](research/research-management/registry/stage-2.json)
- [x] VCG-06: implement independent checker routes; prove/check exact query correspondence, certificate assumptions and evidence distinctions. Integrate native/foreign trust and PDG closure. The [independent scalar kernel replay](research/formal-verification/RT-33/RT-33-NATIVE-VCG-INDEPENDENT.md) checks 23 exact wire bindings and re-derives 34 theorem results with stale-scope, polarity and false-witness controls. The [checker dependency graph](research/formal-verification/RT-33/RT-33-VCG-CHECKER-PDG.md) completes the initial scalar routes with 12 exact kernel closures and 24 matched CPC runtime verdicts whose foreign trust premise remains explicit. Production evidence admission remains open.
  [Study `vcg-06-independent-checking`](research/research-management/registry/stage-2.json)
- [x] VCG-07: bind versioned native generation to proof identities and cache keys; compare invalidation and reuse with full regeneration and proof replay. The [scoped scalar reuse experiment](research/formal-verification/RT-33/RT-33-NATIVE-VCG-REUSE.md) checks nine requests against clean Lean replay and exposes false formula-only reuse after widening a domain. The [versioned regeneration study](research/formal-verification/RT-33/RT-33-VCG-REGENERATION-CACHE.md) completes the initial profile with ten exact requests compared against clean emission, query rendering and Lean replay. Production cache integration remains open.
  [Study `vcg-07-generation-cache`](research/research-management/registry/stage-2.json)
- [ ] VCG-08: run the paired differential benchmark against optional Boogie/Why3 and an independent semantics oracle; report unsupported, disagreement, coverage, cost and diagnostics without assuming external tools are correct. The [paired scalar experiment](research/formal-verification/RT-33/RT-33-NATIVE-VCG-PAIRED.md) compares exact live conformance and publication with typed direct checks on three reference/fault pairs and one explicit abstention. The [Why3 differential follow-up](research/formal-verification/RT-33/RT-33-VCG-WHY3-DIFFERENTIAL.md) completes the initial paired scalar cohort with six named Why3 exports, independently replayed disagreements and 72 measured command invocations across four routes. The [Boogie 3.5.5 replay](research/formal-verification/RT-33/RT-33-BOOGIE-355-NUGET-REPLAY.md) binds the reference command to its public package and replays all six paired named obligations. **Remaining work.** Extend the matched comparison to all required families, including composition, termination, missing obligations, evidence admission, incremental reuse and deployment. Count omissions, unsupported cases, disagreements and false decisions. Measure generation, encoding, solving, certificate checking, total elapsed time and peak memory separately. Report obligation sizes, cache behavior and diagnostics under matched cold and warm conditions. The [paired phase timing](research/formal-verification/RT-33/RT-33-VCG-PHASE-BENCHMARK.md) measures generation, encoding, fresh solving and independent Lean replay separately in 16 matched pairs. Solver-issued certificate checking and broader benchmark families remain open. The [three-route POB-007 study](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-007-TRANSFER-COMPOSITION.md) compares complete and scoped transfer outcomes, exact native witnesses and separately replayed Why3 assumptions. The [bounded countdown trace](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-023-BOUNDED-COUNTDOWN-TRACE.md) separates a verified local step, a refused linked proof route and independently checked native observation of a six-transition prefix. The [POB-039 joint-distribution replay](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-039-FINITE-JOINT-DISTRIBUTION.md) checks pointwise native tables and proof refusals separately from the product-law premise. The [certificate phase replay](research/formal-verification/RT-33/RT-33-VCG-CERTIFICATE-PHASE.md) measures independent checker time for two exact point queries under matched cold and warm conditions and records the incomplete certificate for the full overflow request. The [paired invariant composition replay](research/formal-verification/RT-33/RT-33-VCG-COMPOSITION-PHASE.md) matches four static native and legacy verdicts, records one explicit runtime deferral and separates cache reuse from independently checked contradiction evidence. The [consumed edit benchmark](research/formal-verification/RT-33/VCG-EDIT-PHASE-01/REPORT.md) traces provider repins, state conflicts and sampled process memory. Scalar loop admission and independent deployment remain open.
  The [same-name replacement study](research/formal-verification/RT-33/CHECKED-REPLACEMENT-01/REPORT.md) checks cold File and SQLite recovery after missing overflow evidence and one valid switch. The extra Lean gate runs in a disposable conformance build. Production checked receipts remain open.
  [Study `vcg-08-paired-benchmark`](research/research-management/registry/stage-2.json)
- [x] VCG-09: prove native VCG soundness in Lean for an explicit supported fragment; bind the actual implementation or independently validate exact emitted artifacts, audit axioms and TCB. Extend coverage without claiming general correctness early. The [exact scalar guard composition](research/formal-verification/RT-33/RT-33-NATIVE-VCG-COMPOSITION.md) checks eight emitted artifacts against the Lean path model for three exact subjects and proves a dropped-overflow counterexample. The [complete emitted artifact proof](research/formal-verification/RT-33/RT-33-VCG-COMPLETE-ARTIFACT.md) completes the initial scalar fragment with exact source decoding, eight structured path bindings, full observations including final cells, postcondition transfer, and separate refusal and changed-artifact controls. Wider production correspondence remains open.
  [Study `vcg-09-fragment-soundness`](research/research-management/registry/stage-2.json)
- [ ] VCG-10: independent migration review and clean required build/install/verify/publication CI without .NET, JVM, Boogie or Why3, preserving previously supported obligations and evidence strength. Move legacy tooling to opt-in jobs only after acceptance. The [limited-discovery replay](research/formal-verification/RT-33/RT-33-NATIVE-VCG-CLEAN.md) reproduces detached scalar proof closure, distinguishes seven missing-verifier refusals from actual publication verdicts, and records the required CI dependency. The [required migration gate audit](research/formal-verification/RT-33/RT-33-VCG-MIGRATION-GATE.md) replays the current aggregate workflow predicates and qualifies an existing direct-Z3 initialized byte-prefix route with stale-query and import controls. The [cold certificate deadline replay](research/formal-verification/RT-33/RT-33-VCG-STATE-CERTIFICATE-DEADLINE.md) distinguishes exact imported proof reuse, a binding-version change and solver timeout during the first commit. The [required CI acceptance audit](research/formal-verification/RT-33/RT-33-VCG-CLEAN-CI-ACCEPTANCE.md) checks hosted use of managed tooling and locally reproduces the first maintained authoring fixture's dependency on Boogie. The [mandatory scalar call comparison](research/formal-verification/RT-33/RT-33-VCG-MANDATORY-SCALAR-CALL.md) binds the four proof roles to exact legacy source and Boogie output and independently checks their bounded outcomes. The [scalar cold-import replay](research/formal-verification/RT-33/RT-33-VCG-SCALAR-COLD-IMPORT.md) separates preserved run history from fresh proof work and independently checks the exact imported claim under strict scope. The [managed CI coverage matrix](research/formal-verification/RT-33/RT-33-VCG-MANAGED-CI-COVERAGE.md) binds all eight mandatory instances to exact test entry points and distinguishes a no-managed ownership pass from an adjacent scalar layout fixture that still requires Boogie. The [mandatory independent libc replay](research/formal-verification/RT-33/RT-33-VCG-MANDATORY-INDEPENDENT-IO.md) executes one exact I/O leaf through ordinary publication and records its retained primitive and syscall assumptions. The [restricted discovery replay](research/formal-verification/RT-33/RT-33-VCG-INDEPENDENT-IO-DISCOVERY.md) exercises ordinary publication and native execution of the same independent libc leaf with managed verifier tools omitted from discovery. The [mandatory movable errno replay](research/formal-verification/RT-33/RT-33-VCG-MANDATORY-MOVABLE-ERRNO.md) checks the retained optimized and unoptimized execution and locates the dependency on checked libc under restricted discovery. The [Required VCG migration evidence review](research/formal-verification/RT-33/RT-33-VCG-MIGRATION-EVIDENCE-REVIEW.md) compares all eight required managed groups and locates a live scalar Boogie dependency despite retained conditional evidence. The independent workload-group review meets c4 with zero of eight complete groups qualified. Clean replacement remains open under c5. The [Required F16 square-root leaf](research/formal-verification/RT-33/RT-33-VCG-REQUIRED-F16-SQRT.md) runs the unchanged mandatory leaf through a native-only execution environment and checks every binary16 result with an independent integer oracle. The [required scheduling replay](research/formal-verification/RT-33/RT-33-VCG-REQUIRED-SCHEDULING-LEAVES.md) checks ordinary native publication in three leaves and records the pinned-fiber auxiliary O3 deadline. The [required FFI replay](research/formal-verification/RT-33/RT-33-VCG-REQUIRED-FFI-LEAVES.md) checks three supported ordinary leaves with and without managed tool discovery and captures the exact unavailable-provider refusal.
  [Study `vcg-10-migration`](research/research-management/registry/stage-2.json)

**Exit:** each stage records exact revisions, profile, reproducible commands, results, unresolved assumptions and review. No implementation is considered complete by adopting the ADR. Do not replace the existing required verification gate before VCG-10; preserve exact historical receipts.

## 2.8 Self-hosted SAT/SMT solver and certified proof checking

**Decision:** [ADR-083](draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) accepted; all implementation and proof work remains open.
**Coordination:** RT-07, RT-32, RT-33, RT-36 and §2.7. Follow the [40-task implementation plan](plan-smt.md) and [research protocol](research/formal-verification/RT-33/SELF-HOSTED-SMT-RESEARCH.md).

- [x] SMT-01–06: formalize supported semantics, query binding, proof formats, TCB and independent corpus. The [solver and proof-format inventory](research/formal-verification/RT-33/RT-33-SMT-PROOF-INVENTORY.md) pins 19 public sources and compares exact tool and proof-format interfaces against the earlier evidence receipts. The [small bit-vector semantics study](research/formal-verification/RT-33/RT-33-TINY-BV-CHECKED-BOUNDARY.md) independently checks signed and unsigned addition and shifts at width four, including exact model binding and invalid counts. The [frozen exact evidence cohort](research/formal-verification/RT-33/RT-33-SMT-EXACT-COHORT.md) independently binds 297 query labels across five profiles and preserves separate trust, scope and refusal information. The [veriT archive replay](research/formal-verification/RT-33/RT-33-VERIT-ARTIFACT-AVAILABILITY.md) runs the historical CAV artifact and records three Carcara refusals. The current upstream archive and Isabelle component remain unavailable in this environment. The [SMT-LIB submission replay](research/formal-verification/RT-33/RT-33-SMT-LIB-SUBMISSIONS-SUDOKU.md) independently labels three exact linear-integer tasks and checks a separate operand-order control. The [initial research readiness review](research/formal-verification/RT-33/RT-33-SMT-INITIAL-RESEARCH-READINESS.md) audits all six written exit criteria and checks the semantics of all 256 signed four-bit division input pairs. The [initial capability manifest](research/formal-verification/RT-33/RT-33-SMT-INITIAL-CAPABILITIES.md) binds seven independently checked research profiles and selects ordered text RUP LRAT for the bounded propositional experiments. The [initial trust and benchmark protocol](research/formal-verification/RT-33/RT-33-SMT-INITIAL-TRUST-BENCHMARK.md) binds six trust routes to exact artifacts and fixes the reference measurement roster and limits. The [versioned engine reuse study](research/formal-verification/RT-33/RT-33-SMT-ENGINE-REUSE-BOUNDARIES.md) binds the engine and checker boundaries and records exact license provenance and local implementation responsibilities for SMT-01. The [independent exit review](research/formal-verification/RT-33/RT-33-SMT-INITIAL-EXIT-REVIEW.md) confirms all six written criteria for the declared initial research profiles.
  [Study `smt-01-06-foundations`](research/research-management/registry/stage-2.json)
- [ ] SMT-07–12: implement and independently justify the LLMLang proof checker, including external evidence and malformed-proof controls. The [bounded Alethe scope study](research/formal-verification/RT-33/RT-33-ALETHE-CERTIFICATE-SCOPE.md) checks 48 exact external exports and separates unsupported closure from valid, holey, and invalid controls. The [bounded LRAT checker baseline](research/formal-verification/RT-33/RT-33-LRAT-CHECKER-BASELINE.md) qualifies three external propositional certificates, nine refusal controls, and the conditional Lean checker theorem. The [matched CPC study](research/formal-verification/RT-33/RT-33-CPC-SCALAR-CLOSURE.md) records 24 successful runtime checks with exact assumptions and seven controlled refusals, with the upstream axiom boundary stated separately. The [matched DRAT study](research/formal-verification/RT-33/RT-33-DRAT-MATCHED-SCOPE.md) distinguishes explicit proof endings from reference-checker closure on the exact LRAT formulas. The [LLMLang finite entailment pilot](research/formal-verification/RT-33/RT-33-LLMLANG-LRAT-MASK.md) verifies the native scalar rule, exhausts the eight-bit mask ABI domain and distinguishes its semantic certificate replay from ordered LRAT. The [ordered LLMLang follow-up](research/formal-verification/RT-33/RT-33-LLMLANG-LRAT-ORDERED.md) qualifies native propagation over three variables and reproduces the expected refusals through the bounded host decoder. The [bounded stream proof](research/formal-verification/RT-33/RT-33-LLMLANG-LRAT-TRACE.md) establishes whole-trace soundness for encoded formulas and checks the typed action and text bindings of the archived cohort. The [bounded DIMACS text binding](research/formal-verification/RT-33/RT-33-LLMLANG-LRAT-DIMACS.md) checks the source clause rows, strict header and exact certificate pair against the Lean trace theorem. The [rational certificate binding study](research/formal-verification/RT-33/RT-33-LINEAR-CERTIFICATE-BINDING.md) checks the supplied nonnegative combination rule and exact query applicability with 28 binding and refusal cases. The [scoped Alethe replay](research/formal-verification/RT-33/RT-33-SMT-ALETHE-SUBPROOF-SCOPE.md) checks local assumption scope, the guarded exported clause and named discharge as separate evidence. The [external certificate cache study](research/formal-verification/RT-33/RT-33-SMT-EXTERNAL-CERTIFICATE-CACHE.md) executes exact first-commit replay, trusted fallback and cross-sort refusal through the ordinary Toolchain. The [native typed trace](research/formal-verification/RT-33/RT-33-LLMLANG-LRAT-NATIVE-TRACE.md) compares the whole compact LLMLang checker at O0 and O3 with an independent interpreter on 2,931 inputs. The [resource boundary replay](research/formal-verification/RT-33/RT-33-LRAT-RESOURCE-BOUNDARIES.md) checks the exact clause count, proof action count and proof byte limits with valid mathematical traces on both sides of each limit. The [guard lemmas](research/formal-verification/RT-33/RT-33-LRAT-DIMACS-GUARD-LEMMAS.md) derive the formula and proof profile bounds and semantic soundness from acceptance by the exact Lean wrapper. The [Alethe writer-limit replay](research/formal-verification/RT-33/RT-33-ALETHE-WRITER-LIMIT.md) distinguishes checked evidence from package serialization at the exact certificate byte threshold.
  The [ordinary state polarity study](research/formal-verification/RT-33/RT-33-SMT-STATE-POLARITY.md) checks source-bound proof and model results for polarity and premise changes, with detached wrong-query checks.
  The [Boolean wire study](research/formal-verification/RT-33/BOOL-WIRE-REFINEMENT-01/REPORT.md) checks every correctly sized witness suffix for two shipped keys against Lean. General decoder correspondence and strict proof/model admission remain open.
  The [ordered LRAT text study](research/formal-verification/RT-33/LRAT-PARSER-CORRESPONDENCE-01/REPORT.md) proves canonical byte and live-reference checks in Lean. Next, prove the native decoder and checker agree on every admitted frame and exercise strict proof and model submission through the server.
  [Study `smt-07-12-proof-checker`](research/research-management/registry/stage-2.json)
- [x] SMT-13–19: implement and verify SAT search, proof/model production and incrementality. See the [SAT core tasks](plan-smt.md#c-sat-core). The [two-Boolean DPLL reference](research/formal-verification/RT-33/RT-33-DPLL-TWO-BOOLEAN-REFERENCE.md) checks all 512 canonical formulas and explicit node limits against truth tables, with separate Lean checks for the local reduction steps. The [ordinary Boolean boundary replay](research/formal-verification/RT-33/RT-33-SAT-BOOLEAN-BOUNDARY.md) checks 776 finite queries and independent witnesses, existing external solver scopes and ordinary timeout recovery. The [incremental reference](research/formal-verification/RT-33/SAT-INCREMENTAL-01/REPORT.md) compares real cancellation inside resolution, discharge and pop with fresh solving. The bounded research result leaves LLMLang product admission open.
  [Study `smt-13-19-sat-search`](research/research-management/registry/stage-2.json)
- [ ] SMT-20–31: extend admitted mathematical theories and prove valid composition; unsupported or undecided queries fail closed under required policy. The [array frame baseline](research/formal-verification/RT-33/RT-33-SMT-ARRAY-FRAME.md) compares eight QF_AX cases with independent Lean memory updates and checks address and value sort controls. The [array model follow-up](research/formal-verification/RT-33/RT-33-SMT-ARRAY-MODELS.md) independently checks all six returned finite models against the exact SAT queries and preserves model refusal controls. The [array interval combination study](research/formal-verification/RT-33/RT-33-SMT-ARRAY-INTERVALS.md) proves a joined frame and checks omitted-binding and inclusive-endpoint controls. The [rational inequality certificate](research/formal-verification/RT-33/RT-33-LINEAR-CERTIFICATE-BINDING.md) adds scoped QF_LRA evidence with an independently checked contradiction rule and direct solver comparisons. The [four-bit checked arithmetic study](research/formal-verification/RT-33/RT-33-TINY-BV-CHECKED-BOUNDARY.md) covers one exact QF_BV profile with Lean theorems and two differential solver replays. The [two-store header-frame replay](research/formal-verification/RT-33/RT-33-SMT-ARRAY-HEADER-FRAME.md) checks both positive-offset premises and ordered state binding with Lean and exact wire controls. The [first-byte combination replay](research/formal-verification/RT-33/RT-33-SMT-FIRST-BYTE-COMBINATION.md) checks independent finite outcomes and the exact mixed-sort query and keeps unsupported evidence unresolved. The [Shared-function integer comparison](research/formal-verification/RT-33/RT-33-SMT-SHARED-FUNCTION-LIA.md) separates satisfiable projections from the inconsistent combined query and checks exact typed witnesses and resource exhaustion. The [Ordinary shared state composition](research/formal-verification/RT-33/RT-33-SMT-SHARED-STATE-COMBINATION.md) checks exact mixed Bool and integer invariants against independent shared assignments and a joint-only resource limit. The [graph-derived finite covers](research/formal-verification/RT-33/RT-33-SMT-GRAPH-COVER.md) expose false matches for each of 11 shared slots. Test full cover admission on the maintained combined route when available.
  [Study `smt-20-31-theory-combination`](research/research-management/registry/stage-2.json)
- [ ] SMT-32–37: direct typed API, SMT-LIB compatibility, cache/incremental and parallel integration, and differential evaluation. The [incremental scalar replay](research/formal-verification/RT-33/RT-33-NATIVE-VCG-INCREMENTAL.md) checks nested push/pop and reset against fresh Z3 and cvc5 processes for exact frozen contexts. The [parallel typed projection replay](research/formal-verification/RT-33/RT-33-SMT-PARALLEL-TYPED-PROJECTION.md) checks same-wire witnesses across distinct typed projections and originating jobs. The [typed command profile](research/formal-verification/RT-33/RT-33-SMT-TYPED-COMMAND-PROFILE.md) checks canonical SMT-LIB round trips, finite source witnesses and pre-dispatch capability and budget refusals. The [Parallel SMT cache revision replay](research/formal-verification/RT-33/RT-33-SMT-PARALLEL-CACHE-REVISION.md) compares fresh and revalidated Boolean models and refuses an obsolete typed completion with unchanged solver bytes. The [Typed solver resource replay](research/formal-verification/RT-33/RT-33-SMT-TYPED-RESOURCE.md) observes actual solver resource exhaustion, ordinary publication refusal and fresh-equivalent recovery on the same solver process. The [Typed cancellation notice replay](research/formal-verification/RT-33/RT-33-SMT-TYPED-CANCEL-NOTICE.md) holds genuine solver responses in ordinary MCP verification and commit calls and compares target, other-ID and no-notice paths. The [typed Boolean integration study](research/formal-verification/RT-33/TYPED-INTEGRATION-01/REPORT.md) compares both publication orders and exposes four altered external status admissions. Repeat live cancellation and evidence negotiation on the maintained typed API when available.
  The [ordinary state-certificate revision study](research/formal-verification/RT-33/RT-33-SMT-STATE-CERTIFICATE-REVISION.md) compares a warm real checker with held edits, fresh matched-scope evidence and stale attempts.
  [Study `smt-32-37-integration`](research/research-management/registry/stage-2.json)
- [ ] SMT-38–40: qualify exact artifacts, promote per profile and establish independently justified self-hosting without circular trust. The [independent kernel replay](research/formal-verification/RT-33/RT-33-SMT-KERNEL-EXPORT-RECHECK.md) checks two exact affine proof roots and refuses an unqualified report axiom and a removed foundation. The [compiled affine checker](research/formal-verification/RT-33/RT-33-SMT-AFFINE-NATIVE.md) matches the pinned kernel evaluation and independent arithmetic oracle in both compiled optimization profiles. The [affine clean rollback replay](research/formal-verification/RT-33/RT-33-SMT-AFFINE-ROLLBACK.md) checks exact retained and alternate Lean artifacts and reruns the independently checked theorem export after rollback. The [Boolean checker artifact qualification](research/formal-verification/RT-33/RT-33-SMT-BOOLEAN-ARTIFACT-QUALIFICATION.md) compares exact ordinary shipped certificates with pinned native checker slices and an independent finite proof. The [Clean LRAT seed replay](research/formal-verification/RT-33/RT-33-SMT-LRAT-CLEAN-SEED.md) checks clean rebuilds and rollback, independently exported proof roots, and the archived transitive Lean release inputs.
  [Study `smt-38-40-bootstrap`](research/research-management/registry/stage-2.json)

External solvers remain eligible, and the ADR-082 VCG migration is not blocked pending completion of the native solver. No existing required evidence or CI gate is relaxed.

# Stage 3 — Dependency graph, incremental computation, and cache

[Research results](RESEARCH.md#stage-3--dependency-graph-incremental-computation-and-cache)

**Order:** after Stage 1 identity and Stage 2 semantic/proof boundaries are sufficiently defined.  
**Purpose:** compute only what has actually been invalidated while preserving soundness.

## 3.1 Semantic dependency model

**Estimated research complexity:** **8/10** — completeness across static, dynamic, external, generated, aliased, and recursive dependencies is foundational.

- [x] Pin the applicable accepted SPG rules and version each candidate identity envelope and observation profile for unresolved cases. Compare dependencies extracted from source and graph for static, indirect, recursive and external calls. Test missing and stale edges against a separate enumeration and report incomplete coverage explicitly. The [call dependency boundary replay](research/semantic-representation/RT-06/RT-06-CALL-DEPENDENCY-BOUNDARIES.md) adds bounded recursive closure and native import and indirect-call observations.
  [Study `call-dependency-coverage`](research/research-management/registry/stage-3.json)
- [x] Check the Toolchain integration against full recomputation. Document the soundness argument and its limits for each profile, then recommend a dependency policy. The [native link recomputation](research/semantic-representation/RT-06/RT-06-NATIVE-INPUT-RECOMPUTATION.md) compares retained and cold production catalogs, combines the earlier pin, selection and recursion evidence, and records refusal conditions for opaque and unsupported scopes.
  [Study `dependency-recomputation`](research/research-management/registry/stage-3.json)

The [guarded server call replay](research/semantic-representation/RT-06/RT-06-SERVER-CALL-REPLAY.md) checks exact pins, snapshot-selected providers and an irrelevant edit against full verification. Fresh import succeeds, but the original qualified-call packages fail native lowering in this fixture. The follow-up adds a bounded recursive occurrence and C ABI replay. General source correspondence and exact target completeness remain open.

## 3.2 Incremental analysis and invalidation

**Estimated research complexity:** **5/10** — focused binding/invalidation experiments are tractable, though production completeness remains difficult.

Integrate candidate invalidation policies with the compiler. Compare the results and costs of partial and full recomputation on representative changes. The [guarded-call invalidation replay](research/toolchain-and-collaboration/RT-11/RT-11-TOOLCHAIN-INVALIDATION.md) compares 28 paired production verification calls on four edit types and confirms refusal of the invalid rebind.

- [ ] Test whether partial compiler recomputation preserves the outcome of a clean build after a dependency change. Exercise compiler reuse after an edit to a consumed dependency contract. Compare artifacts, invalidated actions and cost with a fresh build and explain every false hit or avoidable miss. [Evidence](research/toolchain-and-collaboration/RT-11/RT-11-TOOLCHAIN-INVALIDATION.md) The [consumed contract native build](research/toolchain-and-collaboration/RT-11/RT-11-CONSUMED-CONTRACT-NATIVE-ACTION.md) compares actual cold and primed artifacts and repeats the native compilation at the ordinary build entry point. The [ordinary C shared build replay](research/toolchain-and-collaboration/RT-11/RT-11-CONSUMED-CONTRACT-SHARED-LIBRARY.md) reproduces exact ELF and header bytes after the consumed-premise edit. Even with matching files in place, the build invokes the compiler and replaces both outputs. The [verified consumed-action cache](research/toolchain-and-collaboration/RT-11/RT-11-VERIFIED-CONSUMED-ACTION-REUSE.md) skips six exact repeat compilations per replay after ordinary source verification. The dependency edit and missing header force rebuilds. Ordinary integrated and function-level reuse stay open. The [generated-header replay](research/toolchain-and-collaboration/RT-11/RT-11-GENERATED-HEADER-INVALIDATION.md) compares downstream build actions after contract and ABI edits and reproduces the avoidable same-byte rewrite work. The [consumed-state build verification replay](research/toolchain-and-collaboration/RT-11/RT-11-CONSUMED-STATE-BUILD-VERIFICATION.md) distinguishes fresh proof work, warm verdict reuse and native recompilation after changing the consumed contract. The [ordinary rustc incremental replay](research/toolchain-and-collaboration/RT-11/RT-11-ORDINARY-RUSTC-INCREMENTAL.md) observes three of four code generation objects reused after a consumed contract edit and isolates the remaining clean-build mismatch to distribution metadata. The [ordinary downstream metadata replay](research/toolchain-and-collaboration/RT-11/RT-11-ORDINARY-RUSTC-METADATA-CONSUMER.md) compares warm and clean Rust archives through direct and mixed downstream linking and preserves the exact metadata discrepancy. The [Decoded Rust crate metadata comparison](research/toolchain-and-collaboration/RT-11/RT-11-ORDINARY-RUSTC-DECODED-METADATA.md) finds identical printed diagnostic views for the exact warm and clean archives while retaining the serialized metadata difference. The [Cross-crate consumed edit replay](research/toolchain-and-collaboration/RT-11/RT-11-CROSS-CRATE-CONSUMED-EDIT.md) observes real stock Rust reuse after an exact upstream and adapter update, including released API refusal and distinct whole ELF identities.
  The [reproducible linked edit](research/toolchain-and-collaboration/RT-11/RT-11-REPRODUCIBLE-LINKED-EDIT.md) checks original Rust deliverables and split debugging identities after a consumed contract edit.
  The [split-delivery controls](research/toolchain-and-collaboration/RT-11/RT-11-SPLIT-DELIVERY-CONTROLS.md) keep deterministic same-path ELF and DWP observations separate from unsuccessful source-location lookup and from production cache reuse.
  The [qualified archive withdrawal replay](research/toolchain-and-collaboration/RT-11/PRIMED-ARCHIVE-WITHDRAWAL-01/QUALIFIED-REPLAY.md) records four refusals, retained callable warm files and fresh-equivalent recovery. All 16 successful requests ran rustc. Compiler admission remains open.
  [Study `compiler-invalidation`](research/research-management/registry/stage-3.json)

## 3.3 Semantic build and cache graph

**Estimated research complexity:** **6/10** — requires sound action keys, dependency closure, and demonstrated invalidation/reuse.

Classify determinism and compare action formats, dependency discovery, registry authority and remote reuse policies. Keep the append-only `language-components.toml` registry, LanguageVersion and ToolchainIdentity distinct. The [registry and proof action replay](research/toolchain-and-collaboration/RT-11/RT-11-REGISTRY-ACTION-BOUNDARIES.md) checks exact manifest admission, edition-only key aliasing and selective reuse across actual body, contract, tool and edition changes.

- [ ] Establish which build inputs and authorities allow an action result to be shared remotely. Classify actions by determinism. Compare action encodings and dependency discovery against a clean rebuild and test remote reuse after changing an input, registry order, tool identity or authority. [Evidence](research/toolchain-and-collaboration/RT-11/RT-11-REGISTRY-ACTION-BOUNDARIES.md) The [consumed contract native build](research/toolchain-and-collaboration/RT-11/RT-11-CONSUMED-CONTRACT-NATIVE-ACTION.md) records exact compiler inputs and action mutation results, and checks the ordinary build entry point for a supported remote-offer option. The [authenticated cache transport replay](research/toolchain-and-collaboration/RT-11/RT-11-AUTHORIZED-ACTION-TRANSPORT.md) checks exact clean artifact retrieval, changed key misses and authority revocation. A complete remote worker and ordinary Toolchain reuse remain open. The [static archive action replay](research/toolchain-and-collaboration/RT-11/RT-11-STATIC-ARCHIVE-ACTION-IDENTITY.md) distinguishes selected provisioned archive contents under an otherwise identical ordinary compiler request. The [action result backup replay](research/toolchain-and-collaboration/RT-11/RT-11-ACTION-RESULT-BACKUP-RECOVERY.md) compares a complete remote cache copy with a copy missing the selected build output. The [split-debug action identity replay](research/toolchain-and-collaboration/RT-11/RT-11-SPLIT-DEBUG-ACTION-IDENTITY.md) isolates the selected objcopy tool on matched pre-split ELF bytes, including executable and debug companion differences. The [debug companion consumer replay](research/research-management/RT-00/RT-00-SPLIT-DEBUG-CONSUMER-CLAIM.md) checks actual source symbolization after packaging and preserves the action-store authority gap. The [Bazel action-cache consumer replay](research/toolchain-and-collaboration/RT-11/RT-11-ACTION-BAZEL-CONSUMER.md) checks clean artifacts, changed input and tool identities, and access revocation through an actual loopback action cache. The [Ordinary remote-result delivery boundary](research/toolchain-and-collaboration/RT-11/RT-11-NORMAL-DELIVERY-BOUNDARY.md) checks real compiler reruns, positive and negative compiler availability, and refusal of an exact-digest offer. A maintained remote result admission route remains open. The [Unoptimized shared ELF path replay](research/toolchain-and-collaboration/RT-11/RT-11-UNOPTIMIZED-SHARED-ELF.md) isolates the absolute source path as sufficient to change mapped read-only data and build ID, then obtains exact equality under two detached remaps.
  The [thin archive action study](research/toolchain-and-collaboration/RT-11/RT-11-THIN-ARCHIVE-ACTION.md) distinguishes changed selected and unused members and reproduces the ordinary format refusal with paired successful regular archives.
  The [maintained build route comparison](research/toolchain-and-collaboration/RT-11/RT-11-CURRENT-BUILD-ROUTE-BOUNDARY.md) confirms local compilation on the named source revisions, not remote builder authorization or a cache hit.
  The [static archive search-order study](research/toolchain-and-collaboration/RT-11/STATIC-SEARCH-ORDER-01/REPORT.md) found two order-dependent output changes and eight malformed local archive refusals. Remote admission remains open.
  [Study `build-action-authority`](research/research-management/registry/stage-3.json)

## 3.4 Quantify compilation speedup

**Estimated research complexity:** **5/10** — controlled benchmark design and measurement; conclusions depend on representative workloads and hardware.

- [x] Run the LLMLang pipeline on pinned repository workloads and scripted edits covering clean builds, warm rebuilds, local body changes and shared contract changes. Include generated workloads for scale and label them separately. The [shipped edit replay](research/toolchain-and-collaboration/RT-11/RT-11-SHIPPED-EDIT-REPLAY.md) tests actual package revisions and compares five fresh and primed pairs per edit.
  [Study `native-build-workloads`](research/research-management/registry/stage-3.json)
- [x] Compare incremental and full builds under the same recorded machine, toolchain and concurrency settings. Repeat each case, report timing spread, calibrate stage weights from measured costs and check output agreement. On shared hosts report contention and use work counts to cross-check timing. Restrict conclusions to measured conditions. The [exact native package cache prototype](research/toolchain-and-collaboration/RT-11/RT-11-NATIVE-PACKAGE-REUSE.md) compares 21 real native build pairs and records a conservative miss after each changed package action. Production native reuse within edited packages remains open.
  [Study `incremental-build-comparison`](research/research-management/registry/stage-3.json)

The [native pipeline comparison](research/toolchain-and-collaboration/RT-11/RT-11-NATIVE-REBUILD-REPLAY.md) measures 50 pairs through the Toolchain Server, including a shipped example and generated body and shared-contract edits. It calibrates local solver and compiler shares, distinguishes proof reuse from native rebuild work, and isolates one binary reproducibility difference. The follow-up covers shipped body and unused dependency changes. Native artifact cache integration, consumed dependency contracts and general dependency closure remain open.

**Exit criteria:** publish a proposed dependency-completeness policy, a soundness argument for action keys and reproducible benchmarks. Check that relevant changes invalidate every affected result and that irrelevant edits preserve valid results. Identify false reuse, missed reuse and any workloads or environments needed to generalize the results.

---

## 3.5 Verification artifact cache and incremental proof reuse (RT-11/32/33/36)

**Priority:** P0 (exact local reuse and sound admission), P1 (advanced and distributed reuse). [Execution brief](research/formal-verification/RT-33/VERIFICATION-BACKEND-INTEGRATION-AND-ARTIFACT-CACHE.md) · [Persistent modular/closed cache](research/formal-verification/RT-32/RT-32-PERSISTENT-PROOF-CACHE-2026-11-25.md) · [8,192-profile invalidation comparison](research/formal-verification/RT-32/RT-32-INCREMENTAL-PROOF-INVALIDATION-2026-11-25.md).

**Criteria for sound reuse.** Independently replayable real proof artifacts from at least Lean and SMT, explicit scope for temporal checking, no unexplained false admissions in the adversarial corpus, soundness argument with declared TCB, reproducible comparative performance evidence. No target speedup, backend, physical format or normative semantics is selected. Keep RT-32 modular/closed receipt evidence and historical results intact.

- [x] Measure when reuse of stored proof artifacts remains sound across verification engines. Compare cold verification and reuse with independently replayable Lean and SMT artifacts. Document temporal scope, trusted components and costs, and resolve every false admission on the adversarial corpus. [Evidence](research/formal-verification/RT-32/RT-32-PERSISTENT-PROOF-CACHE-2026-11-25.md) The [matched Lean and SMT cache replay](research/formal-verification/RT-33/RT-33-LEAN-SMT-ARTIFACT-CACHE.md) compares cold and exact-scope reuse, records independent checker costs and refuses stale, malformed and wrong-claim evidence in the tested cohort.
  [Study `verification-artifact-cache`](research/research-management/registry/stage-3.json)

# Stage 4 — Semantic storage, versioning, and Git integration

[Research results](RESEARCH.md#stage-4--semantic-storage-versioning-and-git-integration)

Use a fixed set of Stage 1 and 3 identity and dependency assumptions for each comparison.

**Purpose:** make semantic programs durable, portable, reviewable, and mergeable in ordinary repositories.

Defer semantic merge implementation and benchmarking until cross-aspect synthesis. [ADR-014](draft/adr/014-git-semantic-merge.md).

## 4.1 Semantic object storage

**Estimated research complexity:** **6/10** — storage, immutable snapshots, recovery, and identity integration.

Compare candidate SPG object envelopes and rules for rebuilding derived stores from Git. Exercise distributed recovery and interrupted writes in isolated replicas. Record which failures were injected and which power-loss guarantees still lack device evidence.

- [x] Determine which SPG object envelopes support exact reconstruction of a replica from Git. Rebuild derived stores under each candidate envelope after interrupted writes and communication loss. Compare the recovered object graph and references with the pinned source and list untested power-loss guarantees. [Evidence](research/toolchain-and-collaboration/RT-19/RT-19-TWO-REMOTE-PUBLICATION-2026-11-25.md) The [replica envelope recovery](research/toolchain-and-collaboration/RT-19/RT-19-REPLICA-OBJECT-ENVELOPE-RECOVERY.md) restores all three candidate object layouts after local transport loss and interrupted writes and verifies exact graph and reference identities.
  [Study `replica-object-recovery`](research/research-management/registry/stage-4.json)

- [ ] Attribute memory to each scale-test stage. The [bounded large-SPG report](research/semantic-representation/spg-and-identity/ADR-073-075-LARGE-SPG-SCALE-2026-12-15.md) records historical stage times and whole-process memory. The [proof-bearing migration preregistration](research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01/proof-workload-amendment.md) pins the exact executables and matched roster. The [current control attempt](research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01/proof-workload-control-blocked.md) hit the registered PID limit before collecting workloads. Per-stage memory attribution remains open.
  [Study `unified-spg-scale`](research/research-management/registry/stage-4.json)

## 4.2 Git representation and repository model

**Estimated research complexity:** **6/10** — repository mapping and semantic versioning need consistency with SPG identity.

[ADR-024](draft/adr/024-package-directory-and-protobuf-dumps.md) selects package directories with separately indexed, independently compressed Protobuf records and LZ4 as the initial codec.

- [x] Document the versioned wire schema, record framing, index encoding, canonical profile and file partitioning for each candidate. Distinguish the existing codecs from the proposed rollout of `index-v1`. Validate reconstruction, deterministic export, and independent range reads against the SPG identity and lineage model. [ADR-024](draft/adr/024-package-directory-and-protobuf-dumps.md) and [ADR-030](draft/adr/030-per-table-package-dumps.md) define the repository profile. Report which versions pass each check and which policy questions remain. The [repository range replay](research/toolchain-and-collaboration/RT-27/RT-27-REPOSITORY-RANGE-READS.md) checks 229 real v15–v17 frames and compares independent candidate encoders and positional reads. Production profile registration, migration publication and Git delta costs for the new index remain open. The [version lineage replay](research/toolchain-and-collaboration/RT-27/RT-27-REPOSITORY-RANGE-LINEAGE.md) checks reconstruction and both range routes for three exact published versions, and rejects the same-tree ancestry substitution through a separate parent check.
  [Study `repository-index-round-trip`](research/research-management/registry/stage-4.json)

## 4.4 Git integration workflow

- [x] Replay [RT-24 path histories](research/toolchain-and-collaboration/RT-24/RT-24-PROFILE-BOUND-GIT-PATHS-2026-11-25.md) in disposable repositories. Record Git, OS and filesystem versions, checkout results and conflicts. For unavailable filesystems, evaluate case and Unicode collisions against declared naming rules and supply native replay cases. Report modeled and native observations separately. The [hosted replay and checkout probe](research/toolchain-and-collaboration/RT-24/RT-24-PROFILE-BOUND-GIT-PATHS-2026-11-25.md#hosted-linux-replay-and-target-checkout-probe) complete the bounded Linux replay and supply a native target procedure. APFS and NTFS conformance remain unmeasured.
  [Study `git-path-identity`](research/research-management/registry/stage-4.json)

### 4.5 End-to-end semantic merge and synchronized commit lifecycle

**Estimated research complexity:** **10/10** — spans graph validation, merge, Git synchronization, failure recovery, and exact-state guarantees.

**Study these documents as one set before changing this workstream:**
- [Git Representation and Semantic Merge](research/toolchain-and-collaboration/RT-15/GIT-REPRESENTATION-AND-SEMANTIC-MERGE.md) — primary research source for repository representation and semantic merge rules.
- [ADR-014](draft/adr/014-git-semantic-merge.md) — accepted architectural direction.
- [RT-20](research/toolchain-and-collaboration/RT-20/RT-20-LLM-PATCH-PLANNING-AND-HASH-PROPAGATION.md) — caller impact, per-call-site migration/preservation, hash propagation, and verified completion.
- [RT-22](research/toolchain-and-collaboration/RT-22/RT-22-LLMLANG-GIT-REPOSITORY-AND-WORKTREE-MCP.md) — repository/worktree operations, merge reconciliation boundary, commit preparation, and recovery.
- [RT-23](research/toolchain-and-collaboration/RT-23/RT-23-SINGLE-INSTANCE-TOOLCHAIN-AND-INCREMENTAL-MULTI-WORKTREE.md) — shared semantic state, versioned interface mappings, incremental worktree views, and synchronized semantic/filesystem commit.
- [RT-19](research/toolchain-and-collaboration/RT-19/RT-19-TOOLCHAIN-SERVER-AND-SEMANTIC-DEVELOPMENT-API.md) — semantic Change Set/Snapshot lifecycle and transport-neutral API.

The documents have explicit ownership boundaries and reciprocal links. Re-read the complete set together whenever merge, rebase, cherry-pick, semantic export/import, or commit behavior changes.

**Detailed candidate contract:** [RT-24 — Canonical Semantic Representation, Diff, and Three-Way Merge](research/toolchain-and-collaboration/RT-24/RT-24-CANONICAL-SEMANTIC-REPRESENTATION-DIFF-AND-MERGE.md). RT-24 is a research proposal, not an accepted format or merge decision. Its identity/SPG reconciliation is recorded in [RT-24 Identity and SPG Reconciliation](research/toolchain-and-collaboration/RT-24/RT-24-IDENTITY-AND-SPG-RECONCILIATION.md), with the scenario comparison in [RT-24 Identity Architecture Decision Matrix](research/toolchain-and-collaboration/RT-24/RT-24-IDENTITY-DECISION-MATRIX.md). There is no standalone RT-05 specification in the current repository; the relevant evidence is distributed across Studies 05–08, RT-03, Semantic Dependency Index research, and the executable prototypes.

**Research sequence**

- [x] Compare stable entity IDs plus content hashes with content-addressed values using explicit lineage or scoped slots. Use the same rename, duplicate, split, merge and divergent-edit histories for each alternative in the matrix. [ADR-014](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/014-git-semantic-merge.md) and [ADR-020](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/020-immutable-objects-and-implhash-calls.md) separate Git and semantic identities and require immutable implementation pins. The general lineage model remains open. [Bounded common histories and typed projections](research/toolchain-and-collaboration/RT-24/RT-24-COMMON-IDENTITY-HISTORIES.md).
  [Study `identity-history-comparison`](research/research-management/registry/stage-4.json)
- [x] Derive candidate hash inputs and SPG object and edge schemas under the RT-03/04 profiles. Trace how changes in types, effects and ownership affect identity, caller checks and conflict classification. Report the cases that distinguish the alternatives and recommend a lineage model or explain what prevents a ranking. [Bounded common histories and typed projections](research/toolchain-and-collaboration/RT-24/RT-24-COMMON-IDENTITY-HISTORIES.md). The [typed caller and merge replay](research/toolchain-and-collaboration/RT-24/RT-24-TYPED-CALLER-AND-MERGE-DECISIONS.md) compares all 28 field changes under three identity models and records the exact required-contract conflict refinements and unresolved evidence.
  [Study `typed-identity-and-conflicts`](research/research-management/registry/stage-4.json)
- [x] Assemble versioned repository examples and generated histories with expected snapshots, conflicts and recovery states. Record the platform, workload sizes and measurement procedure for the deferred benchmarks. [Bounded common histories and typed projections](research/toolchain-and-collaboration/RT-24/RT-24-COMMON-IDENTITY-HISTORIES.md).
  [Study `versioned-merge-fixtures`](research/research-management/registry/stage-4.json)

**Research exit.** Reconcile each candidate with the RT-19 API, RT-20 impact plan, RT-22 worktree operations and RT-23 synchronized commits. Run and document repeatable checks for reconstruction, mapping and interrupted updates. Flag unresolved conflicts. Feed the comparison and test corpus into synthesis.

- [ ] Test how each lineage alternative composes with the worktree and synchronized commit contracts. Against the same histories check snapshot mapping, required caller changes and recovery after each interrupted update across RT-19, RT-20, RT-22 and RT-23. Preserve unresolved conflicts in synthesis and respect the ADR-014 implementation deferral. [Evidence](research/toolchain-and-collaboration/RT-24/RT-24-COMMON-IDENTITY-HISTORIES.md) The [snapshot mapping replay](research/toolchain-and-collaboration/RT-24/RT-24-SNAPSHOT-MAPPING-RECOVERY.md) checks exact caller pins, stale mapping refusals and Git recovery across 84 process exits in a local coordinator. The [ordinary worktree mapping boundary](research/toolchain-and-collaboration/RT-24/RT-24-ORDINARY-WORKTREE-MAPPING-BOUNDARY.md) compares Git alias changes, exact caller retention and two verified package reimports. Coordinated interruption recovery remains open. The [Git-tracked package recovery replay](research/toolchain-and-collaboration/RT-24/RT-24-GIT-TRACKED-PACKAGE-RECOVERY.md) imports exact package bytes from a fresh clone and measures alias-only refusal separately. The [divergent ordinary package replay](research/toolchain-and-collaboration/RT-24/RT-24-DIVERGENT-ORDINARY-PACKAGE.md) extends the same archived history to exact Git and SPG snapshots, rejects crossed mappings and confirms merge conflicts in both tip orders. The [ordinary structural histories replay](research/toolchain-and-collaboration/RT-24/RT-24-ORDINARY-STRUCTURAL-HISTORIES.md) compares duplicate, split and merge bindings and the namespace refusal against the archived interruption model. The [ordinary composition interruption replay](research/toolchain-and-collaboration/RT-24/RT-24-ORDINARY-COMPOSITION-CUTS.md) reproduces both persisted orderings of Git and Toolchain across actual daemon losses on two fixed histories. The [ordinary Git prepare recovery](research/toolchain-and-collaboration/RT-24/RT-24-ORDINARY-STRUCTURAL-PREPARE.md) checks four structural transitions prepared without commit and catalog refusal of each divergent sibling in the opposite warm scope. The [Shallow divergent lineage replay](research/toolchain-and-collaboration/RT-24/RT-24-SHALLOW-DIVERGENT-LINEAGE.md) recovers exact common ancestry after an explicit unshallow and observes unchanged ordinary import, collision and caller bindings.
  The [authored structural caller replay](research/toolchain-and-collaboration/RT-24/RT-24-AUTHORED-STRUCTURAL-CALLERS.md) checks exact caller pins and cold Git imports across split and joined histories.
  The [paired daemon-cut replay](research/toolchain-and-collaboration/RT-24/GIT-SPG-PUBLICATION-CUTS-01/REPORT.md) observes ordinary recovery and subsequent exact Git selection separately; it does not implement a joint publication operation.
  [Study `snapshot-mapping-recovery`](research/research-management/registry/stage-4.json)

**Engineering after synthesis.** Implement and benchmark general semantic diff and merge, multi-commit replay, conflict handling and concurrent Git publication under [ADR-014](draft/adr/014-git-semantic-merge.md).

**Dependencies for integration.** Canonical SPG identity and import/export rules from Stages 1 and 3, RT-20 impact-plan correctness, the RT-19 semantic API, the RT-22 repository/worktree contract and the RT-23 shared-state runtime.

**Integration acceptance.** A clean clone reconstructs the exact declared semantic state. Commits map deterministically to semantic snapshots and mapping revisions. Repository-level semantic merge handles independent and conflicting changes. Merged graphs pass RT-20 impact, hash and caller checks. One recoverable Git commit contains the exact validated semantic state and selected regular files. Test merge, rebase, cherry-pick, fallback, interactive resolution and crash recovery.

---

# Stage 5 — Types, execution model, runtime, and POSIX

[Research results](RESEARCH.md#stage-5--types-execution-model-runtime-and-posix)

Start with a small executable example that exercises the semantic core and initial proof boundary.

**Purpose:** define what programs mean when executed and how LLMLang interacts with systems.

## 5.1 Type system and data model

**Estimated research complexity:** **8/10** — overlaps the unresolved RT-04 type, ownership, effect, and capability architecture.

Compare extensions of the accepted type and ownership rules covering primitive, algebraic and dependent representations, polymorphism, native ownership and typestate, effects, inference and provider compatibility.

Start with ownership, borrowing, transfer and synchronization semantics shared by all three implementation plans. Develop canonical structure references and MCP authoring alongside that work. The first object slice builds an owned record, calls an ordinary function with an explicit structure argument and verifies an invariant. Add composition and managed publication after the effect and synchronization checks are available. Validate inheritance and dynamic protocols on their own acceptance cases. [Decision index](draft/ARCHITECTURE-DECISIONS.md) · [Structure and object plan](plan-classes.md)

- [ ] Compare type and ownership extensions at a provider boundary. Test an owned record with an explicit receiver and invariant. Compare admission, inferred effects, ownership transfer and typestate across alternative representations and provider changes. Exercise composition and publication under synchronization, then test inheritance and dynamic dispatch separately with incompatible implementations. [Evidence](research/language-design/RT-04/RT-04-TYPE-CONTRACT-RELATION-2026-11-25.md) The [owned receiver comparison](research/language-design/RT-04/RT-04-OWNED-RECEIVER-PROVIDERS.md) observes exact flat rebind and native flat and nested transfers, and retains the unsupported combined invariant handoff. The [synchronized provider study](research/language-design/RT-04/RT-04-SYNCHRONIZED-PROVIDER-COMPOSITION.md) checks ordinary publication, staged reader and writer behavior in the emitted runtime, explicit parent projection and incompatible foreign callbacks. The combined ownership and invariant handoff remains open. The [managed receiver handoff](research/language-design/RT-04/RT-04-MANAGED-RECEIVER-HANDOFF.md) exercises the same owner and runtime invariant through two layouts and two revisions. Static effects and nominal contracted handoff remain open. The [nominal managed handoff replay](research/language-design/RT-04/RT-04-NOMINAL-MANAGED-HANDOFF.md) observes separate owner consumption and admission of a distinct post-state record and records refusal of direct managed return. The [static owned provider replay](research/language-design/RT-04/RT-04-STATIC-OWNED-PROVIDERS.md) compares flat move-only and embedded copyable invariant routes with embedded move-only and direct typestate refusals. The [exact-layout owned receiver replay](research/language-design/RT-04/RT-04-EXACT-OWNED-RECEIVER.md) checks a private explicit receiver across host and network layouts, native observations and refusal of an invariant loss in an unread field. The [Managed prepare and retain replay](research/language-design/RT-04/RT-04-MANAGED-PREPARE-RETAIN.md) keeps the old owner through separate candidate admission and checks direct, aliased and delegated forwarding through the ordinary Toolchain.
  The [owned provider rebinding replay](research/language-design/RT-04/RT-04-OWNED-PROVIDER-REBIND.md) checks two flat move-only layouts, exact inferred effects, retained old pins and verified receiver boundaries. By-value verification and broader ownership composition stay open.
  The [owned handoff matrix](research/language-design/RT-04/OWNED-HANDOFF-CONTRACT-MATRIX-01/findings.md) checks ordinary Toolchain publication and build outcomes for same- and cross-type callers and isolates unsupported by-value proof cases.
  The [active provider comparison](research/language-design/RT-04/ACTIVE-OWNED-PROVIDER-01/REPORT.md) verifies contracted tail transfers on the conformance build. Local moves, nonempty function contracts, nominal conversion and cleanup remain open.
  [Study `type-provider-composition`](research/research-management/registry/stage-5.json)

## 5.2 Execution semantics and runtime architecture

**Estimated research complexity:** **9/10** — combines execution, resource lifecycle, cancellation, scheduling, concurrency, and observable behavior.

Extend mixed-order semantics, source correspondence and backend validation. Test the accepted ownership and memory rules against task migration, cancellation during a state update and cleanup failures. For missing runtime paths, compare model traces with an independent reference and record the native checks still needed.

For runtime integration, implement native threads and TLS, then validate the common executor, stackless tasks, cancellation and pinned stackful fibers. Both coroutine kinds share one executor and one task lifecycle. Add worker pools and validate stackless migration before enabling stackful stack transfer on a supported target. The C ABI integration consumes this runtime. [Decision index](draft/ARCHITECTURE-DECISIONS.md) · [Threads and coroutine plan](plan-threads.md)

- [x] Check ownership and visible state when a migrating task is cancelled during an update. Combine migration, cancellation between writes and a failing cleanup on the same task. Compare ordered effects, outstanding ownership and final state with an independent reference, and list missing native paths. [Evidence](research/language-design/RT-04/RT-04-CANCELLATION-VISIBILITY.md) The [native cancellation between writes](research/language-design/RT-04/RT-04-RUNTIME-MIGRATION-CLEANUP.md) exercises worker handoff, an injected logical cleanup failure and exact ownership and terminal results, with the excluded OS failure paths identified.
  [Study `runtime-migration-cleanup`](research/research-management/registry/stage-5.json)

### 5.2.1 Hierarchical resource accounting and limits (RT-26)

**Status** — The accepted ADR-056 and ADR-057 establish the accounting and limit policies. The experiments have bounded coverage. Runtime integration starts with stable task and scope identity at dispatch and cleanup, and exact invocation identity through foreign settlement and delegated blocking work. These boundaries are owned by T08, T10 and T13 in the threads plan. They can be tested independently of the budget API. [Threads and coroutine plan](plan-threads.md) · [Accounting decision](draft/adr/056-resource-accounting-and-attribution.md) · [Limits decision](draft/adr/057-resource-limits-and-policy.md)

1. **Test a shared logical-read budget.** Compare a model with the available executor and cancellation paths. Reserve capacity in the task and ancestors before mediated I/O. For a shared limit of five bytes, grant an initial three-byte reservation and refuse a competing request for three. A two-byte terminal result releases one byte of the reservation and makes three available for a new request. A cancellation acknowledgment keeps the hold pending until the matching invocation settles. [Reservation study](research/runtime-and-systems/RT-26/RT-26-COOPERATIVE-BUDGET-RESERVATION.md) · [Cancellation study](research/runtime-and-systems/RT-26/RT-26-CANCELLATION-ACCOUNTING.md)
2. **Compare modeled attribution with observations from available executors and providers.** Account for CPU per execution interval on its worker, sum intervals by stable task identity, and verify delegated attribution and cleanup after migration. Report separate logical, virtual and resident memory metrics, and distinguish delivered data from device or transport traffic. Expose missing coverage in the observation. [Task-switch study](research/runtime-and-systems/RT-26/RT-26-TASK-SWITCH-ACCOUNTING-2026-11-25.md) · [Native I/O study](research/runtime-and-systems/RT-26/RT-26-NATIVE-READ-ADMISSION-AND-RESOURCE-SYNTHESIS-2026-11-25.md)
3. **Add limits and policy per supported provider.** Validate live leases, duration and rate controls, delegation, settlement, handler authorization and idempotency. Claim strict enforcement only for the covered effects and scope. Dispatch-time CPU checks are cooperative. A native process limit has process scope. Record units, coverage, enforcement point and any supported overshoot bound. [Provider authority](research/runtime-and-systems/RT-26/RT-26-RESOURCE-AUTHORITY-BOUNDARY-2026-11-25.md)

- [ ] Verify resource attribution and limits across task migration, delegation and cancellation. Run the five-byte shared-budget case through the executor. Refuse the competing three-byte request, retain credit on cancellation acknowledgment and settle the matching two-byte result only once. Trace worker intervals and delegated effects to stable task identities. Separate logical, resident, virtual and transport measures and record coverage, live authority checks and overshoot bounds for each provider. [Evidence](research/runtime-and-systems/RT-26/RT-26-CANCELLATION-ACCOUNTING.md) The [shared read budget replay](research/runtime-and-systems/RT-26/RT-26-EXECUTOR-SHARED-READ-BUDGET.md) observes real native cancellation and read settlement with independent provider accounting, and records the ordinary executor quota argument refusal. The [native delegated metric replay](research/runtime-and-systems/RT-26/RT-26-NATIVE-DELEGATED-METRIC-SETTLEMENT.md) measures a fixed-pair task migration and distinguishes logical delivery, transport dequeue, virtual mapping and sampled resident memory. The quota and stable-identity fixture is separate from the runtime authority surface. The [cancelled offload replay](research/runtime-and-systems/RT-26/RT-26-CANCELLED-OFFLOAD-DELIVERY.md) distinguishes native task completion and logical delivery from bytes transferred by the delegate and credit held by the fixture provider. The [movable pipe cleanup replay](research/runtime-and-systems/RT-26/RT-26-MOVABLE-PIPE-CLEANUP.md) checks actual pending state, independent sibling settlement and the accepted late cancel request that still yields a completed result. The [ordinary executor credit boundary](research/runtime-and-systems/RT-26/EXECUTOR-ADMISSION-CREDIT-01/REPORT.md) compares exact five-byte provider settlement with actual movable-child admission before and after cancellation acknowledgement. The [Concurrent movable mapping attribution](research/runtime-and-systems/RT-26/RT-26-CONCURRENT-MOVABLE-MAPPING.md) separates virtual span, sampled private residency and unchanged pipe bytes under two scoped provider policies. The [Movable and cancellable quota replay](research/runtime-and-systems/RT-26/RT-26-MANAGED-MOVABLE-QUOTA-CANCEL.md) checks actual destination settlement and acknowledged cancellation on separate maintained test-host routes, with a refused dynamic movable offload. The [Managed quota CPU observations](research/runtime-and-systems/RT-26/RT-26-MANAGED-QUOTA-CPU-BRACKETS.md) attributes 36 nonoverlapping thread-clock brackets to separate providers and task observations while retaining the prior settlement trace.
  The [TCP cancelled offload replay](research/runtime-and-systems/RT-26/RT-26-TCP-CANCELLED-OFFLOAD.md) checks a native executor acknowledgment, socket arrival and dequeue, and separate quota experiment receipts. Maintained transport settlement stays open.
  The [quota reachability audit](research/runtime-and-systems/RT-26/EXECUTOR-PRODUCTION-QUOTA-REACHABILITY-01/REPORT.md) distinguishes real test-only ledger wiring from the ordinary admission and published read paths; the live shared-budget test remains open.
  [Study `runtime-budget-settlement`](research/research-management/registry/stage-5.json)

## 5.3 POSIX architecture and conformance

**Estimated research complexity:** **9/10** — platform profiles, API semantics, conformance evidence, and runtime boundaries.

- [x] Compare candidate POSIX editions and profiles under LL-013–019. Map each requirement to a contract, a test or a documented gap. Recommend an initial subset and explain its portability limits. The scoped Linux syscall and synchronous regular-file decisions in [ADR-059](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/059-linux-syscall-result-domains.md) and [ADR-060](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/060-stdlib-io-sync-files.md) do not select a POSIX edition. [Supporting report](research/runtime-and-systems/RT-10/RT-10-LLMLANG-POSIX-COPY-COMPARISON.md)
  [Study `posix-profile-comparison`](research/research-management/registry/stage-5.json)
- [x] Select Linux x86-64 as the first native Linux architecture. The [first delivery milestone](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/PLAN.md#L949) names Linux x86-64; [ADR-040](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/040-native-primitive-contracts.md), [ADR-059](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/059-linux-syscall-result-domains.md) establish its native primitive and exact syscall ABI boundaries. This does not claim support for AArch64 or RV64.
  [Study `first-native-linux-architecture`](research/research-management/registry/stage-5.json)

Exercise the same file operations on the portable and native paths. Compare return values, error mapping, partial I/O and cleanup against a pinned reference. The [copy comparison](research/runtime-and-systems/RT-10/RT-10-LLMLANG-POSIX-COPY-COMPARISON.md) runs the actual LLMLang Linux artifact against two POSIX C providers for 66 cases. It maps LL-013–019 to the evidence and gaps. A second LLMLang runtime provider and full edition conformance remain open.

The [§8.2 Linux syscall package implementation plan](#82-linux-syscall-package-implementation-plan) covers the native x86-64 syscall ABI and its public LLMLang contracts.

**Research exit.** Report the typed executable subset, reference execution, contracts and observable differences for one end-to-end POSIX example, including errors. Mark unverified behaviors and retain counterexamples. A conformance claim requires passing evidence for every claimed requirement.

### 5.3.1 Implement glibc in LLMLang

**Goal** — implement the GNU C Library in LLMLang for Linux, starting with Linux x86-64 and the System V C ABI. Implement library behavior in LLMLang and use `syscalls` for kernel access. Document any low-level adapters used for entry points or machine-specific operations. The portable POSIX layer backed by system libraries is a separate LLMLang profile. A pinned glibc release defines the full compatibility target. The initial integration uses the shared record layout and native thread substrate with an independently built C client. [libc implementation plan](plan-libc.md) · [Linux syscall package plan, §8.2](#82-linux-syscall-package-implementation-plan) · [RT-10 POSIX architecture](research/runtime-and-systems/RT-10/POSIX-RUNTIME-ARCHITECTURE.md) · [GNU C Library manual](https://sourceware.org/glibc/manual/latest/html_node/)

#### Function groups and end-to-end examples

| Group | Example functions | End-to-end example |
|---|---|---|
| Memory, strings, and conversions | `memcpy`, `memmove`, `strlen`, `strtol`, `qsort` | Parse numbers and copy between overlapping buffers. |
| Allocation and memory mapping | `malloc`, `calloc`, `realloc`, `free`, `mmap` | Grow a buffer and handle allocation failure. |
| Files, directories, and streams | `open`, `read`, `stat`, `readdir`, `fopen`, `fwrite`, `printf` | Copy a file and print formatted output from C. |
| Processes, signals, time, and IPC | `fork`, `execve`, `waitpid`, `sigaction`, `clock_gettime`, `pipe`, `poll` | Launch a child process with redirected output. |
| Sockets and name services | `socket`, `connect`, `recv`, `getaddrinfo`, `getpwnam_r` | Exchange data over local TCP and resolve names with a pinned Name Service Switch (NSS) configuration. |
| Threads and synchronization | `pthread_create`, `pthread_join`, `pthread_mutex_lock`, `pthread_cond_wait`, `sem_wait` | Pass data through a shared queue and test wakeups and cancellation. |
| Locales, Unicode, and encodings | `setlocale`, `strcoll`, `mbrtowc`, `iconv`, `gettext` | Sort in a specified locale and handle an incomplete multibyte sequence. |
| Math and floating point | `sin`, `exp`, `strtod`, `fesetround`, `fetestexcept` | Check rounding, NaN handling, and floating-point exceptions. |
| Dynamic loading and GNU extensions | `dlopen`, `dlsym`, `dlvsym`, `getopt_long`, `asprintf` | Load a library with a versioned symbol and parse long options. |

The table lists initial work groups. The pinned release inventory defines full coverage. It includes headers, types, macros, exported symbols and symbol versions, plus the startup objects, loader, modules, and data required by the declared profiles. Record each item's interface origin (ISO C, POSIX, GNU, or Linux), dependencies, support status, and evidence.

The diagram follows a call from C. Memory and string algorithms can run entirely within the library. Operations that need the kernel use the native syscall package.

```mermaid
flowchart LR
    C["C application"] --> A["Public C headers and target ABI"]
    A --> L["GNU libc functions implemented in LLMLang"]
    L --> S["syscalls for kernel access"]
    S --> K["Linux x86-64 kernel"]
```

#### Milestones and acceptance criteria

1. **Pin the target profile and reference.** Record the glibc release, minimum Linux version and configuration, compiler versions, linking modes, and environment settings. Build a versioned API and ABI inventory from the reference headers and artifacts. Track source compatibility, observable behavior, and binary compatibility separately.
2. **Validate the first static and shared-library slices.** Implement minimal program startup and termination, `errno`, `memmove`, `strlen`, `read`, `write`, and `_exit` for the independent native slice. Separately, use the shared-library build and generated header for the initial C ABI subset. Run independently compiled C clients and check output, errors, exit status and artifact dependencies. Exercise the shared runtime's thread-local `errno` before testing its task-local slot with the executor, both coroutine kinds and migration. [libc integration gates](plan-libc.md)
3. **Expand the API and behavioral tests.** Add allocation, file I/O, stdio and variadic calls, processes, signals, and time, then networking and threads. Cover resource ownership, errors, partial I/O, `EINTR`, thread-local `errno`, cancellation, and cleanup. Expand coverage to DNS and NSS, locales, encodings, `libm`, and GNU extensions. Compare defined behavior against the reference in a pinned environment and add dedicated boundary tests.
4. **Validate binary compatibility separately.** Build shared artifacts and check ELF symbols and symbol versions, calling conventions, public structure layouts, thread-local storage, and startup objects. Then check the loader, relocations, dynamic loading, and required modules. Run representative C binaries linked against the reference release in an isolated test environment without recompiling them. Publish results for each claimed configuration and set of symbol versions.

**Research exit.** Compare coverage with the pinned glibc inventory, report the tested examples and identify missing contracts, behavior and ABI evidence for each group. Recommend which profiles warrant further implementation.

**Release criteria.** Map the entire declared profile to the inventory and cover it with contracts, behavioral tests, and applicable ABI checks. For each release, publish a CI coverage matrix, limitations, and reproducible results. Claim a full replacement for the selected profile only when all required coverage is complete and independently built consumers pass.

## 5.4 Freestanding embedded and real-time firmware (RT-37)

**Priority:** P0 shared foundation; P1 pilot. [Research brief](research/runtime-and-systems/RT-37/README.md) · [Issue #440](https://github.com/aivibeflow/LLMLang/issues/440).

**Required MCU target families:** STM32F1, STM32F4 and ESP32. These are research targets, not currently supported production devices. Preserve generic Cortex-M and RV64 research; ESP32-C3/C6-class RV32 is distinct from RV64.

| MCU family / profile | CPU and instruction set | Initial integration candidates |
|---|---|---|
| STM32F1 | ARM Cortex-M3, ARMv7-M / Thumb-2 | STM32F103; CMSIS, STM32CubeF1 HAL/LL; bare metal and optional FreeRTOS |
| STM32F4 | ARM Cortex-M4 with FPU, ARMv7E-M / Thumb-2 | STM32F407; CMSIS, STM32CubeF4 HAL/LL; bare metal and optional FreeRTOS |
| ESP32 (original) | 32-bit Xtensa LX6, single/dual core by SoC | ESP32 DevKit-class board; ESP-IDF and FreeRTOS; separately investigate minimal bare-metal closure |
| ESP32 family extension candidates | Xtensa LX7 (S2/S3), RV32 RISC-V (C3/C6) | Pin exact SoCs and SDKs; evaluate independently, including ABI, radio/ROM dependencies and runtime restrictions |

- [x] Pin a device, ABI and SDK profile per required family. Compare startup dependencies, link maps and peripheral contracts against vendor sources. Run the Cortex-M3 timer/GPIO firmware pilot on a pinned emulator and check traces against an independent model. If the emulator is unavailable, recheck [recorded emulator traces](research/runtime-and-systems/RT-37/MCU-GPIO-TIMER-UART-01/arm-emulator-evidence.json) against the model and identify missing observations. Separate generic Cortex-M results from device-specific results. Use available board observations only within their documented scope. For unavailable boards, supply a replay procedure with calibration inputs and expected observations for timing, DMA, peripherals and deployment. The [hosted replay](research/runtime-and-systems/RT-37/RT-37-CROSS-MCU-GPIO-TIMER-UART-2026-11-25.md#hosted-replay-of-the-generic-and-stm32-pilots) reproduces generic QEMU and STM32 Renode evidence, checks the archived ESP32 trace and supplies the physical replay procedure. A device replay remains necessary for physical conformance claims. Supply a reproducible DMA case for each applicable board with the channel, buffer contents, transfer count, cache policy, calibration inputs and expected completion and readback observations. Include a control for premature buffer reuse. The [DMA replay](research/runtime-and-systems/RT-37/RT-37-MCU-DMA-REPLAY.md) supplies three board cases and qualifies the STM32 ELF and buffer layout. The [pinned ESP-IDF application link](research/runtime-and-systems/RT-37/RT-37-ESP32-DMA-SDK-LINK.md) qualifies the unchanged ESP32 case and internal DRAM placement in the recorded reproducible tooling profile. The [same-ELF STM32 calibration replay](research/runtime-and-systems/RT-37/RT-37-DMA-SAME-ELF-CALIBRATION.md) observes both exact images refusing to start DMA under the selected emulator clock models.
  [Study `firmware-target-replay`](research/research-management/registry/stage-5.json)

Vendor references: [STM32F1](https://www.st.com/en/microcontrollers-microprocessors/stm32f1-series.html), [STM32F4](https://www.st.com/en/microcontrollers-microprocessors/stm32f4-series.html), [ESP32 family comparison](https://docs.espressif.com/projects/esp-idf/en/v5.0/esp32/hw-reference/chip-series-comparison.html), [Espressif board selection](https://docs.espressif.com/projects/esp-techpedia/en/latest/esp-friends/get-started/board-selection.html). See [RT-37 target details](research/runtime-and-systems/RT-37/README.md#target-families-and-device-profiles).

**Dependencies:** RT-03/04/07/08/09/10/13/16/32/33/34/36 and Stage 6 native lowering. **Research exit.** Report the profile comparison, firmware execution evidence, negative controls, unsupported operations and trust boundaries. Identify where missing lowering limits the experiment to reference firmware. Require board-specific observations before claiming physical behavior. Hardware timing bounds also need a justified timing model and calibrated evidence.

---

# Stage 6 — Translation, backends, implementation selection, and optimization

[Research results](RESEARCH.md#stage-6--translation-backends-implementation-selection-and-optimization)

Start with an explicit reference semantics for the subset shared by the backends under test.

**Purpose:** realize the same source semantics on multiple targets without making any target language the source of truth.

[Bootstrap implementation plan for C11 and direct LLVM IR](plan-bootstrap.md)

## 6.1 Translation architecture

**Estimated research complexity:** **9/10** — source semantics and preservation obligations must survive multiple translation stages.

- [x] Compare direct lowering from typed SPG with lowering through a normalized target-independent IR. Track source locations, errors, ordered effects and proof obligations on identical inputs. Report divergences and the cost of each translation step. [ADR-039](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/039-unified-compilation-and-contract-verification.md) adopts shared resolved typed SPG semantics but leaves the internal layout of the lowering boundary open. [Bounded direct and normalized native lowering](research/compiler-and-translation/RT-09/RT-09-NATIVE-LOWERING-BOUNDARIES.md).
  [Study `direct-and-normalized-lowering`](research/research-management/registry/stage-6.json)

- [ ] Derive and replay a complete fixed output loan in the current typed caller and selected native output. The [fixed ABI loan report](research/compiler-and-translation/RT-09/RT-09-FIXED-ABI-LOANS.md) records the bounded geometry comparison and historical Linux wrapper observations.
  [Study `fixed-abi-loan-evidence`](research/research-management/registry/stage-6.json)

- [ ] Check that ordinary target-word lowering preserves explicit integer conversions and their evidence when the selected ABI changes. The [detached i686 replay](research/compiler-and-translation/RT-09/WORD-LOCAL-I686-01/REPORT.md) records the cross-build, host launch and emulated observations under their separate scopes.
  [Study `target-word-abi-replay`](research/research-management/registry/stage-6.json)

Recommend an IR boundary and document the preservation argument, assumptions and unresolved cases for each route. [ADR-076](draft/adr/076-target-profile-capability-bitset.md) accepts textual feature sets, `only_features` over the exact reachable closure, and the composite C11/Rust bootstrap profile. Track implementation of the adopting rule and metadata encodings, target-aware analysis, profile admission and backend conformance separately. Accepted selectors do not imply target support.

<a name="required-bidirectional-translation-study-rt-30"></a>

### 6.1.1 Required bidirectional translation study (RT-30)

**Research brief:** [RT-30 — Bidirectional Semantic Translation](research/compiler-and-translation/RT-30/RT-30-BIDIRECTIONAL-SEMANTIC-TRANSLATION.md). Coordinate with RT-13, RT-28, and RT-29. Extend the translation and importer coverage beyond the restricted semantic profiles, validate production provenance and general translation obligations, and measure shared runtime lifecycle and dispatch costs.

- [x] Identify which importer and exporter guarantees survive a round trip through another language. Extend the matrix to an ownership or lifecycle case beyond wrapping arithmetic. Check exact source provenance, failure and cleanup in both directions and measure runtime dispatch and lifecycle costs. [Evidence](research/compiler-and-translation/RT-30/RT-30-DIRECTIONAL-REPLAY-2026-11-25.md) The [bounded C, LLMLang and Rust lifecycle replay](research/compiler-and-translation/RT-30/RT-30-OWNED-LIFECYCLE-ROUNDTRIP.md) checks stored source provenance, transfer and cleanup, and records dispatch and lifecycle timings for native artifacts in both directions.
  [Study `bidirectional-translation`](research/research-management/registry/stage-6.json)

## 6.2 Backend selection and cross-backend validation

**Estimated research complexity:** **9/10** — requires at least two independently validated realizations of a shared semantic subset.

Broaden platform and effect coverage using the same reference programs on at least two backends. If a target is unavailable, compare generated code and fixed reference traces and identify missing execution evidence. Record disagreements and rejected inputs by target and recommend where to extend coverage first.

- [ ] Determine which effectful programs preserve reference observations across targets. Run the same extended effect and resource cases on two backends across the target matrix. Compare trace and rejection outcomes, distinguish artifact inspection from execution and prioritize unresolved disagreements. [Evidence](research/compiler-and-translation/RT-13/RT-13-COMMON-SUBSET-BACKEND-RECEIPTS-2026-11-25.md) The [real descriptor lifecycle](research/compiler-and-translation/RT-13/RT-13-REAL-DESCRIPTOR-LIFECYCLE.md) compares native Linux x86-64 and Wasm32/WASI at O0 and O2 using real files, ordered effects and post-close observations. The [Linux user-emulation replay](research/compiler-and-translation/RT-13/RT-13-REAL-DESCRIPTOR-LINUX-USER.md) checks AArch64 and RV64GC against the same real descriptor workload, separating emulated guest effects and remaining target coverage. The [freestanding raw Linux replay](research/compiler-and-translation/RT-13/RT-13-REAL-DESCRIPTOR-RAW-LINUX.md) adds exact native x86-64 and emulated AArch64 descriptor effects without libc. The [JavaScript-hosted Wasm descriptor replay](research/compiler-and-translation/RT-13/RT-13-JS-HOST-DESCRIPTOR.md) compares order, failure, lifetime and actual file bytes with the same native Linux fixture. Windows, embedded and atomic profiles remain open. The [paired shared-slot atomic study](research/compiler-and-translation/RT-13/RT-13-SHARED-SLOT-ATOMIC.md) compares an actual common C handoff on native pthread and Node Wasm workers. Other target and progress guarantees remain open. The [AArch64 shared-slot replay](research/compiler-and-translation/RT-13/RT-13-AARCH64-SHARED-SLOT.md) checks hosted exclusive and LSE paths under QEMU and records an exact unsupported CPU feature control. The [RV64GC shared-slot replay](research/compiler-and-translation/RT-13/RT-13-RV64GC-SHARED-SLOT.md) checks linked atomic operations, matching hosted traces and explicit compilation refusal without A. The [hosted cancellation cleanup replay](research/compiler-and-translation/RT-13/RT-13-HOSTED-CANCEL-CLEANUP-PORTABILITY.md) compares ownership and trace outcomes in native C++ and Node Wasm, including six cases where matching scalar results hide different retained owners. The [floating-point environment scope replay](research/compiler-and-translation/RT-13/RT-13-FENV-SCOPE-PORTABILITY.md) checks strict addition and exception flag restoration on native x86-64 and emulated AArch64 and RV64GC. The [positioned descriptor effect replay](research/compiler-and-translation/RT-13/POSITIONED-DESCRIPTOR-PORTABILITY-01/REPORT.md) compares two-cursor behavior in 56 executions across four target profiles and records changed read position under both seek controls. The [Real pipe EOF and close replay](research/compiler-and-translation/RT-13/PIPE-EOF-PORTABILITY-01/REPORT.md) compares read, EOF and close across four exact execution profiles and records host descriptor closure and missing-import refusal in WASI.
  The [descriptor-alias comparison](research/compiler-and-translation/RT-13/INHERITED-DESCRIPTOR-ALIAS-01/REPORT.md) distinguishes shared cursors from independent opens in Linux POSIX and Node WASI, without claiming broader target coverage.
  [Study `backend-effect-portability`](research/research-management/registry/stage-6.json)

## 6.3 LLVM backend

**Estimated research complexity:** **9/10** — lowering, UB/poison, target behavior, and source-to-IR preservation.

- [x] Build a reproducible workload set from repository examples and generated boundary cases. Pin compiler versions, flags, target and machine details. Measure compile time, runtime and artifact size over repeated runs and report variability and limits on generalization. [Scoped native backend study](research/compiler-and-translation/RT-13/RT-13-SHARED-LLVM-MODES.md). The [repository workload study](research/compiler-and-translation/RT-13/RT-13-REPOSITORY-LLVM-WORKLOADS.md) checks two shipped programs and two exact generated families at paired O0 and O3, records variability and sizes, and exercises the unsupported direct LLVM and JIT selectors.
  [Study `llvm-workload-coverage`](research/research-management/registry/stage-6.json)
- [x] Compare a shared backend with mode-specific alternatives for Debug, Release and JIT. Report correctness against the reference before comparing performance, portability and maintenance costs. For unavailable modes, document the missing capabilities and reproducible test inputs. [Scoped native backend study](research/compiler-and-translation/RT-13/RT-13-SHARED-LLVM-MODES.md). The [matched six-mode comparison](research/compiler-and-translation/RT-13/RT-13-MATCHED-BACKEND-MODES.md) measures 60 fresh processes and checks linked callback origins. The [origin refresh replay](research/compiler-and-translation/RT-13/RT-13-MODE-ORIGIN-REFRESH.md) measures source-map changes and AOT artifact replacements after one exact source refactor, with separate debugger coverage. The [matched warm-loop replay](research/compiler-and-translation/RT-13/RT-13-MODE-WARM-LOOP.md) compares steady-state call costs for LLVM AOT O0, AOT O3 and ORC O3 through the same oracle-checked host driver. The [matched AArch64 guest replay](research/compiler-and-translation/RT-13/RT-13-MODE-AARCH64-PORTABILITY.md) executes all three LLVM modes on a pinned AArch64 guest and isolates ORC launcher path sensitivity. The [ORC registered origin maintenance replay](research/compiler-and-translation/RT-13/RT-13-MODE-ORC-REGISTERED-ORIGINS.md) checks two explicit registration lifecycles and changed debug origins at identical native callback instructions. The [Cranelift native warm comparison](research/compiler-and-translation/RT-13/RT-13-CRANELIFT-MATCHED-WARM-LOOP.md) compares Cranelift and the three LLVM modes through an exact shared driver. The [Cranelift AArch64 guest comparison](research/compiler-and-translation/RT-13/RT-13-CRANELIFT-AARCH64-PORTABILITY.md) executes the same guest driver and checks exact behavior and distinct preparation clocks for the alternative JIT. The [separate GNU and Rust AArch64 replay](research/compiler-and-translation/RT-13/RT-13-SEPARATE-AOT-AARCH64.md) checks the two remaining AOT alternatives on the same guest and verifies linked origins, detached debug binding and GNU path normalization. The [independent six-mode completion review](research/compiler-and-translation/RT-13/RT-13-MODE-COMPARISON-COMPLETION.md) checks matched correctness, timing, portability and artifact maintenance on the original checked-add workload. It records distinct emulated evidence and the remaining interactive debugger and production adoption scope.
  The [preregistered backend-mode requalification](research/compiler-and-translation/RT-13/BACKEND-C3-REQUALIFICATION-01/REPORT.md) compares the six native and six emulated modes after correctness checks, separating ORC setup, whole-process timing and maintenance evidence.
  [Study `backend-mode-alternatives`](research/research-management/registry/stage-6.json)
- [x] Recommend an initial configuration and fallback behavior. List non-goals, unsupported target combinations and evidence that would change the recommendation. [ADR-016](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/016-compiler-bootstrap.md) establishes the Rust bootstrap route and calls for fallback investigation. The production backend configuration remains open. [Scoped native backend study](research/compiler-and-translation/RT-13/RT-13-SHARED-LLVM-MODES.md).
  [Study `backend-fallback-policy`](research/research-management/registry/stage-6.json)

Use direct LLVM IR for B3a through B4a. Compare production candidates under LL-020 before B4b. Extend the target matrix and lowering validation. Check target-specific preservation under optimization, including overflow, pointer bounds and ordered effects. Apply the accepted size-aware transformation policy to the future LLVM backend. [Optimization decision](draft/adr/081-size-aware-llvm-optimization.md)

## 6.4 Implementation discovery, selection, and optimization

Compare implementation selection policies under concurrent updates. Include stale candidates, ambiguous matches and changed provider contracts.

**Research exit.** Report comparisons with the reference by backend, target limits, counterexamples and recommendations. Report which inputs preserve the reference behavior and where evidence is incomplete. Claim cross-backend agreement only for a defined subset validated on both routes. Implementation selection must always enforce operation identity and compatibility checks.

- [ ] Test whether concurrent provider updates can invalidate an implementation choice before binding. Interleave selection, contract edits and binding under each policy. Compare against exhaustive resolution on the active revision and record stale, ambiguous or incompatible selections and their diagnostics. [Evidence](research/semantic-representation/RT-35/RT-35-HARD-COMPATIBILITY-AND-AMBIGUITY-2026-11-25.md) The [two-client binding replay](research/semantic-representation/RT-35/RT-35-PROVIDER-REVISION-BINDING.md) exercises stale revision, target tie and incompatible publication controls through the ordinary Toolchain. The [two-order target grid](research/semantic-representation/RT-35/RT-35-PROVIDER-TARGET-ORDER.md) compares 48 ordinary successful queries and ten stale refusals against exhaustive active and retained rows; the earlier replay supplies exact native and incompatible-publication evidence. Actual binding, including the rejection or redirection consequence, still needs comparison under the other declared policies. The [independent Q3 review](research/research-management/RT-00/RT-00-Q3-FOUR-CLOSURE-REVIEW.md) confirms the current-revision results and preserves the open requirement for the other binding routes. The [authored rebind replay](research/semantic-representation/RT-35/RT-35-PROVIDER-AUTHORED-REBINDS.md) adds retained-version and explicit live authoring outcomes. An automatic candidate-only binding policy remains unexercised. The [Provider policy adapter replay](research/semantic-representation/RT-35/RT-35-PROVIDER-POLICY-ADAPTER.md) executes three exact research policies through ordinary explicit binding, comparing stale, tied and incompatible provider histories.
  The [maintained tool boundary check](research/semantic-representation/RT-35/MAINTAINED-SELECTION-BOUNDARY-01/REPORT.md) measures ordinary discovery but does not exercise an automatic selection and publication operation.
  The [concurrent write study](research/semantic-representation/RT-35/CONCURRENT-WRITES-01/REPORT.md) compares all three client policies across memory, JSON and SQLite. Replay the competing edits against a maintained policy-consuming publication operation when available.
  [Study `provider-selection-races`](research/research-management/registry/stage-6.json)

## 6.5 OS kernels and verified microkernel feasibility (RT-38)

**Priority:** P1. [Research brief](research/runtime-and-systems/RT-38/README.md) · [Issue #441](https://github.com/aivibeflow/LLMLang/issues/441).

- [x] Document which RT-37 assumptions transfer and run the pinned single-core RV64 emulator pilot. If the emulator is unavailable, audit the build inputs and recheck [archived traces](research/runtime-and-systems/RT-38/RV64-LIVE-FRAME-IPC-01/evidence.json). Compare frame allocation, isolation and IPC traces with an independent model. Analyze ordering under symmetric multiprocessing (SMP) and DMA in separate bounded models. Supply hardware replay cases for timing, cross-core visibility and device effects where native measurements are unavailable. [Supporting report](research/research-management/RT-00/RT-00-RV64-COHORT-REPLAY-2026-11-25.md)
  [Study `rv64-kernel-pilot`](research/research-management/registry/stage-6.json)

The [cohort audit and physical replay cases](research/research-management/RT-00/RT-00-RV64-COHORT-REPLAY-2026-11-25.md) record the 25 QEMU configurations, independent trace checks and separate CPU and device receipt conditions. Actual native SMP and DMA observations remain open.

**Dependencies:** RT-37 profile/pilot, RT-03/04/07/08/09/10/13/16/32/33/34/36 and Stage 6 lowering. **Research exit.** Report which kernel properties the bounded pilot supports, falsifies or leaves unresolved. Document reproduction steps and gaps in proof or trusted components. Reserve physical timing, SMP and DMA claims for matching hardware evidence. The pilot cannot establish full-kernel verification or production readiness.

### 6.5.1 seL4 x86-64 end-to-end verification (RT-38 extension)

**Status:** Planned; [proposed ADR-084](draft/adr/084-sel4-x64-end-to-end-verification.md) · [X64 end-to-end verification research](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-END-TO-END.md) · [#1095](https://github.com/aivibeflow/LLMLang/issues/1095). Reuse KRN-01–14; do not replace the RV64 pilot or count this as a new RT direction. Proof work remains open.

- [ ] X64-M0: Pin and replay upstream X64 specification/design/C refinement for PC99, recording scope and actual results. The [upstream X64 baseline](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-UPSTREAM-BASELINE.md) pins exact source statements and sessions and records the storage-limited proof replay attempt. The [upstream CI audit](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-UPSTREAM-CI.md) checks six official X64 success records at the same source commit and preserves the independent replay boundary. The [CSpec preprocessing replay](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-CSPEC-INPUT.md) builds the exact C input for both PC99 domain settings and compares it against direct CMake output. The [kernel configuration theory replay](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-KERNEL-CONFIG.md) verifies three fresh profiles, plus a stale domain-count control when reusing the direct Makefile target. The [bitfield definition replay](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-BITFIELD-DEFS.md) checks the three generated theories and the exact UMM prerequisite for proof generation. The [proof input replay](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-PROOF-INPUT-READY.md) reconstructs the upstream regression and session selections and generates the 72 X64 design inputs without an Isabelle session run. The [proof launcher preflight](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-PROOF-RUNNER-PREFLIGHT.md) checks exact architecture and proof-option propagation. It enumerates the selected tests and leaves execution of the pinned proofs open. The [Official X64 proof job log recovery](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-OFFICIAL-JOB-LOGS.md) matches all reported targets, the actual manifest pins and restored heaps, and independently checks release source tree differences. The fresh exact Isabelle replay remains open. The [Fresh X64 replay feasibility](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-FRESH-RUNNER.md) pins the exact runner inputs and architecture and independently bounds the workbench archive. Full fresh prover execution stays open. The [optional hosted provisioning smoke](research/runtime-and-systems/RT-38/X64-ISABELLE-HOSTED-SMOKE-01/REPORT.md) checks the deployed Isabelle workbench with a proved HOL theorem and a refused false theorem in strict mode. Full release proof execution remains open. The [proof-admission census](research/runtime-and-systems/RT-38/X64-PROOF-ADMISSION-CENSUS-01/REPORT.md) traces the initialization premises named in source and leaves theorem-object verification open.
  The [ExecSpec cold-input preflight](research/runtime-and-systems/RT-38/X64-EXECSPEC-COLD-INPUT-01/REPORT.md) regenerates exact release proof inputs in two clean trees and identifies the bounded upstream session prerequisite for a strict hosted run.
  The [first hosted ExecSpec receipt](research/runtime-and-systems/RT-38/X64-EXECSPEC-COLD-INPUT-01/HOSTED-RECEIPT-01/REPORT.md) checks strict options, exact inputs and the document failure before ExecSpec.
  The [ExecSpec retry qualification](research/runtime-and-systems/RT-38/X64-EXECSPEC-COLD-INPUT-01/HOSTED-DOCUMENT-RETRY-01/REPORT.md) independently resolves presentation settings across the cold selection while retaining strict proof checks.
  The [qualified cold ExecSpec receipt](research/runtime-and-systems/RT-38/X64-EXECSPEC-COLD-INPUT-01/HOSTED-RETRY-RECEIPT-01/REPORT.md) checks actual Word_Lib and X64 ExecSpec completion, strict settings and a fresh heap digest. ASpec, Refine, CRefine and theorem dependencies remain open.
  The [ASpec input qualification](research/runtime-and-systems/RT-38/X64-ASPEC-COLD-INPUT-01/REPORT.md) reproduces the exact X64 preparation from two clean trees and distinguishes path-sensitive presentation inputs from the proof-input manifest.
  The [cold ASpec one-shot](research/runtime-and-systems/RT-38/X64-ASPEC-HOSTED-01/REPORT.md) defines the exact release inputs, strict proof-only assumptions and hosted resource limits for the requested run.
  [Study `x64-m0-upstream-refinement`](research/research-management/registry/stage-6.json)
- [ ] X64-M1: Qualify a freestanding privileged machine model, ABI, features, MMU/TLB, trap/context, boot and ELF closure with independent negative cases. The [higher-half ELF pilot](research/runtime-and-systems/RT-38/RT-38-X64-HIGHER-HALF-ELF.md) checks the exact load layout of a freestanding synthetic image with independent binutils and Lean evidence and fifteen metadata refusal controls. The [X64 model source audit](research/runtime-and-systems/RT-38/RT-38-X64-MODEL-SOURCE-SCOPE.md) checks ACL2/Sail lineage and separates exact source availability from system-view qualification. The [pinned PC99 build audit](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-BUILD-SCOPE.md) builds both default and fast-path-disabled upstream images and checks their exact generated configuration and ELF headers. The [PC99 boot qualification](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-BOOT-QUALIFICATION.md) executes early CPU-feature checks on both exact images through GRUB and verifies a user-mode probe in a distinct diagnostic profile. The [Bochs PCID-enabled handoff](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-BOCHS-BOOT.md) reaches the exact ring-three probe on both pinned images and checks the observed translation and unmapped null page. The [seL4_Yield replay](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-BOCHS-YIELD.md) follows one real syscall through the exact handler and user ABI return on each image. The [physical page-walk study](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-PC99-PAGE-WALK.md) reads the live paging words, validates the mapped probe and absent null page, and independently checks both through Lean. Physical hardware, broader trap and MMU closure remain open. The [linked INVPCID replay](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-PC99-INVPCID.md) observes the type-2 instruction complete at boot on both exact images, with cache effects still open. The [XSAVE boot replay](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-XSAVE-BOOT.md) observes XSETBV and the configured context size on both exact images, and the linked refusal with XSAVE disabled on the same fast-path-disabled image. The [PC99 timer IRQ replay](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-PC99-TIMER-IRQ.md) checks the exact linked interrupt frame, handler and IRETQ restoration on both images under Bochs. The [PC99 syscall and return flags replay](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-SYSCALL-RETURN-FLAGS.md) checks saved state and restored flags and selectors at exact linked instructions on both upstream images. The [PC99 TSS and interrupt stack replay](research/runtime-and-systems/RT-38/PC99-TSS-IST-01/REPORT.md) checks linked task-register setup and independently binds an APIC timer frame to the live IST1 stack on both original kernels. The [PC99 long mode replay](research/runtime-and-systems/RT-38/PC99-LONG-MODE-01/REPORT.md) checks the exact linked transition, independent page walk, first instruction bytes and retirement on both original kernels. The [PC99 timer IRQ FS context replay](research/runtime-and-systems/RT-38/PC99-IRQ-FS-CONTEXT-01/REPORT.md) observes the exact linked save and restoration of FS base and validates the returned user marker. The [PC99 M1 transition census](research/runtime-and-systems/RT-38/PC99-M1-TRANSITION-CENSUS-01/REPORT.md) maps bounded reached and excluded instruction sites on both exact kernels and observes a new initial FPU save and restore. The [PC99 descriptor load replay](research/runtime-and-systems/RT-38/PC99-DESCRIPTOR-LOADS-01/REPORT.md) observes three previously unsampled sites per image and checks all 256 installed IDT gates against exact linked symbols. Gate delivery and general system correspondence remain open. The [boot control-register study](research/runtime-and-systems/RT-38/PC99-BOOT-CONTROL-REGISTERS-01/REPORT.md) checks exact CR0.WP and independent SMAP and SMEP branch selections on two stock PC99 images in Bochs. Access enforcement and physical observations remain open.
  [Study `x64-m1-machine-model`](research/research-management/registry/stage-6.json)
- [ ] X64-M2: Check source refinement for components and then the full admitted reachable kernel; discharge or enumerate exact premises. The [linked Yield dispatch replay](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-YIELD-DISPATCH.md) follows the selected case and its scheduler call sites on both exact images. The [ready-priority selector](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-READY-PRIORITY.md) checks the maximal ready priority for one coherent domain view in Lean and compares 33,009 native inputs per mode. Queue consistency and the remaining scheduler and kernel transitions remain open. The [ordered queue-head helper](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-QUEUE-HEAD.md) checks an exact supplied list-head projection and 5,344 native observations. Concrete queue/TCB correspondence and switch effects remain premises. The [exact scheduler-view composition](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-SCHEDULER-COMPOSE.md) invokes the prior exact priority and head helpers in one native caller and checks 65,806 ordered cases. Real queue, TCB and switch-state premises remain open. The [PC99 singleton queue replay](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-SINGLETON-QUEUE-STATE.md) checks the exact ready queue bank and selected TCB in each upstream image. Multiple ready threads and LLMLang source correspondence remain open. The [PC99 two-thread scheduler replay](research/runtime-and-systems/RT-38/PC99-TWO-READY-QUEUE-01/REPORT.md) records the prerequisite refusal on the original kernels and FIFO handoff on the separately configured BootInfo profile. The [PC99 self-priority replay](research/runtime-and-systems/RT-38/PC99-SELF-PRIORITY-01/REPORT.md) joins exact source, linked comparisons and stores, and userspace replies on two upstream images for selected normal priority changes and an out-of-range refusal.
  [Study `x64-m2-source-refinement`](research/research-management/registry/stage-6.json)
- [ ] X64-M3: Compose checked source and translation proofs to the exact linked and loaded single-core image. The [PC99 load-material replay](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-LOADER-MATERIAL.md) checks all three loaded intervals at the GRUB handoff for each exact ELF, including file-backed bytes and zero tails. The [physical load composition proof](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-LOAD-COMPOSITION.md) shows when the observed segment relations give a unique combined initial RAM relation. The [Multiboot2 handoff replay](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-MULTIBOOT2-HANDOFF.md) checks the tagged block and exact boot module in memory for both upstream images. The [PC99 long mode transition premise](research/runtime-and-systems/RT-38/PC99-LONG-MODE-01/REPORT.md) checks the exact first linked higher-half instruction as a bounded premise for translation and boot composition. The [PC99 initial application ELF replay](research/runtime-and-systems/RT-38/PC99-ROOT-ELF-01/REPORT.md) checks the exact load, relocation, five-page user mapping and observations against independent ELF projection on both original kernels. The [PC99 runtime image replay](research/runtime-and-systems/RT-38/PC99-RUNTIME-IMAGE-01/REPORT.md) matches exact linked and originally loaded bytes for live text and read-only data under the active kernel root on both upstream profiles.
  The [PC99 PAT initialization study](research/runtime-and-systems/RT-38/PC99-PAT-INITIALIZATION-01/REPORT.md) compares the pinned boot source transform with linked instructions and actual register state on Bochs. Whole-LLMLang artifact composition stays open.
  [Study `x64-m3-binary-refinement`](research/research-management/registry/stage-6.json)
- [ ] X64-M4: Check integrity, access-control availability and confidentiality separately under explicit policy and observation models. The [upstream X64 policy-proof scope audit](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-SECURITY-SCOPE.md) checks registered policy targets, actual X64 selector refusal and the unresolved policy-proof scope. The [owned CNode guard replay](research/runtime-and-systems/RT-38/PC99-OWN-CNODE-GUARD-01/REPORT.md) checks an authorized copy and a documented guard refusal under a specific initial authority fixture on two upstream images.
  [Study `x64-m4-security-properties`](research/research-management/registry/stage-6.json)
- [ ] X64-M5: Prove SMP refinement/security with x86-TSO, atomics, interrupts and remote translation acknowledgement. The [two-core acknowledgement model](research/runtime-and-systems/RT-38/RT-38-X64-TWO-CORE-ACK.md) independently checks bounded ordering traces with completion and missing-wait controls. The [PC99 two-node startup replay](research/runtime-and-systems/RT-38/RT-38-X64-PC99-SMP-STARTUP.md) binds ordinary AP boot, lock acquisition and scheduling sites to the exact upstream image under Bochs. The [PC99 cross-core reschedule replay](research/runtime-and-systems/RT-38/PC99-SMP-RESCHEDULE-01/REPORT.md) observes exact interrupt delivery and a user thread on the second CPU in a separate capacity profile with a same-core control. The [PC99 blocking cross-core stall replay](research/runtime-and-systems/RT-38/PC99-SMP-STALL-01/REPORT.md) checks both arrival events, barrier transition, successful suspend and the separate absence-of-call control on the exact capacity profile. The [PC99 repeated cross-core stall replay](research/runtime-and-systems/RT-38/PC99-SMP-TWO-ROUNDS-01/REPORT.md) records two blocking rounds separated by a successful resume on the exact two-core ELF and an omitted-second-call control. The [PC99 affinity migration replay](research/runtime-and-systems/RT-38/PC99-SMP-AFFINITY-MIGRATION-01/REPORT.md) compares live affinity writes and user context continuity with a same-core control under an explicit observed startup premise.
  [Study `x64-m5-smp-refinement`](research/research-management/registry/stage-6.json)
- [ ] X64-M6: Verify separate VT-x/EPT and VT-d/DMA profiles; assess AMD variants separately. The [PC99 virtualization projection](research/runtime-and-systems/RT-38/RT-38-X64-VIRTUALIZATION-PROJECTION.md) checks the separate provider switches and profile-dependent invocation identities in configured and preprocessed inputs.
  [Study `x64-m6-virtualization-and-dma`](research/research-management/registry/stage-6.json)
- [ ] X64-M7: Verify any claimed combined profile, optional startup/fast path/features, independently replay and publish coverage and residual assumptions. The [X64 profile composition audit](research/runtime-and-systems/RT-38/RT-38-X64-PROFILE-COMPOSITION-AUDIT.md) verifies exact evidence links and independently measures the realized core and domain settings of five configure-only controls. The [PC99 combined manifest replay](research/runtime-and-systems/RT-38/PC99-COMBINED-MANIFEST-01/REPORT.md) rebuilds both pinned configurations and distinguishes detailed- and coarse-observer boot outcomes on the same combined ELF. The [PC99 APIC observer comparison](research/runtime-and-systems/RT-38/PC99-APIC-OBSERVER-01/REPORT.md) compares passive startup and exact paired stopping controls and identifies changed AP reset ordering on the same loaded image. The [PC99 passive startup quantum replay](research/runtime-and-systems/RT-38/PC99-PASSIVE-QUANTUM-01/REPORT.md) compares repeated exact passive starts over explicit emulator timing settings and separates AP trampoline acceptance from userspace or physical behavior.
  [Study `x64-m7-combined-profile`](research/research-management/registry/stage-6.json)

**Dependencies:** RT-37, RT-03/04/07/08/09/10/13/16/32/33/34/36, Stage 6 lowering, native VCG and certified checking, Lean and trusted Toolchain plans. M0 and M1 enable M2/M3; M3 precedes M4; M4 precedes M5/M6; M7 requires composition. See the roadmap for exact exit criteria and SEL4-X64-B01–B12 mutations. A source proof or emulator success is not a binary or hardware theorem.

### 6.5.2 General-purpose OS on a seL4-compatible LLMLang kernel

The [RT-38 research plan](research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/README.md) separates the privileged LLMLang implementation from a control running LLMLang services on upstream seL4. Start with single-core PC99 and follow the existing X64 verification gates. Each study remains open until its registered tests and independent checks are reported.

- [ ] [OS-01 Kernel and language boundary](research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/README.md#os-01-kernel-and-language-boundary) — Compare a privileged LLMLang slice with seL4 and run a mixed-language client and server on the reference kernel.
  [Study `os-kernel-boundary`](research/research-management/registry/stage-6.json)
- [ ] [OS-02 Components and resources](research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/README.md#os-02-components-and-resources) — Compare hierarchical delegation with central allocation under pressure, revocation and service replacement.
  [Study `os-resource-domains`](research/research-management/registry/stage-6.json)
- [ ] [OS-03 Asynchronous IPC](research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/README.md#os-03-asynchronous-ipc) — Compare synchronous calls, readiness events and queued completions under load, cancellation and peer failure. The [completion review](research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/CQ-CUT-01/REVIEW.md) closes c1 for the registered Linux schedules. Keep c2 open for matched measurements of all three transports on named hardware.
  [Study `os-async-ipc`](research/research-management/registry/stage-6.json)
- [ ] [OS-04 CPU policy and scaling](research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/README.md#os-04-cpu-policy-and-scaling) — Test interactive, periodic and background work under competing schedulers and per-core queues.
  [Study `os-scheduling`](research/research-management/registry/stage-6.json)
- [x] [OS-05 Namespaces and translators](research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/README.md#os-05-namespaces-and-translators) — Compare a shared VFS with per-client roots, on-demand translators and resource remapping. The [live resolver review](research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-05-LIVE-01/REVIEW.md) closes c2 for the fixed graph. The [lookup cost review](research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-05-COST-01/REVIEW.md) closes c1 for the paired Linux workloads. Launch-owner cancellation, concurrency and kernel integration remain follow-ups.
  [Study `os-namespace-routing`](research/research-management/registry/stage-6.json)
- [x] [OS-06 Recovery and live update](research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/README.md#os-06-recovery-and-live-update) — Inject crashes, hangs and incompatible upgrades and distinguish restart from state recovery. The [matched policy review](research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-06-MATCHED-C1/C1-REVIEW.md) closes c1 for a counter and a private Linux PTY. The [recovery and retry review](research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-06-GAP-C2/C2-REVIEW.md) closes c2 for serial process failures and delivery loss. Physical persistence and concurrent writer fencing remain follow-ups.
  [Study `os-recovery`](research/research-management/registry/stage-6.json)
- [ ] [OS-07 Compatibility environments](research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/README.md#os-07-compatibility-environments) — Check syscall interception and Linux behavior on the same unmodified ELF, separately from source compatibility and VM execution. The [fixed ELF review](research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-07-ELF-01/REVIEW.md) closes c2 for the emulated file service. Keep c1 open for native seL4 entry and authority checks.
  [Study `os-linux-abi`](research/research-management/registry/stage-6.json)
- [ ] [OS-08 Drivers and virtualization](research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/README.md#os-08-drivers-and-virtualization) — Compare a native device server and an isolated driver VM with explicit interrupt, DMA and reset boundaries.
  [Study `os-driver-isolation`](research/research-management/registry/stage-6.json)
- [ ] [OS-09 Integrated read across replacement](research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/README.md#os-09-integrated-read-across-replacement) — Replay a versioned read across namespace rebinding, server failure and delayed completion for native and Linux clients. The [host matrix review](research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-09-READ-C1/C1-REVIEW.md) closes c1 for the native broker API and interpreted ELF. Direct Linux covered normal rebinding. The admitted kernel and upstream comparison with revalidation costs remains open under c2.
  [Study `os-integrated-read`](research/research-management/registry/stage-6.json)

## 6.6 Cross-platform native interoperability and bidirectional FFI (cross-cutting)

[ADR-019 — Bidirectional native library interoperability](draft/adr/019-bidirectional-native-library-abi.md) records the accepted architecture for this requirement.

Recommend native profiles for further validation. Record support and release questions separately from the research results. **Priority:** P0 for the shared target/ABI model and first three hosted OS families. P1/P2 for additional target profiles as listed below.

**Goal:** LLMLang programs must be able to consume operating-system APIs and third-party native libraries, and LLMLang must be able to produce native libraries consumable by programs written in other languages. Preserve public semantic contracts across implementations and platforms; check binary compatibility independently. POSIX is an optional system-library facade, not a requirement of the language or every target.

<a name="target-research-matrix"></a>

### 6.6.1 Target research matrix

All listed OS/architecture pairs are in scope for research and eventual feasibility/conformance assessment, not claims of existing support. ARM64 means AArch64; x86-64 means AMD64; RISC-V 64 means RV64. Priorities order investigation, not exclusion. Record exact supported OS releases, SDKs, deployment constraints, architectures, ABI variants, and toolchains before claiming support.

| OS | CPU architectures | Shared libraries | Static libraries | Object format | Research priority |
|---|---|---|---|---|---|
| Linux | x86-64, AArch64, RV64 | .so | .a | ELF | P0 |
| macOS | AArch64, x86-64 | .dylib | .a | Mach-O | P0 |
| Windows | x86-64, AArch64 | .dll (and import library) | .lib (MSVC), .a where applicable | PE/COFF | P0 |
| FreeBSD | x86-64, AArch64 | .so | .a | ELF | P1 |
| Android | AArch64, x86-64 | .so | .a | ELF | P1 |
| iOS | AArch64 | dynamic frameworks / .dylib subject to platform packaging and loading rules | .a / static frameworks | Mach-O | P1 |
| OpenBSD | x86-64, AArch64 | .so | .a | ELF | P2 |
| NetBSD | x86-64, AArch64 | .so | .a | ELF | P2 |

The hosted matrix contains 16 OS/CPU pairs. Existing freestanding research additionally covers ARM Cortex-M (initial Cortex-M3, Thumb) in [RT-37](research/runtime-and-systems/RT-37/README.md) and RV64 (initial RISC-V QEMU microkernel target) in [RT-38](research/runtime-and-systems/RT-38/README.md). For these targets, investigate static archives, object-level C ABI and explicit runtime closure; do not assume a host OS or dynamic loader. Keep hardware/privilege profiles and any later RTOS profiles separate from hosted targets. Required embedded MCU families in §5.4 are STM32F1 (Cortex-M3), STM32F4 (Cortex-M4F) and ESP32 (Xtensa LX6); evaluate ESP32-family Xtensa LX7 and RV32 variants separately. Static archives/object-level interoperability, vendor SDK bindings and explicit runtime closure are required research topics; hosted matrix counts remain unchanged.

The Linux x86-64 System V pilot covers hosted scalar and by-value record exports in ELF shared libraries. C17 clients link against the generated header and library and resolve declared symbols through the loader. The pilot runs with optimization enabled and disabled and exercises a mixed integer/floating record and a larger nested record. The import side supports digest-pinned scalar and by-value record C functions in static ELF archives. Its fixture checks two archives with the same symbol name, a synchronous call back into a named LLMLang export, and a call to `abs` from the host libc archive. The hosted boundary supports nullable pointers to C scalars and requires explicit unsafe access. Nullable C function pointers support synchronous calls and an independently compiled callback round trip. The first libc slice covers shared ELF I/O with host TLS and an independent executable with initial-thread TLS. Shared-library imports and C static-library exports remain open. [Libc I/O evidence](draft/build/server/README.md#linux-libc-io-and-errno) · [Export evidence](draft/build/server/README.md#hosted-c-export) · [Import evidence](draft/build/server/README.md#hosted-c-imports).

<a name="architecture-and-research-vectors"></a>

### 6.6.2 Architecture and research vectors

```mermaid
flowchart TD
    O[OS APIs and third-party native libraries] --> I[FFI import: declarations, contracts, ABI]
    I --> S[LLMLang typed SPG and public interfaces]
    S --> E[FFI export: checked adapters and C ABI]
    E --> L[Static or shared native library and headers]
    L --> C[External C, C++, Rust, Python, Go, Java consumers]
    T[Target profile: OS, CPU, ABI, SDK, runtime] --> I
    T --> E
    P[Evidence and explicit trust premises] --> I
    P --> E
```

The diagram describes proposed import and export paths, not an implemented pipeline. Both directions bind an exact target profile and evidence; external consumers need not understand LLMLang's internal SPG.

- Compare a portable C ABI baseline with platform-native adapters (e.g. POSIX/libc, Windows API, Apple SDK, Android NDK); assess direct LLVM/native emission versus generated Rust/C shims and embedded runtimes. C ABI maximizes reach but cannot directly represent all semantic types or ownership; generated adapters add translation and runtime dependencies that must be explicit. Investigate language-specific bridges only where justified, without conflating C ABI compatibility with C++ ABI, JNI or other managed-runtime conventions.
- Compare static linking, load-time shared linking and runtime symbol resolution where supported. Record symbol visibility, versions, loader/search policy, dependency closure, relocation and code-signing/package constraints. A platform restriction may make a particular mode unsupported without eliminating the entire OS target.
- Compare header-driven binding generation with independently specified contracts. Headers describe representation and declarations but do not by themselves establish behavioral guarantees. Keep externally supplied contracts, assumptions, provider identity and ABI descriptors separately versioned and auditable.

<a name="work-packages-and-acceptance-gates"></a>

### 6.6.3 Work packages and acceptance gates

- [x] Inventory SDKs, compilers and runners by target and mode. Exercise imports and exports on available systems with independently compiled callers and negative ABI checks. Where native execution is unavailable, inspect cross-compiled artifacts, run emulated cases or compare versioned ABI specifications. Record the strongest evidence obtained for each direction. [Supporting report](research/compiler-and-translation/RT-13/RT-13-FFI-HOSTED-CLOSURE-RECHECK.md)
  [Study `ffi-toolchain-coverage`](research/research-management/registry/stage-6.json)
- [x] Audit the matrix against all 16 hosted pairs and the separate freestanding profiles. For every unavailable or restricted mode, record the reason, required SDK or device and a concrete validation procedure. Recommend priorities for production evaluation. The [hosted closure recheck](research/compiler-and-translation/RT-13/RT-13-FFI-HOSTED-CLOSURE-RECHECK.md) reproduces the 16-cell matrix and the freestanding pilot, adds eight BSD/Android ELF closure and dependency controls, and supplies target-specific SDK and loader follow-ups. Full platform execution and production admission remain open.
  [Study `ffi-target-matrix`](research/research-management/registry/stage-6.json)

**Dependencies:** RT-03/04 (source semantics, effects, ownership), RT-05/20 (public interface identity and provider binding), RT-09 (C ABI/layout), RT-10 (OS/runtime boundary), RT-11 (cache identity/invalidation), RT-12 (libraries/packages), RT-13/29/30 (translation and backend alternatives), RT-16 (security), RT-18 (versioning), RT-32/33/36 (proof/evidence and foreign assumptions), RT-37/38 (freestanding profiles).

**Research exit.** Publish a reproducible, versioned matrix for every listed pair and applicable mode. Link reports, counterexamples and evidence for source, adapter, artifact and ABI checks. Distinguish native results, conditional evidence, unsupported modes and unresolved cases. Update the taxonomy, dependency map and option matrix and pass the results to the final compatibility audit.

**Support criteria.** Each admitted profile still requires the bounded bidirectional native pilot and applicable checks in [ADR-019](draft/adr/019-bidirectional-native-library-abi.md), verified source and adapter obligations, and audited artifact and ABI correspondence. The research report cannot authorize support or a release.

---

# Stage 7 — Scale, ecosystem, collaboration, and adoption

[Research results](RESEARCH.md#stage-7--scale-ecosystem-collaboration-and-adoption)

**Order:** Start comparisons with fixed fixtures and prior art. Repeat supported cases against the core vertical slice as it becomes available.

**Purpose:** determine whether LLMLang remains practical for large codebases and real teams.

Follow the [autonomous research procedure](#autonomous-research) using pinned project revisions, disposable repositories and isolated clients. [§8.3](#external-evidence-and-approval-dependencies) covers unavailable targets and participants. For each acceptance test below, report the observed outcome, counterexamples and limits. A failed test can rule out a candidate for the tested scope. It cannot satisfy a product requirement.

## 7.1 Performance and scalability

- [x] Derive matched build, edit and migration tasks from [RT-01 workloads](research/language-design/RT-01/RT-01-REFERENCE-WORKLOADS.md) and available project histories. State why each project fits. Compare LLMLang with Rust, Go and C++ under the same behavior checks. Record unsupported comparisons. The [four-language T04 build comparison](research/language-design/RT-01/RT-01-MATCHED-SCALAR-BUILDS.md) covers the scalar provider workload and a controlled rate change. The [shipped syscall length migration](research/language-design/RT-01/RT-01-SHIPPED-LENGTH-MIGRATION.md) replays both archived revisions, the later Toolchain's targeted refusal of the retired builtin, and matched C++, Rust and Go controls through one native process oracle.
  [Study `matched-native-builds`](research/research-management/registry/stage-7.json)
- [x] Extend the [scalability measurements](research/research-management/SCALABILITY-METRICS-2026-11-25.md) to package operations, cold and warm caches and concurrent Toolchain requests. Control the workload and run order. Record hardware, limits, repetitions, peak memory, throughput, latency distributions and uncertainty. Separate generated scale tests from project measurements. The [snapshot benchmark](research/packages-and-ecosystem/RT-12/RT-12-PUBLIC-SNAPSHOT-SCALE.md) supplies the package operation, codec and local scale slice. The [concurrent Toolchain benchmark](research/toolchain-and-collaboration/RT-11/RT-11-CONCURRENT-TOOLCHAIN.md) adds 90 production batches with cold and primed verification at three generated sizes and three client counts.
  [Study `package-and-toolchain-scale`](research/research-management/registry/stage-7.json)
- [x] Compare [allocator candidates](research/runtime-and-systems/RT-25/RT-25-WORKLOAD-FIT-RECHECK-2026-11-24.md) by target and link mode. Check allocation and release across component boundaries before comparing performance. Recommend integration options for the measured workloads and identify results that would change the ranking. [Allocator host and link replay](research/runtime-and-systems/RT-25/RT-25-ALLOCATOR-HOST-LINK-REPLAY.md).
  [Study `allocator-integration`](research/research-management/registry/stage-7.json)

## 7.2 Libraries, packages, templates, and artifact ecosystem

**Estimated research complexity:** **6/10** — identity, indexes, providers, publication, provenance, and operational policy.

<a name="package-indexes-and-dynamic-package-delivery"></a>

### 7.2.1 Package indexes and dynamic package delivery

- [x] Compare distribution manifest schemas, canonical encodings and digest algorithms with independently generated byte and hash vectors. Keep the accepted repository format and exact version pins ([ADR-030](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/030-per-table-package-dumps.md), [ADR-061](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/061-exact-package-dependency-versions.md)) as constraints. [Distribution and rights replay](research/packages-and-ecosystem/RT-12/RT-12-DISTRIBUTION-ENVELOPE-REPLAY.md).
  [Study `distribution-manifest-identity`](research/research-management/registry/stage-7.json)
- [x] Compare conditional dependency rules for distribution packages on targets with shared, missing and conflicting dependencies. Check build bindings and exact package versions against [ADR-036](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/036-canonical-platform-identifiers.md), [ADR-050](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/050-function-target-scopes.md) and [ADR-061](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/061-exact-package-dependency-versions.md). [Distribution and rights replay](research/packages-and-ecosystem/RT-12/RT-12-DISTRIBUTION-ENVELOPE-REPLAY.md).
  [Study `conditional-package-closure`](research/research-management/registry/stage-7.json)
- [x] Prototype a persistent immutable-object store and a public snapshot contract for enumeration, dependency edges and streaming payloads. Benchmark wire formats, codecs, provider protocols and cache indexes on small, medium and large workloads under §7.1. Retain raw results and propose thresholds. Label CI timings exploratory. [Public snapshot benchmark](research/packages-and-ecosystem/RT-12/RT-12-PUBLIC-SNAPSHOT-SCALE.md). The [matched protocol and index benchmark](research/packages-and-ecosystem/RT-12/RT-12-SNAPSHOT-PROTOCOL-INDEX.md) compares three loopback retrieval routes and two exact cache indexes at all three workload sizes, with timings, verified response bytes and allocation measurements.
  [Study `snapshot-delivery-benchmarks`](research/research-management/registry/stage-7.json)
- [x] Use fixture publishers, licensing metadata and retention schedules to compare rights and distribution policies. Report unresolved authority and licensing questions before any real publication. [Distribution and rights replay](research/packages-and-ecosystem/RT-12/RT-12-DISTRIBUTION-ENVELOPE-REPLAY.md).
  [Study `package-rights-and-retention`](research/research-management/registry/stage-7.json)

## 7.3 Parallel development and collaboration

- [x] Assign separate author, reviewer and publisher roles to isolated clients. Replay concurrent changes, conflicts, review, rejection, publication to a local repository and recovery after interruption. Compare final snapshots and recorded actions against the expected history. [Isolated local collaboration replay](research/toolchain-and-collaboration/RT-24/RT-24-ISOLATED-COLLABORATION-REPLAY.md).
  [Study `isolated-collaboration`](research/research-management/registry/stage-7.json)
- [x] Rehearse upstream submission and migration locally. Measure detected conflicts, lost edits and recovery steps. Reserve claims about real team effectiveness for observations of actual participants. [Isolated local collaboration replay](research/toolchain-and-collaboration/RT-24/RT-24-ISOLATED-COLLABORATION-REPLAY.md). The [pinned upstream migration](research/toolchain-and-collaboration/RT-24/RT-24-LOCAL-UPSTREAM-PIN-MIGRATION.md) carries three local edits across an exact upstream change and checks the resulting commit sequence in a fresh clone, including conflict and lost-edit controls.
  [Study `upstream-migration`](research/research-management/registry/stage-7.json)

## 7.4 Security, trust, and reproducibility

**Estimated research complexity:** **5/10** — current threat model and fixture prototype narrow the next experiments, but full operational security remains larger.

- [x] Compare candidate trust roots, evidence issuers, signing and transparency policies using local test identities. Exercise persistent multi-client authorization, concurrent updates, revocation, sandbox isolation and recovery after interruption. Report which approval rules each design enforces and which assumptions require separate operational validation. [Signed publication ledger and composed isolation checks](research/security/RT-16/RT-16-SIGNED-PUBLICATION-LEDGER.md).
  [Study `publication-trust-and-recovery`](research/research-management/registry/stage-7.json)

## 7.5 Developer experience and adoption

Use the [trial protocol](agent-test-tasks/PROTOCOL.md) for live comparisons in §§7.5, 7.8 and 7.9. Pin available authorized model and provider versions, settings, budgets and tasks. An isolated evaluator checks frozen outputs against independent references. Keep private cases outside the participant workspace.

If a live comparison cannot run, exercise its scoring, failure attribution and accounting with reference solutions, seeded defects and synthetic traces. Report the missing observations and exact replay procedure. These checks evaluate the harness only. Withhold estimates of agent performance, cost and relative rankings for the missing trials.

The [paired analysis replay](research/language-design/RT-01/RT-01-PAIRED-ANALYSIS-REPLAY.md) checks frozen slot admission and cluster resampling on synthetic public controls. Live execution remains open. The [paired design sensitivity check](research/language-design/RT-01/RT-01-PAIRED-DESIGN-SENSITIVITY.md) gives exact sign-test limits for four public tasks and seven paired projects under explicitly hypothetical outcomes. The [staged judge archive replay](research/language-design/RT-01/RT-01-STAGED-JUDGE-ARCHIVE.md) checks issued settings, exact report contents, ordered snapshots and the rule inventory before scoring.

- [ ] Run the [agent pilot](agent-test-tasks/README.md) on the first
  independently preflighted tasks. Freeze the reasoning level, baselines,
  tool and instruction revisions, checks and splits.
  Compare semantic and text workflows separately from language differences.
  Record sanitized traces, failure counts, cost per independently accepted
  change and paired uncertainty. Re-test a single tool or instruction
  intervention on held-out variants before recommending it. The [pricing pilot preflight](research/language-design/RT-01/RT-01-PRICING-PILOT-PREFLIGHT.md) and [T04 qualification](research/language-design/RT-01/RT-01-T04-NATIVE-QUALIFICATION.md) supply independent executable controls for the initial four tasks. The [T05–T06 package replay](research/language-design/RT-01/RT-01-T05-T06-PROVIDER-REPLAY.md) checks exact dependencies, compatibility and clean native builds and records the frozen qualified-call limit.
  The [pinned Toolchain agent workflow](research/language-design/RT-01/RT-01-PINNED-TOOLCHAIN-WORKFLOW.md) checks actual structured and text submissions with generic and witness-guided repair on a bounded T01/T02 cohort.
  The [pinned provider workflow trial](research/language-design/RT-01/RT-01-PINNED-PROVIDER-WORKFLOW.md) tests T03 and T04 helper and public quote stages on real ordinary structured and text routes and independently checks held-out native acceptance.
  [Study `agent-workflow-pilot`](research/research-management/registry/stage-7.json)

- [ ] Evaluate contract authors and auditors separately on [existing projects](agent-test-tasks/CONTRACT-ONLY.md).
  Keep implementations frozen. Measure coverage of independently reconstructed and checked rules,
  false alarms, missed defects and accurate identification of faulty bodies. The [contract-only preflight](research/language-design/RT-01/RT-01-CONTRACT-STUDY-HARNESS.md) qualifies all fourteen workspace roles and separately checks the exhaustive pricing author and auditor controls. The [T56–T69 public semantic calibration](research/language-design/RT-01/RT-01-CONTRACT-ONLY-PUBLIC-ORACLES.md) checks all seven frozen pairs with independent executable observations and role-specific clause witnesses. The [public role transport preflight](research/language-design/RT-01/RT-01-CONTRACT-ONLY-ROLE-TRANSPORT.md) checks allowed streams and independently frozen evaluation inputs for T56 and T57. Live author and auditor trials remain open. The [Ledger author and auditor scoring](research/language-design/RT-01/RT-01-LEDGER-ROLE-SCORING.md) checks actual separated role transport and independent SQLite rollback conditions on exact frozen source, with controlled planted findings. Participant coverage remains open.
  The [pinned role trial](research/language-design/RT-01/RT-01-CONTRACT-ROLE-PINNED.md) measures separate live author and auditor dispositions against exact public source controls.
  [Study `contract-author-and-auditor-trials`](research/research-management/registry/stage-7.json)
- [ ] Calibrate the [69 assignments](agent-test-tasks/examples/README.md#workload-map)
  on disjoint development cases. Prepare [10–20 sealed variants per task](agent-test-tasks/VARIANTS.md),
  review starter projects and independently test reference solutions and negative controls. [Ten public T04 variant controls](research/language-design/RT-01/RT-01-T04-VARIANT-CALIBRATION.md) qualify direct helper and checkout coverage. These exposed cases count only as development data. The [all-task public preflight](research/language-design/RT-01/RT-01-PUBLIC-ASSIGNMENT-PREFLIGHT.md) checks 73 released packets, the 69 starter descriptions and seven frozen project pairs. The [T07 native stock-ledger check](research/language-design/RT-01/RT-01-T07-NATIVE-STOCK-LEDGER.md) qualifies the public state fixture across 1,771 reachable states, exercises two seeded faults and records the separate mutation-proof limit. The [T08 bounded order composition](research/language-design/RT-01/RT-01-T08-ORDER-COMPOSITION.md) joins the real pricing and stock providers and checks all next transitions over 5,936 reachable states in a two-product, two-order fixture. The [T09 idempotent composition](research/language-design/RT-01/RT-01-T09-IDEMPOTENT-COMPOSITION.md) checks retries and conflicts over 265 public traces with the exact native domain runner and four seeded journal faults. The [T10 basket composition](research/language-design/RT-01/RT-01-T10-BASKET-COMPOSITION.md) checks 77,700 bounded basket inputs, three negative controls and the distinction between retry equality and aggregate demand. The [T11 expiry composition](research/language-design/RT-01/RT-01-T11-EXPIRY-COMPOSITION.md) checks public singleton-order deadlines, ordered expiration and retries in 666 logical histories using the exact native domain fixture. The [T12 durable expiry fixture](research/language-design/RT-01/RT-01-T12-DURABLE-EXPIRY.md) checks 126 process and transaction cases at the selected T11 prefixes and rejects two storage controls. The [T13 concurrent reservation fixture](research/language-design/RT-01/RT-01-T13-CONCURRENT-RESERVATIONS.md) tests same-tick singleton races, repeat and conflicting keys, durable state and bounded completion across 15 scheduled histories per build. The [T14 policy cutover](research/language-design/RT-01/RT-01-T14-POLICY-CUTOVER.md) checks clean and incremental pricing, exact checkout evidence and recovery at both sides of a single SQLite activation. The [T15 promotion choice](research/language-design/RT-01/RT-01-T15-PROMOTION-CHOICE.md) checks every tagged pricing input, detects equal-amount tag faults and records the production proof boundary. The [T16 partial refund](research/language-design/RT-01/RT-01-T16-PARTIAL-REFUND.md) checks cumulative credit and retry behavior across ordered partitions, exact production proofs and independent controls. The [T17 discount allocation](research/language-design/RT-01/RT-01-T17-DISCOUNT-ALLOCATION.md) checks exact allocation across 67,882 baskets per build and composes the verified refund decision with line-specific retry controls. The [T18 currency settlement](research/language-design/RT-01/RT-01-T18-CURRENCY-SETTLEMENT.md) checks nearest-even conversion, remainder ordering and frozen-rate refund replay with a verified wider target-payment bound. The [T19 expiring points](research/language-design/RT-01/RT-01-T19-EXPIRING-POINTS.md) checks 903 public histories of ordered lot debits, release, consumption and expiry before retry lookup. The [T20 split fulfillment](research/language-design/RT-01/RT-01-T20-SPLIT-FULFILLMENT.md) checks 24,742 reachable states and detects two ownership errors that preserve aggregate stock. The [T21 nested transactions](research/language-design/RT-01/RT-01-T21-NESTED-TRANSACTIONS.md) checks owner and outsider views through real SQLite savepoints over 155,582 observations. The [T22 asynchronous cancellation](research/language-design/RT-01/RT-01-T22-ASYNC-CANCELLATION.md) checks every request subset with real asyncio task cancellation and keeps delivery, publication and lease release observable. The [T23 out-of-order events](research/language-design/RT-01/RT-01-T23-OUT-OF-ORDER-EVENTS.md) checks first-payload identity, stream-local prefixes and exact shared logs over 1,803 public histories. The [T24 distributed reservations](research/language-design/RT-01/RT-01-T24-DISTRIBUTED-RESERVATIONS.md) checks 1,016 persisted coordinator and participant histories, including loss, duplicate delivery and restart after local commits. The [T25 hierarchical quotas](research/language-design/RT-01/RT-01-T25-HIERARCHICAL-QUOTAS.md) compares 28,828 sequential observations and 30 real overlapping admissions against ticket-derived subtree usage. The [T26 transitive rebate migration](research/language-design/RT-01/RT-01-T26-TRANSITIVE-REBATE.md) checks exact references across a two-path dependency graph, including stale and weak proof premises. The [T27 many consumers](research/language-design/RT-01/RT-01-T27-MANY-CONSUMERS.md) checks exact role-sensitive references and exhaustive native outputs for 36 packages. The [T28 historical migration](research/language-design/RT-01/RT-01-T28-HISTORICAL-MIGRATION.md) checks original-policy decomposition, ordered refusal and recovery through 59 real worker exits. The [T29 interacting pricing and expiry rules](research/language-design/RT-01/RT-01-T29-INTERACTING-RULES.md) checks the exact pricing contract and strict tie rule, then composes expiry before replay and immutable historical receipts. The [T30 longitudinal maintenance](research/language-design/RT-01/RT-01-T30-LONGITUDINAL-MAINTENANCE.md) checks the five public cumulative SQLite releases, including three refused candidates and ten frozen-client regressions. The [T31 FIFO mutex](research/language-design/RT-01/RT-01-T31-FIFO-MUTEX.md) matches the complete TLC graph to an independent FIFO oracle and checks separate native guards and fairness controls. The [T32 bounded FIFO channel](research/language-design/RT-01/RT-01-T32-BOUNDED-FIFO.md) checks generated action guards, all 287 states and separate peer races with both writer orders. The [T34 readers–writer lock](research/language-design/RT-01/RT-01-T34-READERS-WRITER.md) compares all 545 states and checks concurrent readers, writer exclusion, FIFO ordering and weakened fairness. The [T35 concurrent bank transfers](research/language-design/RT-01/RT-01-T35-CONCURRENT-TRANSFERS.md) checks all 209,167 states, exact settlement history and finite progress under explicit fairness. The [T36 lease fencing](research/language-design/RT-01/RT-01-T36-LEASE-FENCING.md) checks 13,528 authority states and replays fenced writes and immutable receipts through native guards and durable SQLite. The [T37 two-phase commit cancellation](research/language-design/RT-01/RT-01-T37-TWO-PHASE-COMMIT.md) checks 2,596 finite states and both orders of prepare versus abort with actual durable node stores. The [T38 replicated log](research/language-design/RT-01/RT-01-T38-REPLICATED-LOG.md) checks all 1,213 modeled states and three separate quorum and application boundaries in the durable fixture. The [T39 consensus reconfiguration](research/language-design/RT-01/RT-01-T39-CONSENSUS-RECONFIGURATION.md) checks 107,920 racing-ballot states, joint certificates and a separate persisted learner replay. The [T40 distributed order composition](research/language-design/RT-01/RT-01-T40-DISTRIBUTED-ORDER.md) checks all 2,427 finite states and replays both durable settlement outcomes with journal freeze and a fenced shipment retry. The [T41 checked array sum](research/language-design/RT-01/RT-01-T41-CHECKED-ARRAY-SUM.md) checks first-failure read order in Lean, 7,381 arrays per native optimization and protected-suffix controls at both signed limits. The [T41 organizer-control replay](research/language-design/RT-01/RT-01-T41-ORGANIZER-CONTROLS.md) tests all ten public key rows, including an actual extra read with a correct result. The [T42 organizer-control replay](research/language-design/RT-01/RT-01-T42-ORGANIZER-CONTROLS.md) checks all ten public copy rows, including real restored guard writes and a distinct immediate-return SPG body. The [T43 unsigned binary search](research/language-design/RT-01/RT-01-T43-UNSIGNED-SEARCH.md) checks the unsigned source interpretation and 71,375 native probe observations per optimization against interval and membership oracles. The [T43 organizer-control replay](research/language-design/RT-01/RT-01-T43-ORGANIZER-CONTROLS.md) separately checks both legal tied midpoint results and the ten public controls in native O0 and O3 builds. The [T44 in-place range sort](research/language-design/RT-01/RT-01-T44-UNSIGNED-SORT.md) checks unsigned access bounds, multiplicity and 10,791 subrange cases per optimization with a monitor that catches writes restored by return. The [T44 organizer-control replay](research/language-design/RT-01/RT-01-T44-ORGANIZER-CONTROLS.md) checks all ten public cases and distinguishes final values from allocations, frame violations and multiplicity evidence. The [T45 linked-list reversal](research/language-design/RT-01/RT-01-T45-LIST-REVERSAL.md) checks entry-order progress and exact link changes in Lean and compares both native walks over 3,914 cases per optimization. The [T45 organizer-control replay](research/language-design/RT-01/RT-01-T45-ORGANIZER-CONTROLS.md) checks all ten public rows, including the native new-successor and immediate-return faults. The [T46 AVL insertion and traversal](research/language-design/RT-01/RT-01-T46-AVL-TREE.md) checks structural ordering, balance and both-child traversal in Lean and 21,366 native insertion cases per optimization, including all four rotation choices. The [T46 organizer-control replay](research/language-design/RT-01/RT-01-T46-ORGANIZER-CONTROLS.md) checks the ten named cases, including stale size under equal height and the independent count and decrease controls. The [T47 wide signed allocation](research/language-design/RT-01/RT-01-T47-WIDE-ALLOCATION.md) checks exact wide arithmetic and nearest-even rounding, then compares 1,863 native quota vectors and their reversals per optimization. The [T47 organizer-control replay](research/language-design/RT-01/RT-01-T47-ORGANIZER-CONTROLS.md) checks all ten public rows and independently binds a real changed rounding helper. The [T48 sequential and chunked equivalence](research/language-design/RT-01/RT-01-T48-CHUNK-EQUIVALENCE.md) proves full trace equality for partitioned inputs in Lean and compares 395,950 native account histories per optimization. The [T48 organizer-control replay](research/language-design/RT-01/RT-01-T48-ORGANIZER-CONTROLS.md) checks all ten public rows, including a real shared failure-event omission in both native routes. The [T49 organizer-control replay](research/language-design/RT-01/RT-01-T49-ORGANIZER-CONTROLS.md) checks all ten public rows on the exact relinked LLVM modules and distinguishes equal-value event faults from speculative evaluation. The [T49 checked divide LLVM transformation](research/language-design/RT-01/RT-01-T49-CHECKED-DIVIDE-IR.md) checks a one-call transformation of actual compiler-emitted LLVM IR across 13,500 result, event and divide-count observations. The [T50 organizer-control replay](research/language-design/RT-01/RT-01-T50-ORGANIZER-CONTROLS.md) checks ten public rows on the exact archived ELF, including native restored-store, ABI, shifted-range and self-transition controls and a same-file manifest mismatch. The [T50 linked x86-64 copy](research/language-design/RT-01/RT-01-T50-LINKED-COPY.md) checks the exact O3 ELF entry, 4,224 real ordered memory accesses and the separate modeled copy and ABI correspondence limits. The [T52 organizer-control replay](research/language-design/RT-01/RT-01-T52-ORGANIZER-CONTROLS.md) checks all ten public rows through the native guards and isolates the pending-head witness by removing only P resolution fairness in TLC. The [T52 generation-checked queue](research/language-design/RT-01/RT-01-T52-GENERATION-QUEUE.md) checks 980 states and both consumer races, including stale resolution after slot reuse and pending-head fairness. The [T53 organizer-control replay](research/language-design/RT-01/RT-01-T53-ORGANIZER-CONTROLS.md) checks ten public rows with both native guard builds, competing operation orders and exact TLC spending and fairness controls. The [T53 hierarchical quota transfers](research/language-design/RT-01/RT-01-T53-QUOTA-TRANSFERS.md) checks 156,832 states and actual threaded schedules for competition, settlement and immutable spending origins. The [T54 organizer-control replay](research/language-design/RT-01/RT-01-T54-ORGANIZER-CONTROLS.md) checks ten exact public prefixes across separate durable stores, including a bad committed refund and the named instruction-retry cycle. The [T54 distributed payment](research/language-design/RT-01/RT-01-T54-DISTRIBUTED-PAYMENT.md) checks 960 states, a pending-reply cycle and 13 SQLite process exits per optimization across precommit and postcommit cuts. The [T55 organizer-control replay](research/language-design/RT-01/RT-01-T55-ORGANIZER-CONTROLS.md) checks ten exact public schedules with native guards, both epoch-2 claim winners, and an exact ready-task stutter without A claim fairness. The [T55 scheduler refinement](research/language-design/RT-01/RT-01-T55-SCHEDULER-REFINEMENT.md) checks 3,208 projected states, paired pending-signal continuations and four refinement or progress controls. The [direct case checkpoint](research/language-design/RT-01/RT-01-PUBLIC-CALIBRATION-ROSTER.md#direct-case-checkpoint-for-t41t55) matches 150 public T41–T55 row identities to fifteen separate observed case receipts. The [public calibration roster](research/language-design/RT-01/RT-01-PUBLIC-CALIBRATION-ROSTER.md) reconciles all 69 briefs with 53 primary public reports and 54 linked evidence receipts and matches 40 exact organizer-row results. Sealed variants and independently scored live cases remain open. The [T02 public variant matrix](research/language-design/RT-01/RT-01-T02-VARIANT-CALIBRATION.md) separately checks 800,400 native predecessor and amended calls against the independent interval oracle. The [public T03 starter replay](research/language-design/RT-01/RT-01-T03-DEVELOPMENT-STARTER.md) compares helper-level and public quote coverage across five development axes under both starter conditions. The [T01 native split calibration](research/language-design/RT-01/RT-01-T01-NATIVE-SPLIT-CALIBRATION.md) checks ten public and ten separately held development-disjoint variants and records bounded temporary organizer custody. The [T02 sealed native preflight](research/language-design/RT-01/RT-01-T02-SEALED-NATIVE-PREFLIGHT.md) independently exercises ten temporarily held, development-disjoint cases and catches an ordinary stale public quote binding. The [T03 sealed native preflight](research/language-design/RT-01/RT-01-T03-SEALED-NATIVE-PREFLIGHT.md) checks ten held cases, exact helper bindings and a call-operand refusal while retaining only public commitments. The [T04 sealed native preflight](research/language-design/RT-01/RT-01-T04-SEALED-NATIVE-PREFLIGHT.md) checks ten held cases and exposes helper-only and amount-preserving omissions in independently reviewed aggregates. The [T05 sealed native preflight](research/language-design/RT-01/RT-01-T05-SEALED-NATIVE-PREFLIGHT.md) checks ten held cross-package cases with exact client bindings and separate stale or missing dependency controls.
  The [sealed T06 replay](research/language-design/RT-01/RT-01-T06-SEALED-NATIVE-PREFLIGHT.md) covers ten provider replacements, exact rebinding refusals and two compatible same-identity graphs. Organizer custody and broader assignment review remain open. The [T07 sealed policy preflight](research/language-design/RT-01/RT-01-T07-SEALED-STOCK.md) checks ten exact stock cases over five changed command policies and two initial lifecycle histories, with separate organizer custody and proof gaps. The [T08 sealed order preflight](research/language-design/RT-01/RT-01-T08-SEALED-ORDER.md) executes ten policy variants over actual starter histories and checks independently ordered stock and quote behavior. The [T09 sealed journal preflight](research/language-design/RT-01/RT-01-T09-SEALED-JOURNAL.md) distinguishes ten precommitted key, retry and generation cases against an independent domain and journal model.
  The [T10 sealed basket preflight](research/language-design/RT-01/RT-01-T10-SEALED-BASKET.md) checks ten precommitted change cases and independently observes exact replay, permutation conflicts and stock priority.
  The [T11 sealed expiry preflight](research/language-design/RT-01/RT-01-T11-SEALED-EXPIRY.md) checks ten private policy changes covering exact expiry, order and timing boundary observations.
  The [T12 sealed recovery preflight](research/language-design/RT-01/RT-01-T12-SEALED-RECOVERY.md) checks ten guarded process-fault and recovery variants against the independent lifecycle model.
  The [T13 sealed contention preflight](research/language-design/RT-01/RT-01-T13-SEALED-CONTENTION.md) exercises ten changed policies with actual overlapping SQLite writers.
  The [T14 sealed cutover preflight](research/language-design/RT-01/RT-01-T14-SEALED-CUTOVER.md) checks exact verified pricing pins and independent lifecycle outcomes after clean and interrupted policy activation.
  The [T15 sealed promotion preflight](research/language-design/RT-01/RT-01-T15-SEALED-PROMOTION.md) checks native chooser tags and amounts across ten changed policies, with separate journal and stock controls.
  [Study `sealed-assignment-calibration`](research/research-management/registry/stage-7.json)
- [x] Qualify the [formal agent pilots](agent-test-tasks/FORMAL.md) independently.
  Check T33 scheduler projection and progress, T42 source copy correctness and T51
  joint ledger refinement. Reproduce the stale publication control through the
  actual toolchain. Require replay, nonvacuity, rejection of stale evidence and
  independent correspondence checks before expanding to the other formal tasks. The [reference qualifications](research/language-design/RT-01/RT-01-FORMAL-PILOT-QUALIFICATION.md) compare the full finite T33 graph, replay T42 source-model proofs and check the real T51 stale publication gate. The [T42 typed copy replay](research/language-design/RT-01/RT-01-T42-TYPED-COPY-REPLAY.md) adds a real SPG subject, guarded native execution and a checked pointer-walk abstraction. The [T51 organizer-control replay](research/language-design/RT-01/RT-01-T51-ORGANIZER-CONTROLS.md) checks the ten public cases in live SQLite transactions with the verified native decision, then replay-checks the exact weakened-fairness witness in TLC. The [T51 joint ledger replay](research/language-design/RT-01/RT-01-T51-JOINT-LEDGER.md) matches every finite TLC edge against a SQLite transaction adapter and the exact verified native decision. The [T33 typed native replay](research/language-design/RT-01/RT-01-T33-NATIVE-TRANSITIONS.md) checks every finite transition, invalid and ignored requests, and the separate shipped runtime suite. The [cancellation projection replay](research/language-design/RT-01/RT-01-T33-RUNTIME-CANCELLATION-PROJECTION.md) tests the cleanup acknowledgment and sticky flag across 512 real local-executor histories per optimization. The [T33 threaded-waker replay](research/language-design/RT-01/RT-01-T33-THREADED-WAKE.md) checks duplicate ready signals and obsolete registrations across 72 actual histories per optimization. The [T51 overlapping-writer replay](research/language-design/RT-01/RT-01-T51-OVERLAPPING-WRITERS.md) checks 4,608 concrete database histories and a stale-write negative control. The [T42 operational proof](research/language-design/RT-01/RT-01-T42-OPERATIONAL-COPY.md) checks ordered trace equality for the actual stored copy bodies under a narrow source interpretation. The [movable-scope cleanup replay](research/language-design/RT-01/RT-01-T33-MOVABLE-CLEANUP.md) shows that direct cancellation during a user-managed parked cleanup phase can discard the selected result, separately from cancellation during the synchronous destructor. The [cooperative cleanup pilot](research/language-design/RT-01/RT-01-T33-COOPERATIVE-CLEANUP.md) protects the chosen result in a phase-aware prototype, checks refused late requests, and detects a bypass of the cancellation gate. The [cooperative handoff replay](research/language-design/RT-01/RT-01-T33-COOPERATIVE-HANDOFF.md) retains all 36 projected cleanup outcomes on a distinct physical worker and exposes the difference between a native handoff interval and a T33 logical wait. The [cancellation history audit](research/language-design/RT-01/RT-01-T33-CANCELLATION-HISTORIES.md) checks linearization witnesses for 176 observed request and selection histories and rejects 64 forged witnesses. The [fresh pilot qualification](research/language-design/RT-01/RT-01-FORMAL-PILOT-RECHECK.md) reconciles six actual replays, nonvacuity, stale publication and independent correspondence for the declared reference scopes. All three paths have explicit unsupported cases. General SPG-to-Lean, whole-runtime refinement and live authoring comparisons remain open.
  [Study `formal-pilot-qualification`](research/research-management/registry/stage-7.json)
- [ ] Run the [A–F contract study](agent-test-tasks/CONTRACT-STUDY.md).
  Evaluate authored contracts against business rules, capture the first complete
  implementation before feedback and report detection, escapes, unknowns, repair
  costs, regressions and mutation scores. Replicate the [T04 control](agent-test-tasks/T04-MUTATIONS.md)
  via the real verifier before claiming automated detection. The [native T04 qualification](research/language-design/RT-01/RT-01-T04-NATIVE-QUALIFICATION.md) detects both seeded defects with exact helper contracts and reproduces the native enumeration. The [A–F accounting rehearsal](research/language-design/RT-01/RT-01-CONTRACT-STUDY-HARNESS.md) checks synthetic trial accounting against the pinned native controls. Live contract authoring comparisons remain open. The [T04 ordinary feedback retry](research/language-design/RT-01/RT-01-T04-FEEDBACK-RETRY.md) compares withheld and disclosed reports for two exact seeded faults and checks authorized in-place retries against the entire native oracle domain.
  The [pinned contract feedback trial](research/language-design/RT-01/RT-01-CONTRACT-FEEDBACK-LIVE.md) checks bounded live feedback conditions and independent authored-versus-reference contract mutations.
  [Study `contract-feedback-trials`](research/research-management/registry/stage-7.json)

**Estimated research complexity:** **10/10** — controlled comparisons of correctness, repair effort, cost and performance.

- [x] Replay setup, first edit, diagnostic repair and review from a clean checkout. Count required steps, failed checks and seeded defects exposed by diagnostics. Prepare a study protocol for learning time and review accuracy. Report human outcomes only from documented participant data. [Clean setup and staged rollback replay](research/language-design/RT-01/RT-01-CLEAN-WORKFLOW-AND-ROLLBACK.md).
  [Study `clean-authoring-and-review`](research/research-management/registry/stage-7.json)
- [x] Check that [independent validation](research/security/RT-16/RT-16-INDEPENDENT-VALIDATION-2026-11-25.md) rejects unsupported success claims and evidence for another candidate. Rehearse staged deployment and rollback in an isolated environment. Propose thresholds and list the evidence needed before rollout. [Clean setup and staged rollback replay](research/language-design/RT-01/RT-01-CLEAN-WORKFLOW-AND-ROLLBACK.md).
  [Study `staged-release-rollback`](research/research-management/registry/stage-7.json)

**Research exit criteria for §§7.1–7.5.** Report benchmark results by workload and environment, observed collaboration and recovery outcomes, trust assumptions, and workflow comparisons with their coverage limits. Identify unsupported claims and recommend follow-up checks. Broad distribution still requires the [independently checked compiler and server](plan-trusted-toolchain.md), external evaluation and the separate [adoption decision](plan-adoption.md#a09-authorize-broad-distribution-and-production-support). No live rollout is part of the research.

## 7.6 Toolchain Server and semantic development API (RT-19)

**Estimated research complexity:** **5/10** — bounded API, persistence, synchronization, MCP, and recovery experiments.

Compare candidate API contracts, persistent storage backends, multi-file synchronization algorithms and MCP operations against ADR-015. Report the trade-offs and recommend options for the tested workloads.

**Acceptance tests.** Check round-trip identity, rejection of stale or conflicting mutations, immutability of accepted snapshots and workspace isolation. Exercise crashes, restart, interrupted export and external edits. Test the MCP adapter independently and report authorization and benchmark results.

- [ ] Compare API, storage, synchronization and MCP choices against ADR-015 using isolated workspaces, stale edits, interrupted publication and restart. Run the same authorized edits and failures through the persistent API and an independent MCP client. Compare source, SPG, dependencies, permissions, Git and filesystem state after restart, including competing workspaces and external edits. Benchmark the candidate stores and synchronization strategies on this workload. Report authorization failures, recovery costs and untested authentication and durability conditions before recommending a configuration. [Evidence](research/toolchain-and-collaboration/RT-19/RT-19-TRANSACTION-RECOVERY-PROTOCOL-COMPARISON-2026-11-24.md) The [persistent MCP replay](research/toolchain-and-collaboration/RT-19/RT-19-PERSISTENT-MCP-WORKSPACE-RECOVERY.md) checks eight ordinary process interruptions per run on JSON and SQLite with two independent clients. Coordinated Git/worktree recovery and principal-separated permission checks remain open. The [paired store benchmark](research/toolchain-and-collaboration/RT-19/RT-19-PERSISTENT-STORE-BENCHMARK.md) measures five paired JSON and SQLite histories at both restart cuts. Alternative synchronization implementations and device durability remain open. The [apply receipt recovery replay](research/toolchain-and-collaboration/RT-19/RT-19-APPLY-RECEIPT-RECOVERY.md) measures process interruption before and after storing an ordinary edit in both stores and retries through the other MCP client. The [tracked package Git synchronization comparison](research/toolchain-and-collaboration/RT-19/RT-19-TRACKED-PACKAGE-SYNC-COST.md) measures two local Git strategies and distinguishes recoverable publication receipts after a subsequent branch move. The [tracked-import restart replay](research/toolchain-and-collaboration/RT-19/RT-19-TRACKED-IMPORT-RESTART.md) compares direct HTTP and MCP stdio after a Git checkout switch, with precise immutable SPG and stale revision checks. The [Matched tracked-store restart comparison](research/toolchain-and-collaboration/RT-19/RT-19-TRACKED-STORE-RESTART-COST.md) measures JSON and SQLite on the exact two-front restart workload with local credential rotation and an independent current-only replay. The [Joint durable-store and Git benchmark](research/toolchain-and-collaboration/RT-19/RT-19-TRACKED-JOINT-SYNC.md) compares 64 matched local histories and isolates the recovery advantage of an exact durable receipt after an allowed branch move. This meets c4 for the registered local benchmark. Principal-separated recovery and integrated publication remain open. The [Ordinary workspace permission context](research/toolchain-and-collaboration/RT-19/RT-19-WORKSPACE-PERMISSION-CONTEXT.md) checks actual read-only observation, denied mutations, restart and exact owner receipt recovery across both stores and frontends. The [Authenticated Git receipt recovery](research/toolchain-and-collaboration/RT-19/RT-19-AUTHENTICATED-GIT-RECEIPT.md) checks real stock Git pushes by separate fixture principals and fresh Toolchain import after a lost response and ref advance. Coordinated Toolchain and Git publication remains open.
  The [dirty-view import replay](research/toolchain-and-collaboration/RT-19/RT-19-DIRTY-IMPORT-VIEWS.md) compares committed, staged and physical package generations after abrupt restart, with exact matched client and store observations.
  The [same-version competing workspace replay](research/toolchain-and-collaboration/RT-19/SAME-VERSION-WORKTREE-RECOVERY-01/REPORT.md) compares two real client implementations across saved restarts and external edits under one owner credential at a time, not distinct principals or coordinated Git publication.
  [Study `toolchain-workspace-recovery`](research/research-management/registry/stage-7.json)

---

## 7.7 LLM patch planning, caller migration, hash propagation, and verified commit (RT-20)

**Estimated research complexity:** **6/10** — significant multi-step validation and identity/dependency integration.

Validate action kinds, prerequisites and evidence sufficiency, dynamic dependency completeness and behavioral compatibility. Exercise validation-gated Git commits with the Toolchain Server in a disposable repository.

**Acceptance tests.** Check that the server validates the complete plan before any mutation and records evidence for compatibility at every relevant call site. Independently recompute contract and hash propagation. Exercise old and new behavior and shared-caller version splits. Verify that every planned change is enforced, unplanned changes are rejected and only the exact candidate that passed all mandatory checks can be committed.

- [ ] Test whether the Toolchain Server validates a complete Change Impact Plan before mutation and commits only the exact verified Git tree. Independently recompute contract and hash propagation, including dynamic targets. Require applicable compatibility evidence at each call site and map every output and edge change to executed actions and satisfied prerequisites. Exercise the complete Toolchain Server workflow in a disposable repository. Reject incomplete plans before mutation and block omitted actions, unexpected edits, stale evidence and candidate substitution before committing. [Evidence](research/toolchain-and-collaboration/RT-20/RT-20-CANDIDATE-SEMANTIC-DIFF.md) The [action review publication boundary](research/toolchain-and-collaboration/RT-20/RT-20-CIP-ACTION-REVIEW-AND-PUBLICATION-BOUNDARY.md) verifies defensive refusal before the candidate Git transaction and records the ordinary Toolchain integration gap. The [verified guarded caller split](research/toolchain-and-collaboration/RT-20/RT-20-VERIFIED-GUARDED-CALLER-SPLIT.md) recomputes exact old and new branch edges and observes eight native caller results. Indirect targets and complete production action enforcement remain open. The [projected-state caller replay](research/toolchain-and-collaboration/RT-20/RT-20-PROJECTED-STATE-CALLER-MIGRATION.md) observes a rejected stale enclosing write cap, a newly checked state contract and unresolved call compatibility evidence. The [bound receiver effect migration replay](research/toolchain-and-collaboration/RT-20/RT-20-BOUND-RECEIVER-EFFECT-MIGRATION.md) records an ordinary blocking-provider refusal and recovery through explicit offload with the bound expression preserved. The [Ordinary caller revision commit replay](research/toolchain-and-collaboration/RT-20/RT-20-ORDINARY-CALLER-REVISION-COMMIT.md) checks stale and substituted caller refusal, exact provider obligations and successful separate publication with Git observations. The [On-demand effect migration recovery](research/toolchain-and-collaboration/RT-20/RT-20-ON-DEMAND-EFFECT-RECOVERY.md) repairs the exact failed-rebind workspace, rejects a stale commit, and checks selected and bypassed offloads through cold native builds.
  The [ordinary single-omission matrix](research/toolchain-and-collaboration/RT-20/RT-20-ORDINARY-CALLER-OMISSIONS.md) compares exact typed reference failures and two valid but different entry and public binding selections within the ordinary profile.
  The [branch-local bound migration replay](research/toolchain-and-collaboration/RT-20/RT-20-BRANCH-LOCAL-BOUND-MIGRATION.md) independently recomputes both call contexts and checks the fixed native cases after one exact provider rebind.
  The [exact-selection audit](research/toolchain-and-collaboration/RT-20/EXACT-SELECTION-EVIDENCE-01/REPORT.md) distinguishes ordinary verdicts from complete action and candidate evidence in archived cases and synthetic controls.
  [Study `verified-caller-migration`](research/research-management/registry/stage-7.json)

## 7.8 Knowledge Context and Task Context (RT-14)

**Estimated research complexity:** Knowledge Context **7/10**; Task Context **6/10**; integrated workflow validation **8/10**. Knowledge Context depends on sound identity, dependency, provenance, and access boundaries. Task Context has a narrower object/lifecycle scope but must integrate with Change Sets, patch planning, delegation, and completion gates.

These are two separate research requirements. Do not collapse them into one generic Context object before their responsibilities and invariants are understood.

<a name="knowledge-context--ll-026"></a>

### 7.8.1 Knowledge Context — LL-026

Research a bounded, versioned, provenance-preserving description of the information available to an LLM agent for a task.

- [x] Derive required facts and permitted sources for each task independently of the context generator. Measure precision and recall on pinned snapshots. Include stale, irrelevant and missing facts. [Pinned context replay](research/toolchain-and-collaboration/RT-14/RT-14-PINNED-CONTEXT-REPLAY.md).
  [Study `knowledge-context-coverage`](research/research-management/registry/stage-7.json)

<a name="task-context--ll-027"></a>

### 7.8.2 Task Context — LL-027

Research a typed, versioned object describing the task an agent is expected to perform and the obligations that govern completion.

- [x] Replay task delegation, revisions and cancellation. Check that outdated scopes and incomplete evidence cannot satisfy the current task. [Pinned context replay](research/toolchain-and-collaboration/RT-14/RT-14-PINNED-CONTEXT-REPLAY.md).
  [Study `task-context-lifecycle`](research/research-management/registry/stage-7.json)

<a name="joint-integration-and-exit-criteria"></a>

### 7.8.3 Joint integration and exit criteria

- [x] Compare full, bounded and deliberately incomplete contexts on the same task revisions. Check which constraints each context exposes and whether missing facts trigger recovery. For live trials under §7.5, measure task success, missed constraints, scope violations, token usage, cost and recovery. Attribute review effort to the actual evaluator. The [pinned context replay](research/toolchain-and-collaboration/RT-14/RT-14-PINNED-CONTEXT-REPLAY.md) covers the bounded comparisons and recovery. The [exact tokenization comparison](research/language-design/RT-31/RT-31-CONTEXT-TOKENIZATION.md) checks the rendered input cost separately from required fact coverage.
  The [pinned paired context trial](research/toolchain-and-collaboration/RT-14/RT-14-PINNED-LIVE-CONTEXT.md) measures final acceptance, provenance refusals, recovery, actual tokens and independent automated review effort.
  The [preregistered native follow-up](research/toolchain-and-collaboration/RT-14/RT14-NATIVE-EXACT-LOOKUP-03/REPORT.md) compares four views on eight matched revisions: strict first-to-final acceptance was 6→6 full, 7→7 bounded, 0→4 incomplete and 0→3 stale. The 51 native calls and 51 automated evaluator invocations were separately measured. The [failed development gate](research/toolchain-and-collaboration/RT-14/RT14-NATIVE-CONTEXT-02/REPORT.md) remains separate; neither trial establishes production authority or population-wide gains.
  [Study `context-recovery-trials`](research/research-management/registry/stage-7.json)
- [x] Report schema, syntax and lifecycle alternatives for LL-026 and LL-027, their joint failure cases and the architectural questions that affect the recommendation. [Pinned context replay](research/toolchain-and-collaboration/RT-14/RT-14-PINNED-CONTEXT-REPLAY.md).
  [Study `joint-context-design`](research/research-management/registry/stage-7.json)

## 7.9 AI-oriented syntax experimentation and MCP session observability (RT-31)

[ADR-022 — Syntax dialects with shared semantics](draft/adr/022-syntax-dialects-and-shared-semantics.md) records the accepted frontend and semantic identity model.

**Estimated research complexity:** **9/10** — requires a stable semantic oracle, multiple equivalent syntax frontends, controlled model evaluations, reliable error attribution, and privacy-aware session recording.

- [ ] Compare profiles on matched tasks under §7.5. Change one syntax, instruction or Toolchain variable per comparison. Use the same independent semantic checks across profiles and record unsupported tasks. The [public packet tokenization study](research/language-design/RT-31/RT-31-CONTEXT-TOKENIZATION.md) compares three lossless renderings in two vocabularies across 73 exact public packets. The [production profile study](research/language-design/RT-31/RT-31-PRODUCTION-SCALAR-PROFILES.md) checks exact source round trips, the stored identity difference, generated Boogie and native equivalence. The [Inherited live syntax comparison](research/language-design/RT-31/RT-31-INHERITED-SYNTAX-PROFILES.md) checks the same three edits and unsupported operation across three existing frontends. The [pinned three-profile trial](research/language-design/RT-31/RT-31-PINNED-PROFILE-TRIALS.md) checks matched live choices with actual tokens, error attribution, diagnostic retry and paired family uncertainty.
  **Next test (c2).** Publish the amended protocol and held-out families before repeating the three profiles. Verify semantic outcomes independently and estimate paired uncertainty by task family.
  The [decoder qualification](research/language-design/RT-31/RT-31-DECODER-QUALIFICATION.md) distinguishes valid answer format from incorrect behavior in twelve matched development controls; no held-out ranking follows.
  [Study `syntax-profile-trials`](research/research-management/registry/stage-7.json)
- [x] Test metadata-only and redacted MCP logs with synthetic sessions. Check that failures can be attributed to the model, tools or environment, retaining unknown causes explicitly. Compare capture limits and retention options. [Synthetic capture and retention audit](research/language-design/RT-31/RT-31-ATTRIBUTION-CAPTURE-LIMITS.md).
  [Study `mcp-log-retention`](research/research-management/registry/stage-7.json)

**Research brief:** [RT-31 — AI-Oriented Syntax, Semantic Separation, and Toolchain Optimization](research/language-design/RT-31/RT-31-AI-ORIENTED-SYNTAX-AND-TOOLCHAIN-OPTIMIZATION.md).

**Coordination:** RT-03/05/07/08/09 establish semantic meaning, identity, compiler boundaries, and correctness oracles; RT-14/19/22 establish agent context, MCP/Toolchain and repository session provenance; RT-16 governs privacy and trust; RT-18 governs evolution; RT-24 and RT-30 inform canonical representation and cross-language preservation.

**Research exit criteria.** Compare at least three syntax profiles on a common semantic subset. Record independent equivalence tests, counterexamples, privacy checks, failure attribution and held-out regressions. Report uncertainty for measured model effects and withhold comparative claims where observations are missing. Recommend options for the IR/AST boundary, syntax, logging and evaluation process. Production promotion is a separate decision.

## 7.10 Semantic Function Discovery and Retrieval (RT-35)

**Estimated research complexity:** **8/10** — requires a canonical semantic description, retrieval-quality benchmarks, sound compatibility checks, snapshot-consistent indexes, and safe ambiguity handling.

- [x] Replay [scoped retrieval](research/semantic-representation/RT-35/RT-35-SCOPED-RETRIEVAL-2026-11-25.md) in isolated local tenants. Compare shortlist decisions with exhaustive selection over each authorized snapshot. Include ambiguous, missing and stale candidates and record any isolation failures.
  The supplemental [corpus-local ranking comparison](research/semantic-representation/RT-35/RT-35-CORPUS-LOCAL-RANKING.md) isolates the effect of archived descriptions on SQLite ranking, not binding or authorization.
  [Study `scoped-function-retrieval`](research/research-management/registry/stage-7.json)
- [x] Measure recall, false unique selections, latency and index update costs across catalog sizes and held-out query families. Recommend quality and coverage thresholds with deployment assumptions and unresolved trade-offs. The [local catalog study](research/semantic-representation/RT-35/RT-35-LOCAL-CATALOG-SCALE.md) checks three sizes, two isolated fixtures and five held-out families. Production authorization and performance thresholds remain open.
  [Study `function-catalog-scale`](research/research-management/registry/stage-7.json)

**Research brief:** [RT-35 — Semantic Function Discovery and Retrieval](research/semantic-representation/RT-35/RT-35-SEMANTIC-FUNCTION-DISCOVERY-AND-RETRIEVAL.md).

**Coordination:** RT-03/04 define function meaning and compatibility; RT-05/24 define canonical semantics and immutable identity; RT-06/11 constrain dependency-aware indexing and cache invalidation; RT-07/08 provide soundness and evaluation gates; RT-09/19 define compiler/Toolchain integration; RT-12 defines package/library discovery scope; RT-14/31 inform agent intent and evaluation; RT-16 governs authorization and trust; RT-18 governs versioning; RT-20 constrains exact call binding and caller compatibility.

Evaluate semantic fingerprints and KNN/ANN for discovery. Keep exact function hashes authoritative for calls.

**Research exit criteria.** Deliver a candidate fingerprint definition and benchmark corpus. Compare structured, vector and hybrid baselines. Test compatibility and ambiguity with negative controls. Check resolution to exact hashes in a bounded prototype against a pinned snapshot. Report index lifecycle, isolation and stale-result outcomes.

---

# 4. Cross-cutting prior-art research

For each research cycle, freeze the source editions and record the comparison below alongside LLMLang-specific experiments. Revisit affected entries when a relevant source or assumption changes.

| System / technology | Research focus | Relevant stages |
|---|---|---|
| LLVM | IR, lowering, optimization, backend and ABI boundaries | 2, 5, 6 |
| Rust | Ownership, borrowing, lifetimes, type system, systems runtime | 5, 6, 7 |
| Lean | Formalization, proof checking, trusted kernel, executable semantics | 2 |
| TLAPS | Proof of system properties and compositional reasoning | 2 |
| SMT solvers | Constraint encoding, solver protocols, proof evidence, unknown results | 2, 3 |
| Dafny | Contract/proof syntax, modular verification, Boogie/SMT workflow, compiler boundary, possible syntax/backend transfer | 1, 2, 5; focused cross-cutting study |
| K Framework | Executable formal semantics and language definition | 2 |
| Vellvm | Formal LLVM semantics and compiler correctness | 2, 6 |
| Alive2 | Translation validation for LLVM optimizations | 2, 6 |
| Bazel / Skyframe | Dependency graphs, incremental evaluation, action caching | 3 |
| Salsa | Incremental computation and dependency tracking | 3 |
| Adapton | Demand-driven incremental computation | 3 |
| Nix | Reproducible, content-addressed builds and dependency isolation | 3, 4, 7 |
| Git | Object model, DAG history, merge drivers, mergetool integration | 4 |
| Unison | Content-addressed code identity and semantic naming | 1, 4 |
| POSIX | Standardized interfaces, conformance, implementation-defined behavior | 5 |
| C / C++ ABIs | Interoperability, memory layout, calling conventions, platform boundary | 5, 6 |
| Package and artifact registries | Distribution, trust, provenance, licensing, retention | 7 |

For each system, record the problem it solves, its model, reuse limits, assumptions and the LLMLang experiment needed to validate applicability.

## 4.1 Model-assisted authoring

The [SGLang source review](research/language-design/RT-01/COMPARISON-SGLANG-LLMLANG.md) separates generation from verification. The open question for RT-01, RT-14, RT-19 and RT-31 is which tools help an agent produce independently accepted edits at lower cost. The entries below preserve the scalar controls and exploratory results. The [protocol audit](research/research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md) explains why a later copy of a protocol cannot establish the order of an experiment.

Start with the [scalar workspace](draft/docs/server.md#verify-a-scalar-workspace). Keep `result == 42` fixed. Check a correct body, a malformed reply, a well-formed body returning `41`, and a fresh request against a stale revision. Then use [staged edits](research/language-design/RT-31/RT-31-AUTHORING-CORPUS-AND-PROTOCOL-2026-11-25.md) with held-out variants to test binding, scope and ordered effects. The scalar controls alone cannot measure agent performance.

- [x] [SGLang](https://github.com/sgl-project/sglang) — Compare free generation plus local validation with schema-constrained replies. Separately compare independent requests with DSL branches at equal attempt budgets. Count malformed replies, distinct candidates, stale submissions and verified edits. The [SGLang frontend replay](research/language-design/RT-01/RT-01-SGLANG-FRONTEND-REPLAY.md) measures the pinned DSL routes, shape controls and Toolchain outcomes with scripted responses. The [revision-specific SGLang handoff](research/language-design/RT-01/RT-01-SGLANG-REVISION-HANDOFF.md) checks the exact schema passed by the prepared frontend and distinguishes JSON Schema acceptance from strict revision parsing and freshness at edit application. The [pinned live SGLang comparison](research/language-design/RT-01/RT-01-SGLANG-PINNED-INFERENCE.md) separately varies the actual frontend routes and next-token masks while checking staged replies and route cost.
  The [fresh preregistered factorial](research/language-design/RT-01/SGLANG-LIVE-FACTORIAL-01/REPORT.md) completes the bounded matched criterion on three independent contexts, two slots, four arms and two repeats: each schema arm accepted 6/6 attempts per repeat, each free arm 0/6, with no output difference from branching. The valid continuation including termination fits every tested slot. Retain all 36 historical slots (eight previously lacking a positive-fit control) as a separate future comparison of broader coverage; the new cohort did not reproduce them.
  [Study `sglang-generation-and-branching`](research/research-management/registry/model-assisted-authoring.json)
- [x] [LMQL](https://github.com/eth-sri/lmql) — Constrain intermediate operation choices with a `where` clause versus checking the completed proposal. Count invalid operations prevented and valid alternatives excluded. [Bounded LMQL operation replay](research/language-design/RT-01/RT-01-LMQL-OPERATION-WHERE.md). The [Pinned LMQL roster comparison](research/language-design/RT-01/RT-01-LMQL-PINNED-ROSTER.md) runs actual constrained model choices through the ordinary Toolchain and measures legal exclusions and matched costs.
  The [preregistered LMQL wire replay](research/language-design/RT-01/LMQL-LIVE-WIRE-01/REPORT.md) ties actual native decoding to exact ordinary Toolchain requests and published revisions. Eight edits publish in each repeat; one out-of-roster proposal is withheld. Fixed stale cases leave state unchanged.
  [Study `lmql-operation-constraints`](research/research-management/registry/model-assisted-authoring.json)
- [x] [BAML](https://github.com/BoundaryML/baml) — Generate typed client results for the same edits as a direct JSON client. Compare parsed values with raw replies. Separate call, parsing and verification failures. [Generated client and loopback transport replay](research/language-design/RT-01/RT-01-BAML-SCALAR-REPLAY.md). Compare both clients on identical live replies for held-out staged edits. Track changes to binding, scope and effect order after normalization, independent acceptance and cost including retries. The [staged parser comparison](research/language-design/RT-01/RT-01-BAML-STAGED-PARSER.md) checks binding, scope and ordered effects across 68 fixed public replies through the generated client and a strict JSON reader. The [Live staged BAML comparison](research/language-design/RT-01/RT-01-BAML-INHERITED-LIVE.md) checks six matched live initial replies and three shared retries against the same independent staged oracle.
  The [first BAML development gate](research/language-design/RT-01/BAML-QWEN-STAGED-LIVE-01/REPORT.md) records live parser and independent semantic outcomes without opening a held-out set.
  The [explicit-prompt development gate](research/language-design/RT-01/BAML-QWEN-EXPLICIT-STAGED-LIVE-02/REPORT.md) retains the failed common-positive comparison under naturally emitted fences.
  The [controlled-format held-out replay](research/language-design/RT-01/BAML-QWEN-CONTROLLED-FORMAT-03/REPORT.md) uses the same native reply bytes for both real parsers. Initial differences are fences, not changed binding, scope or effects; both arms accept all eight edits after the actual shared retries.
  [Study `baml-client-parsing`](research/research-management/registry/model-assisted-authoring.json)
- [x] [Guidance](https://github.com/guidance-ai/guidance) — Select an operation first, then generate its dependent fields. Compare with generating the entire operation at once. Measure inconsistent field combinations and extra model calls. [Bounded Guidance Mock comparison](research/language-design/RT-01/RT-01-GUIDANCE-DEPENDENT-EDITS.md). The [inherited live dependent edits](research/language-design/RT-01/RT-01-GUIDANCE-INHERITED-LIVE.md) compare one whole call with a two-call staged route across four accepted held-out cases. The [pinned Guidance inference study](research/language-design/RT-01/RT-01-GUIDANCE-PINNED-DEPENDENT.md) exercises both released constraints with the same actual CPU weights, independent edit checks and cost accounting.
  The [live Guidance qualification](research/language-design/RT-01/GUIDANCE-QWEN-STAGED-01/REPORT.md) compares real whole and staged constrained generation on four development tasks; the shared competence gate did not qualify a held-out run.
  The [registered matched Guidance replay](research/language-design/RT-01/GUIDANCE-QWEN-1P5-STAGED-01/REPORT.md) compares whole and staged generation on eight held-out edits. Both accept the same four; the independent checks reject stale revisions despite well-formed output. Cost is scoped to the complete retry.
  [Study `guidance-dependent-fields`](research/research-management/registry/model-assisted-authoring.json)
- [x] [Outlines](https://github.com/dottxt-ai/outlines) — Derive output constraints from typed models and compare them with a hand-written schema for the same edit subset. Check missing fields, extra fields and enum choices against an independent parser. [Typed and handwritten scalar replay](research/language-design/RT-01/RT-01-OUTLINES-SCALAR-REPLAY.md). The [Outlines staged tokenizer replay](research/language-design/RT-01/RT-01-OUTLINES-STAGED-TOKENIZER.md) compares typed and manual schemas against held-out staged replies with a real tokenizer and an independent parser, binding, scope and ordered-effect oracle. It measures offline work per accepted edit.
  The [initial Outlines development gate](research/language-design/RT-01/OUTLINES-QWEN-LIVE-STAGED-01/REPORT.md) preserves the actual native grammar passes and paired semantic refusals without opening a held-out set.
  The [held-out Outlines comparison](research/language-design/RT-01/OUTLINES-QWEN-LIVE-EDGEID-02/REPORT.md) uses the exact native tokenizer and both real schema routes. Independent parsing, scope, binding and effect checks agree on all eight paired edits; cost remains scoped to the registered cohort.
  [Study `outlines-typed-schemas`](research/research-management/registry/model-assisted-authoring.json)
- [x] [XGrammar](https://github.com/mlc-ai/xgrammar) — Compare grammar acceptance with the reference parser on valid, truncated and mutated replies in a bounded corpus. Record false acceptance and rejection, grammar compilation time and per-token overhead. [Scalar replay](research/language-design/RT-01/RT-01-XGRAMMAR-SCALAR-REPLAY.md). The [Staged XGrammar mask replay](research/language-design/RT-01/RT-01-XGRAMMAR-STAGED-MASK.md) measures full-vocabulary mask and matcher behavior with compact and whitespace-tolerant grammars and separates independent semantic admission and live model cost. The [pinned XGrammar inference comparison](research/language-design/RT-01/RT-01-XGRAMMAR-PINNED-INFERENCE.md) measures actual matched local inference, including zero accepted edits in both arms and separate mask times.
  The [strict development gate](research/language-design/RT-01/XGRAMMAR-QWEN-STAGED-01/REPORT.md) records the framing effect and the failed common-positive gate without retrospectively rescoring it.
  The [prospective normalized staged comparison](research/language-design/RT-01/XGRAMMAR-QWEN-NORMALIZED-01/REPORT.md) measures raw grammar admission and independent semantic acceptance separately across eight held-out pairs. Both arms accept the same two edits after shared normalization, and matcher time is separated from inference.
  [Study `xgrammar-conformance`](research/research-management/registry/model-assisted-authoring.json)
- [x] [DSPy](https://github.com/stanfordnlp/dspy) — Optimize instructions on development tasks only. Compare the frozen result with the original prompt on unseen edits. Report first-pass and repaired success separately, including optimization cost and regressions. The [COPRO harness](research/language-design/RT-01/RT-01-DSPY-INSTRUCTION-REPLAY.md) checks development separation, first-pass and repaired counts, and a per-case regression through the real Toolchain with scripted outputs. The [Inherited live DSPy comparison](research/language-design/RT-01/RT-01-DSPY-INHERITED-LIVE.md) reports a development-only selection whose timing remains unverified and compares paired held-out edits, scope failures and visible cost including optimization. The [Pinned local DSPy instruction comparison](research/language-design/RT-01/RT-01-DSPY-PINNED-LOCAL.md) reports a development-only tie decision without a verifiable pre-evaluation freeze and records paired local failures and total model cost for both held-out families.
  The [prospective freeze replay](research/language-design/RT-01/DSPY-PROSPECTIVE-FREEZE-01/REPORT.md) verifies chronology and budget fit, but both development instructions failed and there was no distinct held-out instruction comparison.
  The [prospective native COPRO comparison](research/language-design/RT-01/DSPY-COPRO-NATIVE-QWEN-01/REPORT.md) freezes a distinct development winner, then finds no held-out first-pass advantage, lower final acceptance after repair, and higher cost per accepted edit on the declared cohort.
  [Study `dspy-instruction-optimization`](research/research-management/registry/model-assisted-authoring.json)
- [ ] [vLLM](https://github.com/vllm-project/vllm) — Replay the same request traces on vLLM and SGLang with cold and warm prefixes. Fix hardware, concurrency, model, tokenizer and decoding settings. Measure time to first token, throughput and cache reuse. Identify shared grammar engines and unsupported configurations. The [matched engine trace protocol](research/language-design/RT-01/RT-01-ENGINE-PREFIX-TRACE.md) verifies transport accounting and records the unavailable live configuration. The [cache-structure replay](research/language-design/RT-01/RT-01-ENGINE-CACHE-STRUCTURES.md) checks the pinned cache routines across 23,814 common-prefix cases and distinguishes pool hits from request-level hits. Live cache telemetry and timing remain open.
  The [CPU serving route preflight](research/language-design/RT-01/RT-01-ENGINE-CPU-ROUTE-PREFLIGHT.md) checks actual x86 features against pinned engine defaults and CPU packaging.
  [Study `vllm-sglang-prefix-reuse`](research/research-management/registry/model-assisted-authoring.json)

Follow [§7.5](#75-developer-experience-and-adoption) for live trials. Pin project revisions, prompts, model settings, Toolchain and verifier inputs. Vary one factor at a time and record shared dependencies. For each study publish the fixtures, raw outcomes, unsupported cases and replay instructions. Report paired uncertainty and total cost per independently accepted edit, including retries and failed attempts. If none pass, report total spend and zero successes. Keep parser conformance, serving speed and semantic success separate.

---

# 6. Research vectors and integrated specification synthesis

The project must not treat an individual research report as producing one mandatory answer. Each research may identify multiple promising development vectors (approaches, design choices, or internally coherent option families), including assumptions, trade-offs, constraints, evidence, and unresolved questions.

## 6.1 Required output of each research

Apply the [completion checklist](#autonomous-research) and include these fields in each [study report](research/templates/REPORT-TEMPLATE.md). Explain any inapplicable field.

- A clearly scoped aspect of LLMLang and the questions investigated.
- Viable alternatives, including the current baseline. Explain when the evidence leaves only one option.
- For each vector: principles, assumptions, benefits, costs, risks, limitations, and evidence.
- Compatibility requirements, constraints, and known incompatibilities with other aspects.
- Upstream dependencies and downstream impact, linked to the dependency map.
- Open questions and confidence/evidence level; distinguish facts from hypotheses and recommendations.

For each new report, update the research taxonomy and affected dependency-map edges before marking the research complete. Include a short decision brief when findings affect architecture. State the question, current ADR scope, alternatives, relevant claim IDs, trade-offs, conditional recommendation and a test or observation that would reverse it. Preserve the existing LL identifier where applicable. If the evidence cannot rank alternatives, explain the tie and propose the smallest test that could resolve it.

## 6.2 Cross-aspect dependency model

Maintain explicit directed relationships:

- **Requires:** one aspect/vector depends on another.
- **Constrains:** a choice narrows viable choices elsewhere.
- **Influences:** a choice changes trade-offs without making other choices impossible.
- **Conflicts with:** two choices cannot coexist under stated assumptions.
- **Enables:** a choice makes another capability or vector practical.

Each edge must record rationale, affected vectors, direction, and confidence. Revisit edges when evidence changes assumptions. Use the map to identify foundational topics, downstream topics, feedback loops, and parallel work.

## 6.3 Research order

Research order is dependency-driven, not simply the order topics were proposed. The current provisional sequence is:

1. Goals, constraints, and semantic foundations.
2. Program representation and identity.
3. Core language semantics, types, effects, ownership, and concurrency.
4. Specification and verification model.
5. AI-native authoring and change model, including separate Knowledge Context and Task Context research (LL-026 and LL-027).
6. Build, incremental computation, and tooling.
7. Version control and collaboration.
8. Runtime, deployment, interoperability, and ecosystem.

This is a dependency hypothesis, not a rigid serial schedule. Independent subtopics may proceed in parallel using explicit provisional assumptions.

## 6.4 Synthesis: from vectors to complete specifications

After relevant research coverage is sufficient:

1. Normalize vectors into a common decision/option model, preserving links to evidence.
2. Identify mutually compatible, conditionally compatible, dependent, and conflicting vectors.
3. Construct the Cartesian product of viable vector sets as the initial candidate specification space.
4. Eliminate or mark combinations violating explicit compatibility constraints; do not silently treat every combination as valid.
5. Preserve traceability from each candidate choice to research, evidence, assumptions, and dependency edges.
6. Compare complete candidate specifications as integrated wholes using shared criteria: coherence, correctness, expressiveness, simplicity, feasibility, performance, incremental behavior, AI-agent usability, interoperability, and evolvability.
7. Use pairwise/local analysis only as diagnostic tools; the primary comparison unit is the complete candidate specification.
8. If exhaustive enumeration is impractical, use documented constraints, equivalence classes, staged enumeration, or representative sampling without losing promising vectors.

## 6.5 Synthesis status

See the [research register](RESEARCH.md#results-reconciled-from-main) for completed synthesis experiments.

| Activity | Status | Exit condition |
|---|---|---|
| Conduct and complete aspect research | **In progress** | Resolve gaps in semantic validation, reference semantics, types, effects, ownership and security. |
| Normalize vectors and validate compatibility | **In progress** | The [normalized 576-bundle comparison](research/research-management/planning-and-synthesis/INTEGRATED-SOURCE-PUBLICATION-CANDIDATES-2026-11-25.md) and the 144-feature audit record interacting constraints. Production correspondence requires wider workstreams. |
| Generate candidate specification space | **In progress** | The bounded enumeration and four parsed-to-publication bundles explicitly admit or withhold relevant choices. Complete language candidates remain open. |
| Compare complete candidate specifications | **In progress** | Compare the same pinned workloads, record independent technical checks and show how unknowns and weights affect the ranking. |
| Report architecture questions and recommendations | **In progress** | The [feature audit](research/research-management/planning-and-synthesis/FEATURE-COMPATIBILITY-AND-FEASIBILITY-AUDIT.md) covers 144 features and records assessed and unresolved interactions. The [parsed profile comparison](research/research-management/planning-and-synthesis/PARSED-PROFILE-PUBLICATION-COMPARISON.md) composes the shared finite source workload and the publication gate. Whole-language ranking remains open. |

- [x] Establish which aspect results apply to an integrated language candidate. For each candidate map the semantics, type, ownership, effect and security requirements to the same workload and assumptions. Identify gaps and withhold claims where evidence applies to a different profile. [Evidence](research/research-management/planning-and-synthesis/PARSED-PROFILE-PUBLICATION-COMPARISON.md) The [two-order actor study](research/research-management/planning-and-synthesis/TWO-ORDER-ACTOR-PUBLICATION.md) checks all 768 narrow schedule pairs and 528 catalog decisions including equal-size substitutions, ownership changes and inactive generations. The [same-workload aspect comparison](research/research-management/planning-and-synthesis/SAME-WORKLOAD-ASPECT-COMPOSITION.md) checks four parsed profiles on 768 inputs and separates matched observations from handler coverage and profile-bound evidence admission. The [candidate aspect map](research/research-management/planning-and-synthesis/CANDIDATE-ASPECT-MAP.md) completes the inventory while withholding all integrated production claims.
  [Study `synthesis-aspect-coverage`](research/research-management/registry/synthesis.json)
- [ ] Normalize candidate vectors and assess interactions beyond the first feature audit. Link each normalized vector to its supporting scope and dependency edges. Recheck material interactions on integrated profiles and document compatible, conflicting and unresolved combinations with their assumptions. [Evidence](research/research-management/planning-and-synthesis/FEATURE-COMPATIBILITY-AND-FEASIBILITY-AUDIT.md) The [typed caller and publication compatibility comparison](research/research-management/planning-and-synthesis/TYPED-CALLER-PUBLICATION-COMPATIBILITY.md) distinguishes structural pin retention from unresolved cross-study admission across the exact finite cohort. The [owned and handled rollback comparison](research/research-management/planning-and-synthesis/OWNED-EFFECT-ROLLBACK-COMPATIBILITY.md) checks identical effects and logical ownership traces across two finite local implementations. The [matched backend vector scope review](research/research-management/planning-and-synthesis/MATCHED-BACKEND-VECTOR-JOINS.md) distinguishes finite output agreement from warm measurement, loader and callback-origin compatibility across 144 exact pairs. The [Descriptor renumber interactions](research/research-management/planning-and-synthesis/DESCRIPTOR-RENUMBER-INTERACTIONS.md) records a cross-target difference for a vacant destination and distinguishes whole traces from matching byte or status projections. The [typed descriptor comparison](research/research-management/planning-and-synthesis/TYPED-DESCRIPTOR-PROVIDER.md) compares exact ordinary LLMLang source ownership and distinct libc alternatives on the same workload.
  [Study `synthesis-vector-compatibility`](research/research-management/registry/synthesis.json)
- [x] Construct complete candidate specifications from compatible vectors. Extend enumeration to the remaining language vectors. Document constraints, sampling or equivalence classes and preserve reasons for excluding each family of combinations. [Evidence](research/research-management/planning-and-synthesis/INTEGRATED-SOURCE-PUBLICATION-CANDIDATES-2026-11-25.md) The [schedule specification enumeration](research/research-management/planning-and-synthesis/SCHEDULE-SPECIFICATION-SPACE.md) compares 66 declared schedule scopes and 4,224 evidence-packet pairs. Other source and execution vectors still require separate integrated fixtures. The [selected archive specification](research/research-management/planning-and-synthesis/ARCHIVE-REUSE-SPECIFICATION.md) enumerates 63 reuse cells from exact ordinary build receipts and distinguishes full artifacts from restricted ABI observations. The [Owned provider specification space](research/research-management/planning-and-synthesis/OWNED-PROVIDER-SPECIFICATION-SPACE.md) classifies 3,360 finite ownership and effect combinations and records uncovered normalized decision families. The [Versioned owned wire specification](research/research-management/planning-and-synthesis/VERSIONED-OWNED-WIRE-SPECIFICATION.md) executes the same typed client across two fixed SONAME provider versions and observes exact discharge, opaque relay and held resources. The [normalized enumeration](research/research-management/planning-and-synthesis/NORMALIZED-SPECIFICATION-SPACE.md) covers all 59 rows across 112 finite axes. Production compatibility and actual composition remain unresolved.
  [Study `synthesis-specification-space`](research/research-management/registry/synthesis.json)
- [x] Determine whether complete candidates can be ranked on common workloads. Pin workloads and weights before scoring. Compare integrated implementations with independent checks and show how missing observations or changed weights affect any ranking. [Evidence](research/research-management/planning-and-synthesis/CANDIDATE-COMPARISON-2026-11-25.md) The [fixed-order route comparison](research/research-management/planning-and-synthesis/FIXED-ORDER-PARSED-ROUTE-COSTS.md) measures three shared-interpreter variants on the same 768 cases and records sensitivity to priorities and missing measurements. The [Matched backend decision comparison](research/research-management/planning-and-synthesis/MATCHED-BACKEND-DECISION-COMPARISON.md) compares short launches and warm observations across six backends with paired weights and separate treatment of missing warm terms. The [End-to-end fixed-order comparison](research/research-management/planning-and-synthesis/END-TO-END-FIXED-ORDER-PUBLICATION.md) joins four parsed routes to actual local publication under preregistered weights. No sole leader persists across both replays.
  The [ordinary stdout delivery comparison](research/research-management/planning-and-synthesis/ORDINARY-STDOUT-DELIVERY-COMPARISON.md) measures exact native and C delivery forms on one published workload, with matched correctness checks and frozen cost weights.
  The [Compiled delivery comparison](research/research-management/planning-and-synthesis/COMPILED-DELIVERIES.md) finds no stable sole leader across four finite resource profiles. The later [typed profile study](research/research-management/planning-and-synthesis/TYPED-PROFILES.md) compares candidate-specific checking, execution and publication. Missing observations still preclude a complete-vector rank.
  [Study `synthesis-candidate-comparison`](research/research-management/registry/synthesis.json)
- [x] Derive whole-language recommendations from integrated evidence. Revisit each affected question after integrated comparison. Publish supported trade-offs, conditions that reverse the recommendation and unresolved ties with the smallest distinguishing test. [Evidence](research/research-management/planning-and-synthesis/ARCHITECTURE-RECOMMENDATIONS.md) The [scoped recommendation reversals](research/research-management/planning-and-synthesis/SCOPED-RECOMMENDATION-REVERSALS.md) updates six exact questions using schedule eligibility, ownership diagnostics and independently recomputed cost break-evens. The [Native evidence recommendation reversals](research/research-management/planning-and-synthesis/NATIVE-BOUNDARY-REVERSALS.md) recomputes scope-changing observations for seven native API, artifact, publication and verification questions. The [typed question review](research/research-management/planning-and-synthesis/QUESTION-REVIEW.md) revisits all 29 questions and withholds a global ranking.
  [Study `synthesis-recommendations`](research/research-management/registry/synthesis.json)

# 7. Cross-stage invariants

These invariants guide every research and implementation stage:

1. **Semantic source of truth:** target languages, generated code, and backend IRs do not redefine LLMLang semantics.
2. **Explicit operation identity:** a call identifies the intended immutable operation semantics; analogue discovery is a separate optimization.
3. **Explicit implementation identity:** a concrete implementation has its own identity, including all semantics-relevant inputs.
4. **Evidence is scoped:** tests and proofs apply only to the exact subjects, assumptions, targets, and tool versions they cover.
5. **Unknown is not proven:** unsupported, incomplete, ambiguous, or unchecked cases fail closed.
6. **Sound incremental reuse:** a result is reused only when all result-determining dependencies are captured and unchanged.
7. **Semantic changes propagate by identity:** hash-relevant changes alter the appropriate identity and invalidate dependent results automatically.
8. **Provenance is not semantics:** authorship, history, and audit data do not alter semantic identity unless explicitly defined as behaviorally relevant.
9. **No silent weakening:** a backend or runtime must report restrictions and unsupported semantics rather than silently dropping guarantees.
10. **Research is not specification:** only reviewed and explicitly accepted decisions enter `draft/`.

---

# 8. Immediate execution order

For the current server, share the versioned semantic, ownership and ABI
work first. Continue with structures and the initial C ABI in parallel
with the native thread and task substrate as dependencies allow. Exercise
the scoped read budget after the basic executor and cancellation, then
expand it at the migration and native-provider gates. Detailed tasks and
acceptance criteria live in the [classes plan](plan-classes.md), [threads
plan](plan-threads.md), and [libc plan](plan-libc.md). The [runtime
section](#52-execution-semantics-and-runtime-architecture) records the
shared dependencies and [RT-26](#521-hierarchical-resource-accounting-and-limits-rt-26)
records the resource-specific work.

The [Research State 2026-11-19](research/research-management/RESEARCH-STATE-2026-11-19.md) consolidates the new corpus, evidence levels, open questions, and synthesis gates recorded in the research continuation work. The [Research Preparation Pack](research/preparation/README.md) contains scoped briefs for the planned work below; those briefs are not research results. The priorities below incorporate the cumulative research content of PR #47. Experiments and prior-art comparisons inform candidate vectors; they do not select semantics or authorize transfer into `draft/`.

1. **Close the shared source-semantics and type/resource gap.** Compare typed calls, owned-resource results, transfer/return, cleanup failure composition and ordering, ordered effects, cancellation, and recursion/fuel across RT-03 profiles and RT-04 type/resource alternatives. Validate real-runtime conformance, migration, schema/ABI policy and semantic identity boundaries. Extend hard-formula coverage and negative-result checking, and require parser/source correspondence, general alias/call/loop analysis and independent review.

   Extend source and runtime correspondence and compare full profiles using static admission, ordered effects, live capabilities, and completion evidence. [COR-13 follow-up](research/language-design/RT-03/RT-03-04-SHARED-SEMANTICS-CORPUS.md#cor-13-follow-up-on-foreign-resource-lifetimes)

2. **Advance identity and dependency completeness in parallel where independent.** Reconcile stable IDs, content-derived values, explicit lineage, and scoped selectors against import, rename/move, duplication, split/merge, recursive groups, call-site edits, and branch conflicts. Bind calls to explicit contract/implementation choices; test negative and fallback dependency reads; retain `UNKNOWN` when completeness or provenance is absent. Do not settle OpHash/ImplHash or canonical SPG fields by implication.
3. **Complete the evidence and backend-preservation gate.** Continue Scenario 34's source-to-query proof from explicit wire-envelope assumptions through the supported encoder and program fragment. For LL-020 / Scenario 96, extend the version-pinned source-to-LLVM corpus from integer overflow and partial operations to memory bounds, provenance, and optimization-sensitive facts. Run a narrow shared workload against reference semantics and a second implementation/backend, comparing results, ordered effects, errors, resources, diagnostics, and rejected constructs. Keep the QF_LIA profile restricted and fail closed.

   **Integrated Rust foundation study (RT-29):** map Rust's language capabilities, compiler/runtime techniques, libraries, package/build ecosystem, and interoperability to LLMLang's capability model. Separate Rust as semantic prior art from Rust as an implementation substrate; classify every capability by layer (language, compiler/Toolchain, runtime/library, external service), record mismatches and non-transferable guarantees, and validate high-impact candidates with pinned reproducible probes. Consume existing Rust scenarios and generated-Rust evidence rather than repeating them. No Rust semantics or component is adopted by this study.
4. **Evaluate agent workflows and prepare reproducible usability studies.** Use RT-01's shared acceptance criteria and CLI corpus with C/Python host references when LLMLang candidates can execute it. Define workload weights before aggregate scoring; measure task success, repair attempts, diagnostics, context/token use, review quality, and scope violations separately from correctness.
5. **Extend security and operational-lifecycle evidence.** Build on RT-16's threat model and policy fixtures with persistent multi-client authorization, concurrent reservation, crash recovery around apply/accept/commit/push/publication, hostile build-worker sandbox cases, and authenticated evidence/provenance. Model the applicable approvals with test identities in isolated fixtures. Report which actions would need authorization in production.
6. **Continue package/cache validation without fixing speculative wire formats.** For RT-11/12/19/23, measure controlled cold/warm and scoped-change cases, implement a public immutable snapshot adapter and canonical dependency extraction against the SPG, and extend manifest/cache-index validation. Keep ZIP, binary index, codec, and provider choices provisional until the contracts and resource bounds are validated.
7. **Refresh the option matrix and synthesis gates from results.** Record evidence class, assumptions, confidence, unknowns, compatibility constraints, and falsifiers for each surviving vector. Compare complete candidates using the [shared criteria](research/research-management/RESEARCH-OPTION-MATRIX-01.md#6-shared-evaluation-criteria). Pin provisional weights before scoring and vary them in a sensitivity analysis. Mark missing measurements unknown and preserve failures.
   **Freestanding feasibility:** start RT-37 profile constraints alongside the shared semantics and backend gates, then run the embedded firmware pilot before RT-38 microkernel experiments; both contribute evidence to the final compatibility audit. [RT-37](research/runtime-and-systems/RT-37/README.md) · [RT-38](research/runtime-and-systems/RT-38/README.md).

   **Native interoperability:** develop the shared target/ABI model and first Linux, macOS and Windows import/export pilots in parallel with Stage 6; report coverage for all 16 hosted OS/CPU pairs and applicable freestanding profiles under [§6.6](#66-cross-platform-native-interoperability-and-bidirectional-ffi-cross-cutting). Use §8.3 for unavailable targets.

8. **[Audit feature compatibility and feasibility](https://github.com/aivibeflow/LLMLang/issues/370).** Pin the current [feature registry](FEATURE-REGISTRY.md), research register, option matrix and dependency map. Run the final audit after the aspect studies and integrated comparisons for that revision reach [completion for their scopes](#autonomous-research).

   - [x] Reconcile the planned work with its reports, technical review, unresolved premises and relevant LL questions. The [plan reconciliation](research/research-management/planning-and-synthesis/PLAN-RECONCILIATION.md) preserves the open technical and external studies. The [feature audit](research/research-management/planning-and-synthesis/FEATURE-COMPATIBILITY-AND-FEASIBILITY-AUDIT.md) evaluates alternatives within their evidence scopes.
     [Study `feature-audit-snapshot`](research/research-management/registry/synthesis.json)
   - Assess every registered feature and every materially relevant feature pair or group for compatibility and feasibility. Distinguish direct contradictions from conditional tensions, dependencies, scope limitations, unresolved evidence, and ordinary implementation difficulty.
   - Use explicit classifications: **Compatible**, **Conditional**, **Conflict**, **Impossible**, **Unresolved**, and **Not Selected**. A **Conflict** or **Impossible** finding must identify the exact assumptions and requirements that cannot jointly be satisfied; complexity, cost, or lack of a current prototype is not by itself proof of impossibility.
   - For each conditional relationship, state the conditions, required architectural mechanisms, and guarantees or scope restrictions. For each conflict, document the evidence, affected feature vectors, possible resolutions, and which guarantees or capabilities each resolution would weaken or remove.
   - Check both pairwise relationships and higher-order interactions; pairwise compatibility alone must not be treated as proof that a complete feature set is coherent. Include determinism/concurrency, verification/completeness, dependency-analysis soundness/completeness, cross-language translation, SPG identity/versioning, merge behavior, ownership/FFI/resource lifetimes, and any additional interactions exposed by the completed research.
   - Produce a traceable compatibility/feasibility matrix covering the full registry, a conflict-and-limitation register, and a concise executive assessment. Every finding must link to the relevant feature IDs, research evidence, assumptions, and dependency-map edges. Explicitly mark unreviewed or insufficiently evidenced relationships rather than silently treating them as compatible.
   - Update the research taxonomy, dependency map, option matrix, and this plan with the audit results and resulting decision questions. The audit must not silently delete or rewrite feature requests; proposed changes require explicit rationale and traceability.

   **Expected output:** `research/research-management/planning-and-synthesis/FEATURE-COMPATIBILITY-AND-FEASIBILITY-AUDIT.md`, with supporting machine-readable matrix if useful. **Exit condition:** every current registry feature has an explicit assessment; all material pairwise and higher-order interactions are classified or explicitly marked unresolved; every claimed conflict/impossibility is evidence-backed; and remaining limitations and decision questions are recorded for synthesis.

9. **[Report recommendations for a future RFC](https://github.com/aivibeflow/LLMLang/issues/371).** After the audit, write `research/research-management/planning-and-synthesis/ARCHITECTURE-RECOMMENDATIONS.md`. A project decision on an RFC is separate from this research output.

   - [x] Summarize the findings by feature and LL question. The [architecture recommendations](research/research-management/planning-and-synthesis/ARCHITECTURE-RECOMMENDATIONS.md) link evidence, counterexamples, conditional alternatives and limits for all 29 numbered questions.
     [Study `architecture-recommendations`](research/research-management/registry/synthesis.json)
   - [x] Cross-check the recommendations against the historical audit and [current verification decisions](research/research-management/planning-and-synthesis/PLAN-RECONCILIATION.md#verification-authority). The unchanged RFC and nine decisions belong to the historical snapshot. The later review covers changes to ADR-018, ADR-037 and ADR-040, the new accepted ADR-082 and ADR-083 and the proposed ADR-084. Keep §9.1 and the ADR-014 deferrals visible in the [register](RESEARCH.md#current-compatibility-evidence).
     [Study `architecture-review`](research/research-management/registry/synthesis.json)

<a name="mvp-implementation-plan"></a>

## 8.1 MVP implementation plan

This section records the standalone scalar CLI milestone. The current toolchain uses [the MCP server](draft/docs/server.md) for scalar editing and verification and the [native Calculator package](draft/examples/0003-calculator/README.md) for execution.

Deliver one reproducible LLMLang CLI application from a clean checkout. Use Calculator as the end-to-end workload, with Hello and Echo as runtime smoke tests. Start on Linux x86-64 with one source dialect, one typed SPG subset, and Rust code generation. Preserve the existing full Contract IR roadmap and accepted architectural requirements as the scope for later milestones. [Reference workloads](research/language-design/RT-01/RT-01-REFERENCE-WORKLOADS.md) · [Calculator MVP source](https://github.com/aivibeflow/LLMLang/blob/138ba12f754967c9fbc6c0adbf29fc8d591836a3/draft/llmlang_mvp/calculator.llmlang) · [ADR-016](draft/adr/016-compiler-bootstrap.md)

<a name="ownership-and-integration-boundary"></a>

### 8.1.1 Ownership and integration boundary

The MVP workstream includes the Contract IR language, its formal semantics, typed grammar and versioned representation, as well as the LLMLang frontend and SPG, the interpreter and native backend, verification and evidence admission, controlled natural-language rendering and review, and CLI and CI integration. Use the typed Contract IR interface as the boundary for parallel implementation.

- [x] Freeze the [versioned scalar Contract IR](https://github.com/aivibeflow/LLMLang/blob/138ba12f754967c9fbc6c0adbf29fc8d591836a3/draft/llmlang_mvp/CONTRACT-IR.md) with typed input and diagnostics, numeric and overflow rules, callable signatures, scoped clauses, outcomes and canonical contract identity.
  [Study `mvp-contract-ir`](research/research-management/registry/archived-mvp.json)
- [x] Integrate the typed interchange with the frontend, SPG, execution and verification and reject unsupported schemas and profiles explicitly. [Contract IR roadmap](#contract-ir-and-controlled-natural-language-rendering)
  [Study `mvp-interchange`](research/research-management/registry/archived-mvp.json)

<a name="implementation-sequence"></a>

### 8.1.2 Implementation sequence

1. **Freeze the executable subset and observations.** Specify the syntax and semantics needed by Calculator, including `Bool`, `I64`, typed functions, locals, branches, explicit errors, signed division, overflow, and evaluation order. Separate the scalar core from CLI parsing and I/O behind a small runtime boundary. Fix the input record and token-separator policy for the selected reference cases.
2. **Implement the frontend and typed SPG.** Parse and type-check candidate source, lower it to canonical SPG, and retain source spans for diagnostics. Resolve a public name in a pinned catalog, record the selected `ImplHash`, and preserve separate required, public and provided Contract references. Reject missing, ambiguous or stale bindings. Demonstrate deterministic reconstruction from the checkout. [ADR-014](draft/adr/014-git-semantic-merge.md) · [ADR-020](draft/adr/020-immutable-objects-and-implhash-calls.md)
3. **Implement the interpreter and native backend.** Execute the same typed SPG in a reference interpreter and in a native artifact generated through the Stage 0 Rust route. Pin the target, compiler and runtime inputs. Compare values, errors and CLI observations with the existing reference workloads. [ADR-016](draft/adr/016-compiler-bootstrap.md)
4. **Integrate verification and prepare review material.** Generate canonical scalar VCs natively and discharge through direct SMT adapters; keep the current Boogie route until migration acceptance. Check body conformance and public-contract refinement separately, and validate counterexamples against source semantics. Use the Contract IR schema to render the supported clauses in controlled natural language and independently reparse and compare the normalized IR. Present text, source references and assumptions at the exact revision. Keep human approval separate from machine evidence and reject stale or insufficient evidence at the binding gate. Cross-check one shared claim family in Lean as specified by ADR-018. [ADR-018](draft/adr/018-formal-verification-backends.md)
5. **Wire the CLI and CI.** Document reproducible commands for checking, reviewing, building and running the application from a clean checkout. Run the same fixture suite through both execution paths on the pinned target. Report byte-exact stdout and stderr, exit status, exact inputs and tool versions. Exercise verification failures in CI as well as successful runs.

<a name="mvp-acceptance"></a>

### 8.1.3 MVP acceptance

The archived [scalar implementation](https://github.com/aivibeflow/LLMLang/blob/138ba12f754967c9fbc6c0adbf29fc8d591836a3/draft/llmlang_mvp/README.md) provided a Rust Stage 0 compiler, reference interpreter, versioned typed Contract IR, controlled rendering, exact-revision signed approval and Boogie + Z3 checks with counterexample replay. The [release record](https://github.com/aivibeflow/LLMLang/blob/138ba12f754967c9fbc6c0adbf29fc8d591836a3/draft/llmlang_mvp/RELEASE.md) reports reproducible checks, the proof and test scopes, and the bounded trace coverage. The full contract-family roadmap remains open.


- [x] A clean checkout produces a native Calculator executable through the documented commands, and the frontend reconstructs the same canonical SPG on repeated runs.
  [Study `mvp-reproducibility`](research/research-management/registry/archived-mvp.json)
- [x] The interpreter and native executable agree with the applicable RT-01 reference cases for Calculator. Hello and Echo pass the documented smoke tests. The conformance report lists every case in scope and the remaining exclusions.
  [Study `mvp-observations`](research/research-management/registry/archived-mvp.json)
- [x] A reviewer can see the full controlled rendering of the MVP contract, with checked round-trip fidelity and exact revision identity.
  [Study `mvp-review`](research/research-management/registry/archived-mvp.json)
- [x] One conforming provider binds successfully. Stronger preconditions and body violations fail separate checks. An old `ImplHash` binding stays unchanged when a replacement is published. Stale approval or a mismatched binding blocks admission.
  [Study `mvp-provider`](research/research-management/registry/archived-mvp.json)
- [x] The [release record](https://github.com/aivibeflow/LLMLang/blob/138ba12f754967c9fbc6c0adbf29fc8d591836a3/draft/llmlang_mvp/RELEASE.md) states the supported profiles and links the reproducible checks.
  [Study `mvp-release`](research/research-management/registry/archived-mvp.json)

Full self-hosting, additional dialects, semantic Git merge, broader native ABI support, and the full contract-family rollout follow this CLI milestone. An agent workflow over MCP can build on the same typed change, validation and review interfaces after the CLI path is reproducible. [ADR-015](draft/adr/015-toolchain-server-semantic-api.md) · [ADR-017](draft/adr/017-mcp-agent-object-format.md)

<a name="linux-syscall-package-implementation-plan"></a>

## 8.2 Linux syscall package implementation plan

The LLMLang `syscalls` package must cover every native Linux x86-64 ABI syscall for a pinned kernel revision. Applications import typed operations with public contracts. The Toolchain binds them to a concrete provider at build time. AArch64, RV64, x32 and the 32-bit compatibility ABI are outside this roadmap.

<a name="syscall-baseline-and-binding"></a>

### 8.2.1 Baseline and binding

The archived Calculator scalar MVP provided a typed SPG, an interpreter, Rust code generation, separate public and implementation contracts, Boogie/Z3 verification, and the `review`, `check`, and `build` commands. Add cross-module imports, I/O types and effects for the package. Keep Calculator as a regression check and use Echo as the first consumer. [Scalar MVP](https://github.com/aivibeflow/LLMLang/blob/138ba12f754967c9fbc6c0adbf29fc8d591836a3/draft/llmlang_mvp/README.md)

The build resolves qualified names through a pinned catalog and records the public interface revision, public and provided contract hashes, target ABI, and exact `ImplHash`. The native adapter owns syscall numbers and the calling convention. Publishing a new provider preserves the old binding. An explicit update requires checking that the evidence still applies. [ADR-020](draft/adr/020-immutable-objects-and-implhash-calls.md) · [RT-10 adapters](research/runtime-and-systems/RT-10/RT-10-LINUX-SYSCALL-ABI-ISOLATION-2026-11-25.md)

The diagram follows the call from import to native execution. The build pins the public revision and the selected implementation.

```mermaid
flowchart LR
    A["LLMLang call"] --> B["Public interface and contract"]
    B --> C["Pinned catalog and binding validation"]
    C --> D["Exact ImplHash in the SPG"]
    D --> E["Native x86-64 adapter"]
    E --> F["Linux syscall"]
```

<a name="syscall-inventory-and-coverage"></a>

### 8.2.2 Inventory and coverage boundary

Select a kernel tag and build a versioned inventory from the `common` and `64` entries in `syscall_64.tbl`. Record each entry's number, name, milestone, implementation status, and kernel version or configuration dependencies. CI checks the inventory against the pinned table. [Linux x86-64 syscall table](https://github.com/torvalds/linux/blob/master/arch/x86/entry/syscalls/syscall_64.tbl)

Full coverage requires a provider for every active syscall and documentation of the selected kernel's behavior for historical and reserved entries. Record the availability conditions for configuration-dependent calls. Track the package's implementation status separately from `ENOSYS` returned by a particular system.

<a name="syscall-development-milestones"></a>

### 8.2.3 Development milestones

| Milestone | Scope and completion criteria |
|---|---|
| **1. Package on top of the MVP** | Expose `read` and `write` through the public interface. Specify one syscall per operation, actual progress, partial results, EOF, errors, and applicable effects. Echo runs through the selected native provider and Calculator passes regression checks. |
| **2. Files and descriptors** | Add `openat`, `close`, positional and vectored I/O, metadata, directories, links, permissions, locking, and descriptor operations. Contracts specify ownership and borrowing. The file-copy example preserves data across partial writes and releases resources on errors. |
| **3. Time, waiting, and IPC** | Cover clocks, timers, pipes, poll/epoll, eventfd, signalfd, queues, and the remaining calls in this group. Test timeouts, interruptions, and preservation of partial progress. |
| **4. Processes, signals, and memory** | Cover process creation, execution, and waiting, signals, attributes and limits, memory mapping, page protection, and synchronization. Test resource inheritance and calls that do not return on success. |
| **5. Sockets and network I/O** | Cover socket creation, connecting, accepting connections, message transfer, addresses, and socket options. Contracts describe socket states and input and output structures. |
| **6. Command interfaces and complex structures** | Complete `ioctl`, `fcntl`, `prctl`, `bpf`, `perf_event_open`, the `io_uring` family, and the remaining calls in this group. Document types, constraints, and coverage for supported commands and structure variants. |
| **7. System and uncommon calls** | Implement calls for namespaces, mounts, quotas, keys, security policies, modules, auditing, and administration. Test privileged operations and system state changes in disposable VMs. |
| **8. Coverage closure** | Reconcile every entry with the selected kernel revision's table and publish coverage by syscall, command, and configuration. CI reports new and changed entries when the kernel tag advances. |

<a name="syscall-end-to-end-examples"></a>

### 8.2.4 End-to-end examples for milestones 1–5

All five examples import the package's public interface and run as end-to-end checks on Linux x86-64.

1. **Echo** through `read` and `write`. Echo writes exactly the number of bytes read.
2. **File copy** through `openat`, `read`, `write`, and `close`. Handle partial writes and close both descriptors on success or error.
3. **Wait for data in a pipe** through `pipe2` and `poll`. Show a timeout on an empty pipe and readiness to read after a write.
4. **Launch a child process** through `fork`, `execve`, and `wait4`. Run a short command and return its exit status.
5. **TCP Echo on `127.0.0.1`** through `socket`, `bind`, `listen`, `connect`, and `accept`. Establish a local connection, exchange bytes, and close the sockets.

Contract documentation and internal test scenarios are sufficient for milestones 6–8.

<a name="syscall-acceptance-criteria"></a>

### 8.2.5 Syscall acceptance criteria

- **Public contract.** Specify argument and result types, admissible states, errors, and effects. Document what the kernel reads or changes in buffers and structures, and who releases each resource.
- **Native provider.** Bind the provider to the exact interface revision. Check conformance to its provided contract and refinement of the public contract separately. Record kernel and ABI assumptions, and distinguish verified properties from experimental results in `review`.
- **Contract tests.** Cover argument passing, result decoding, applicable success and error outcomes, partial progress, interruption, and state changes. The build rejects missing, ambiguous, or stale bindings.
- **Command coverage.** Track syscall and command coverage separately for `ioctl` and similar interfaces. Each supported command has a contract. Pin driver commands to the exact userspace API (UAPI) and version.

<a name="syscall-first-task"></a>

### 8.2.6 First task

The first end-to-end example uses the pinned Linux v6.12 catalog. Echo imports the public `read` and `write` contracts, and CI runs the compiled example on native Linux x86-64. The same workflow runs the other four examples. [Draft package and checks](draft/examples/README.md#linux-syscall-program-packages) · [CI](.github/workflows/llmlang-linux-syscalls.yml)

The archived provider completed all eight milestones. The strict catalog check accepts all 358 active native x86-64 syscalls and records kernel behavior for 17 historical entries. The public contracts and command inventory define the supported inputs and states. Bindings pin the exact `ImplHash`, and `review` reports public contract refinement and the scope of provider evidence. [Implementation results](RESEARCH.md#52-execution-semantics-and-runtime-architecture) · [Catalog and release check](https://github.com/aivibeflow/LLMLang/blob/744aaf3f98e357a5375b55a67a538d7295d3608c/packages/linux.syscalls/catalog/README.md)

<a name="external-evidence-and-approval-dependencies"></a>

## 8.3 External evidence and approval dependencies

Use the best available evidence in each row. When a stronger check is feasible, run it. Otherwise document what was tried, carry out the bounded investigation and record what the missing input could change. This lets the agent finish the report while leaving the broader claim open. Treat approval as a subject of study or a separate project action. Do not recruit people, grant authority or initiate a deployment to finish research.

| Input or question | Work the agent can complete | Limit to record |
| --- | --- | --- |
| [§0.2 quality review](https://github.com/aivibeflow/LLMLang/issues/285) | Assess the [24 documents](research/quality-audit/2026-11-23-root-census-observations.json) and the separate [eight claims](research/quality-audit/2026-11-23-independent-review-handoff.md) against their pinned sources. Keep separate findings for each set, including disagreements and failures. | Identify the reviewer or automated check and its independence. Preserve original review records. |
| Review method and architecture | Apply the [quality protocol](research/research-management/QUALITY-REVIEW-PROTOCOL.md) as a pilot, compare its judgments with concrete counterexamples, and report recommended changes. Link questions to [§9.1](#open-design-questions). | Adoption of a method or design stays outside the study. |
| [Toolchain storage and recovery](https://github.com/aivibeflow/LLMLang/issues/337) | Compare candidate stores against [ADR-015](draft/adr/015-toolchain-server-semantic-api.md) with isolated clients. Interrupt publication and replay recovery. Compare source, SPG, dependencies, permissions, Git and filesystem state. | List untested deployment, durability and authentication conditions. |
| Original records and Scenario 16 | Search recorded Git history, [eight provenance gaps](research/research-management/RT-00/RT-00-QUALITY-RULES-PROVENANCE-RECHECK-2026-11-23.md), [scenario crosswalk](research/research-management/RT-00/RT-00-A-SCENARIO-CROSSWALK-RECONCILIATION-2026-11-23.md) and [history recheck](research/research-management/RT-00/RT-00-B-12-TEXT-OVERLAP-2026-11-24.md#scenario-16-boundary). List searched revisions, sources found and new replay identities. | Report unrecovered facts as unknown. Leave numbering intact and avoid inferring author intent. |
| External references and contracts | Check the MCP `#meta` fragment against available sources. Compare pinned contracts and vary missing premises in [RT-36](research/formal-verification/RT-36/RT-36-FORMAL-VERIFICATION-ASSUMPTIONS-AND-TRUST.md) and [CF-008](research/formal-verification/CONTRACT-FORMALIZATION-CORPUS/cases/CF-008-linux-pipe-transfer.md). | Identify unverified hosted rendering and conditional foreign behavior. |
| Logos and solver trust | Inventory native computation axioms and upstream rule builds. Compare restricted proofs and independently checked certificates against trusted verdicts. Exercise formula families, resource limits, failure, cancellation, concurrency and worker lifetime across available adapters. | Identify unproved source correspondence, unavailable platforms, unsupported certificates and any trust each option requires. Leave production trust policy open. |
| [Requirements](https://github.com/aivibeflow/LLMLang/issues/287) and [developer studies](https://github.com/aivibeflow/LLMLang/issues/336) | Validate [review packets and scoring](research/language-design/RT-02/RT-02-CONTROLLED-REVIEW-PROTOCOL-2026-11-25.md) against seeded defects and independent expected outcomes. Run separate agent trials where available. Analyze existing observations only within their recorded scope. | Record participant counts and unmeasured human outcomes. Agent trials and synthetic responses cannot estimate human performance. |
| Source-blind reconstruction and [model comparisons](https://github.com/aivibeflow/LLMLang/issues/342) | Pin the model, settings, task, budget and toolchain. Isolate the typed model from the original prompt and use the source only for evaluation. If isolation or live access is unavailable, exercise the runner and scorer with deterministic cases and leakage controls. | Identify excluded models and contaminated trials. Report harness checks separately from live results. |
| [Build](https://github.com/aivibeflow/LLMLang/issues/318), [scale](https://github.com/aivibeflow/LLMLang/issues/332) and [delivery](https://github.com/aivibeflow/LLMLang/issues/333) | Pin actual project edits and generated workloads. Measure cold and warm runs with recorded hardware and noise. Vary workload size and mix, and publish the commands for missing targets. | Restrict timing and speedup claims to measured environments and loads. |
| [Firmware](https://github.com/aivibeflow/LLMLang/issues/440) and [kernels](https://github.com/aivibeflow/LLMLang/issues/441) | Compare pinned model, emulator and available device traces. Check register assumptions and [DMA leases](research/runtime-and-systems/RT-37/RT-37-DMA-LEASE-OWNERSHIP-2026-11-24.md), including descriptor identity, drain, visibility and address ranges. Map [seL4 findings](research/runtime-and-systems/RT-38/RT-38-SEL4-REFINED-LOOKUP-2026-11-24.md) to explicit LLMLang obligations. | Physical timing, device behavior and native isolation require independent target evidence. |
| Native performance counters | Record event availability and scheduler scope. Where events are unavailable, compare instrumented operation counts against a cost model and retain the counter replay recipe. | No inferred cycle or instruction measurements from elapsed time or abstract costs. |
| Git and filesystem profiles | Test available native filesystems. Replay case and Unicode normalization conflicts through explicit path models, with OS, Git and filesystem details for native checks. | Report model coverage separately from native checkout conformance. |

<a name="github-issue-index"></a>

## 8.4 GitHub issue index

Use these issue numbers for navigation. The [research completion criteria](#autonomous-research) govern the technical work, including where an issue also describes approvals or delivery. Follow the technical dependencies in this plan. Where older issue prerequisites require human participation, product delivery or a project decision, apply §8 instead, including for #370 and #371. Complexity estimates and detailed checklists are maintained in the issue bodies. Research 18 has one canonical active issue (#318); the duplicate #301 is closed.

| Research order | Work package | GitHub issue |
|---:|---|---:|
| 01 | Reconcile the research corpus | [#284](https://github.com/aivibeflow/LLMLang/issues/284) |
| 02 | Research quality and decision rules | [#285](https://github.com/aivibeflow/LLMLang/issues/285) |
| 03 | Research taxonomy and cross-aspect dependency map | [#286](https://github.com/aivibeflow/LLMLang/issues/286) |
| 04 | Intent, requirements, and human-validated formalization (RT-02) | [#287](https://github.com/aivibeflow/LLMLang/issues/287) |
| 05 | Semantic Program Graph and program representation | [#288](https://github.com/aivibeflow/LLMLang/issues/288) |
| 06 | Semantic identity, hashes, and canonical encoding | [#289](https://github.com/aivibeflow/LLMLang/issues/289) |
| 07 | Contracts and compatible implementations | [#290](https://github.com/aivibeflow/LLMLang/issues/290) |
| 08 | Core language semantics (RT-03) | [#291](https://github.com/aivibeflow/LLMLang/issues/291) |
| 09 | Type, effect, ownership, and capability alternatives (RT-04) | [#292](https://github.com/aivibeflow/LLMLang/issues/292) |
| 10 | Formal semantics of the language | [#293](https://github.com/aivibeflow/LLMLang/issues/293) |
| 11 | Proof architecture and proof boundary | [#294](https://github.com/aivibeflow/LLMLang/issues/294) |
| 12 | Lean, Logos, SMT, and solver integration | [#295](https://github.com/aivibeflow/LLMLang/issues/295) |
| 13 | Verified SPG-to-Lean pipeline (RT-32) | [#296](https://github.com/aivibeflow/LLMLang/issues/296) |
| 14 | Correctness of optimization and translation | [#297](https://github.com/aivibeflow/LLMLang/issues/297) |
| 15 | Semantic dependency model | [#298](https://github.com/aivibeflow/LLMLang/issues/298) |
| 16 | Incremental analysis and invalidation | [#299](https://github.com/aivibeflow/LLMLang/issues/299) |
| 17 | Semantic build and cache graph | [#300](https://github.com/aivibeflow/LLMLang/issues/300) |
| 18 | Quantify compilation speedup | [#318](https://github.com/aivibeflow/LLMLang/issues/318) |
| 19 | Semantic object storage | [#319](https://github.com/aivibeflow/LLMLang/issues/319) |
| 20 | Git representation and repository model | [#320](https://github.com/aivibeflow/LLMLang/issues/320) |
| 21 | Semantic diff, merge, and conflict resolution | [#321](https://github.com/aivibeflow/LLMLang/issues/321) |
| 22 | Git integration workflow | [#322](https://github.com/aivibeflow/LLMLang/issues/322) |
| 23 | End-to-end semantic merge and synchronized commit lifecycle | [#323](https://github.com/aivibeflow/LLMLang/issues/323) |
| 24 | Type system and data model | [#324](https://github.com/aivibeflow/LLMLang/issues/324) |
| 25 | Execution semantics and runtime architecture | [#325](https://github.com/aivibeflow/LLMLang/issues/325) |
| 26 | POSIX architecture and conformance | [#326](https://github.com/aivibeflow/LLMLang/issues/326) |
| 27 | Translation architecture | [#327](https://github.com/aivibeflow/LLMLang/issues/327) |
| 28 | Required bidirectional translation study (RT-30) | [#328](https://github.com/aivibeflow/LLMLang/issues/328) |
| 29 | Backend selection and cross-backend validation | [#329](https://github.com/aivibeflow/LLMLang/issues/329) |
| 30 | LLVM backend | [#330](https://github.com/aivibeflow/LLMLang/issues/330) |
| 31 | Implementation discovery, selection, and optimization | [#331](https://github.com/aivibeflow/LLMLang/issues/331) |
| 32 | Performance and scalability | [#332](https://github.com/aivibeflow/LLMLang/issues/332) |
| 33 | Package indexes and dynamic package delivery | [#333](https://github.com/aivibeflow/LLMLang/issues/333) |
| 34 | Parallel development and collaboration | [#334](https://github.com/aivibeflow/LLMLang/issues/334) |
| 35 | Security, trust, and reproducibility | [#335](https://github.com/aivibeflow/LLMLang/issues/335) |
| 36 | Developer experience and adoption | [#336](https://github.com/aivibeflow/LLMLang/issues/336) |
| 37 | Toolchain Server and semantic development API (RT-19) | [#337](https://github.com/aivibeflow/LLMLang/issues/337) |
| 38 | LLM patch planning, caller migration, hash propagation, and verified commit (RT-20) | [#338](https://github.com/aivibeflow/LLMLang/issues/338) |
| 39 | Knowledge Context (LL-026) | [#339](https://github.com/aivibeflow/LLMLang/issues/339) |
| 40 | Task Context (LL-027) | [#340](https://github.com/aivibeflow/LLMLang/issues/340) |
| 41 | Joint integration and exit criteria | [#341](https://github.com/aivibeflow/LLMLang/issues/341) |
| 42 | AI-oriented syntax experimentation and MCP session observability (RT-31) | [#342](https://github.com/aivibeflow/LLMLang/issues/342) |
| 43 | Final feature compatibility and feasibility audit | [#370](https://github.com/aivibeflow/LLMLang/issues/370) |
| 44 | Report research recommendations for a future RFC after the audit | [#371](https://github.com/aivibeflow/LLMLang/issues/371) |

The package work has separate implementation details in Stage 7.2 and the semantic storage work in Stage 4. Do not skip a gate because a document or prototype exists: each artifact is evidence for only the claims and inputs it actually covers, not proof that its design is correct or complete.

---

**Additional tracked research directions:** [RT-37 / #440](https://github.com/aivibeflow/LLMLang/issues/440) (Stage 5.4) and [RT-38 / #441](https://github.com/aivibeflow/LLMLang/issues/441) (Stage 6.5); order is determined by the dependency gates above.

# 9. Maintenance
- Update this plan when scope, sequencing, dependencies or acceptance gates change. Publish results in [RESEARCH.md](RESEARCH.md). Retain the stable checklist row, its report links and its registry ID. Keep unfulfilled criteria and the next test open until the evidence covers them.
- Keep stable item names and links where possible so other documents can refer to them.
- Add new work to the appropriate stage rather than appending an unprioritized backlog.
- Record cross-stage dependencies explicitly.
- When a separate project decision resolves a design question, move its decision record to [RESEARCH.md](RESEARCH.md#accepted-decisions) and link the authoritative project document.
- Keep implementation bugs and short-lived tasks in the appropriate issue/task tracker; this document is the ordered research and development programme.
- Review this plan whenever the research corpus or architecture changes materially.

<a name="open-design-questions"></a>

## 9.1 Open design questions

Keep the LL identifier, tracking issue, status and priority with each question. The priorities below apply to design choices. The stage sequence and exit criteria above govern research execution.

The status on an LL item describes the design question. For each research result, attach the report and scope to the corresponding LL item or its entry in [RESEARCH.md](RESEARCH.md). Leave the question open after a recommendation. Treat requests to choose, define or approve a design below as questions to investigate. A separate project decision can later resolve them.

<a name="stage-02-review-follow-up"></a>

### 9.1.1 Stage 0.2 review follow-up

Produce separate technical audits for the [24-document review queue](research/quality-audit/2026-11-23-root-census-observations.json) and the [eight-claim review](research/quality-audit/2026-11-23-independent-review-handoff.md). Use each audit's pinned revision and check substantive claims even in documents without structural warnings. For each item, record its evidence class, Q1–Q5 findings, independent checks and unresolved disagreements. Preserve the historical review forms.

Use the §0.1 provenance findings to distinguish each of the eight original runs from later reruns. Mark missing source and host details as unverified. Report whether to recommend the proposed protocol and what evidence would change that recommendation. Protocol adoption and human review remain outside this research task. Link the audits and recommendation from [§0.2](#02-establish-research-quality-and-decision-rules) and reference [#285](https://github.com/aivibeflow/LLMLang/issues/285).

<a name="operation-identity-and-calls"></a>

### 9.1.2 Operation identity and calls

<a name="ll-001--define-the-canonical-ophash-envelope"></a>

#### 9.1.2.1 LL-001 — Define the canonical OpHash envelope

- **GitHub issue:** [#344](https://github.com/aivibeflow/LLMLang/issues/344)

- **Status:** Open
- **Priority:** P0
- **Question:** What exact canonical semantic data is committed by an Operation Hash (OpHash)?
- **Context:** We have agreed on the principle that a call explicitly names an immutable semantic operation version. OpHash must identify the exact operation semantics, not merely a logical function name or a replaceable implementation.
- **Options to investigate:**
  - Hash the canonical interface and contract together.
  - Include selected semantic context (for example, effects, capability requirements, ABI/calling convention, or target constraints) only when it changes the operation's meaning.
  - Define a dedicated Operation Definition artifact that references these components by typed hashes.
- **Recommendation:** Prefer a dedicated, typed operation-definition envelope with explicit references to interface and contract artifacts, plus only those additional fields that affect call semantics. Avoid duplicating their full content in multiple places.
- **Related:** [Global Semantic Artifact Store](research/packages-and-ecosystem/RT-12/GLOBAL-SEMANTIC-ARTIFACT-STORE.md), section 3.6.

<a name="ll-002--define-operation-stable-id-lifecycle"></a>

#### 9.1.2.2 LL-002 — Define Operation Stable ID lifecycle

- **GitHub issue:** [#345](https://github.com/aivibeflow/LLMLang/issues/345)

- **Status:** Open
- **Priority:** P1
- **Question:** How is an Operation Stable ID created, preserved, split, merged, deprecated, or replaced as an operation evolves?
- **Context:** Stable ID identifies the logical lineage; OpHash identifies one immutable semantic version and is the call target. These roles must not collapse into one identifier.
- **Options to investigate:** Explicit author-assigned IDs; tool-generated IDs with explicit lineage operations; rules for split/merge and unrelated operations with equivalent contracts.
- **Recommendation:** Keep lineage changes explicit and auditable; never infer identity solely from names or contract similarity.
- **Related:** [Global Semantic Artifact Store](research/packages-and-ecosystem/RT-12/GLOBAL-SEMANTIC-ARTIFACT-STORE.md), section 3.6.

<a name="ll-003--specify-contract-based-analogue-discovery-and-substitution"></a>

#### 9.1.2.3 LL-003 — Specify contract-based analogue discovery and substitution

- **GitHub issue:** [#346](https://github.com/aivibeflow/LLMLang/issues/346)

- **Status:** Open
- **Priority:** P1
- **Question:** How does tooling discover operations with equivalent or compatible contracts, and what evidence is required before an implementation can serve a call addressed by a particular OpHash?
- **Context:** Analogue discovery is an optimization/reuse mechanism, not call identity resolution. A candidate must not silently change the meaning of a call.
- **Options to investigate:** Exact contract-hash match; structural contract comparison; proof of refinement/equivalence; explicit verified adapters for non-identical contracts.
- **Recommendation:** Separate candidate discovery from acceptance. Require evidence against the exact OpHash and target constraints; otherwise do not substitute transparently.
- **Related:** [Global Semantic Artifact Store](research/packages-and-ecosystem/RT-12/GLOBAL-SEMANTIC-ARTIFACT-STORE.md), sections 3.6 and 9.

---

<a name="public-interfaces--cross-cutting-extension-of-ll-001-ll-002-ll-003-and-ll-008"></a>

#### 9.1.2.4 Public interfaces — cross-cutting extension of LL-001, LL-002, LL-003 and LL-008

- **Status:** Core binding and refinement rules accepted; generic identity, namespace and review remain open.
- **Decision record:** [ADR-020](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/020-immutable-objects-and-implhash-calls.md) adopts pinned binding and separate body/refinement checks. [ADR-069](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/069-package-verification-run-history.md) scopes verification-run evidence.
- **Priority:** P0 for identity and verification foundations.
- **Question:** How do stable qualified names resolve to exact public operation revisions, how are providers selected, and how do independent body and refinement obligations establish conformance?
- **Open:** namespace/alias/lineage rules, operation groups, exact catalog and binding identities, variance, state abstraction, progress/resources, unknown evidence, publication authority, caller-specific stronger contracts, compatible revision migration, separate ABI/source compatibility.
- **Recommendation:** retain exact OpHash/ImplHash invocation modes and single provider-owned Contract references. Do not introduce a redundant identity or mandatory dynamic lookup.
- **Related:** [public interface proposal](research/semantic-representation/RT-05/PUBLIC-INTERFACES-AND-CONTRACT-REFINEMENT.md), [Plan §1.3.1](PLAN.md#131-public-interfaces-and-verified-provider-binding-rt-0520-proposed).

---

<a name="semantic-identity-and-artifact-store"></a>

### 9.1.3 Semantic identity and artifact store

<a name="ll-004--choose-canonical-encoding-and-hash-algorithm-policy"></a>

#### 9.1.3.1 LL-004 — Choose canonical encoding and hash algorithm policy

- **GitHub issue:** [#347](https://github.com/aivibeflow/LLMLang/issues/347)

- **Status:** Repository dump profile and release-only package migration scope decided. Cross-profile canonical encoding and digest migration mechanisms remain open.
- **Decision record:** [ADR-024](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/024-package-directory-and-protobuf-dumps.md), [ADR-030](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/030-per-table-package-dumps.md) apply only to repository packages.
- **Priority:** P0
- **Question:** What canonical serialization, domain separation, digest format, and hash-algorithm migration policy should LLMLang use?
- **Context:** Stable content identities are foundational to SPG nodes, dependencies, reproducible builds, and OpHash.
- **Options to investigate:** Canonical typed binary encoding versus canonical structured text; algorithm-tagged digests; explicit migration/dual-hash strategy.
- **Recommendation:** Specify typed canonical encoding and domain separation before standardizing any digest spelling. Keep algorithm identity explicit in the digest representation.
- **Related:** [Global Semantic Artifact Store](research/packages-and-ecosystem/RT-12/GLOBAL-SEMANTIC-ARTIFACT-STORE.md), sections 4–5.

<a name="ll-005--define-hash-relevant-dependency-edges-and-cycles"></a>

#### 9.1.3.2 LL-005 — Define hash-relevant dependency edges and cycles

- **GitHub issue:** [#348](https://github.com/aivibeflow/LLMLang/issues/348)

- **Status:** Open
- **Priority:** P0
- **Question:** Which SPG relationships affect an artifact's content identity, and how are semantic cycles represented without ambiguous recursive hashing?
- **Context:** The dependency graph may contain relationships that are descriptive, evidentiary, or semantic. Only a well-defined subset should propagate content hashes.
- **Options to investigate:** Acyclic hash-dependency graph with non-hash-relevant back-references; canonical group/root objects for mutually recursive components.
- **Comparison to run:** Measure invalidation costs when Contract-level bindings and implementation closures are pinned separately.
- **Recommendation:** Keep the hash-dependency relation acyclic for the initial model; represent other graph relations separately until a canonical cyclic-group scheme is justified.
- **Related:** [Global Semantic Artifact Store](research/packages-and-ecosystem/RT-12/GLOBAL-SEMANTIC-ARTIFACT-STORE.md), section 5; [Libraries and Templates](research/packages-and-ecosystem/RT-12/LIBRARIES-AND-TEMPLATES.md), section 5.

<a name="ll-006--decide-artifact-granularity-for-the-initial-spgstore"></a>

#### 9.1.3.3 LL-006 — Decide artifact granularity for the initial SPG/store

- **GitHub issue:** [#349](https://github.com/aivibeflow/LLMLang/issues/349)

- **Status:** Scoped artifact projections accepted; general SPG/Store granularity open.
- **Decision record:** [ADR-020](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/020-immutable-objects-and-implhash-calls.md), [ADR-027](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/027-scalar-spg-relational-projection.md), [ADR-028](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/028-structure-relational-projection.md), [ADR-069](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/069-package-verification-run-history.md) describe the adopted profiles.
- **Priority:** P1
- **Question:** Which entities must be independently addressable in the first model, and what is the smallest useful reusable unit?
- **Context:** Candidate entities include operations, interfaces, contracts, types, expressions, implementation components, tests, models, and proofs. Excessive fragmentation can make the graph difficult to manage.
- **Recommendation:** Start with stable semantic boundaries that support independent reuse, verification, or change-impact analysis; do not require every expression to become a global artifact.

- **Related:** [Global Semantic Artifact Store](research/packages-and-ecosystem/RT-12/GLOBAL-SEMANTIC-ARTIFACT-STORE.md), sections 4 and 6.

<a name="ll-007--separate-target-profile-semantics-from-implementation-identity"></a>

#### 9.1.3.4 LL-007 — Separate target-profile semantics from implementation identity

- **GitHub issue:** [#350](https://github.com/aivibeflow/LLMLang/issues/350)

- **Status:** Open
- **Priority:** P1
- **Question:** Which target/environment properties belong in an implementation's hash context, and which belong only in a binding or target profile?
- **Context:** Architecture, ABI, data layout, kernel/libc versions, and feature configuration may affect semantics, but including irrelevant environment details would prevent safe reuse.
- **Recommendation:** Hash only properties that can affect the artifact's interpretation or behavior; keep deployment-selection constraints in the binding when they do not alter the artifact itself.
- **Related:** [Global Semantic Artifact Store](research/packages-and-ecosystem/RT-12/GLOBAL-SEMANTIC-ARTIFACT-STORE.md), sections 3.5, 5, and 8.

<a name="ll-008--define-compatibility-evidence-and-evidence-reuse-rules"></a>

#### 9.1.3.5 LL-008 — Define compatibility evidence and evidence reuse rules

- **GitHub issue:** [#351](https://github.com/aivibeflow/LLMLang/issues/351)

- **Status:** Open
- **Priority:** P1
- **Question:** What evidence is required for a binding to claim compatibility, and when may tests/proofs be reused after surrounding artifacts change?
- **Context:** Hash equality is not behavioral equivalence; tests, declarations, and formal proofs are different evidence strengths and must be tied to exact inputs and assumptions.
- **Recommendation:** Bind evidence to exact artifact hashes, target profile, assumptions, and tool versions. Reuse only when all proof/test-relevant inputs are unchanged or a sound reuse rule is established.
- **Related:** [Global Semantic Artifact Store](research/packages-and-ecosystem/RT-12/GLOBAL-SEMANTIC-ARTIFACT-STORE.md), section 9.

<a name="ll-009--define-registry-trust-provenance-licensing-and-retention-policy"></a>

#### 9.1.3.6 LL-009 — Define registry trust, provenance, licensing, and retention policy

- **GitHub issue:** [#352](https://github.com/aivibeflow/LLMLang/issues/352)

- **Status:** Open
- **Priority:** P2
- **Question:** How are artifacts published, signed, mirrored, licensed, revoked, cached, and garbage-collected across registries?
- **Context:** Content addressing establishes integrity, not trust, ownership, or redistribution rights.
- **Recommendation:** Keep artifact identity separate from attestations and policy. Compare registry topologies and trust policies against versioned candidate artifact models. Identify which conclusions depend on the model.
- **Related:** [Global Semantic Artifact Store](research/packages-and-ecosystem/RT-12/GLOBAL-SEMANTIC-ARTIFACT-STORE.md), section 10.

---

<a name="language-packages-and-templates"></a>

### 9.1.4 Language, packages, and templates

<a name="ll-010--decide-whether-package-is-part-of-the-spg"></a>

#### 9.1.4.1 LL-010 — Decide whether Package is part of the SPG

- **GitHub issue:** [#353](https://github.com/aivibeflow/LLMLang/issues/353)

- **Status:** Open
- **Priority:** P1
- **Question:** Is Package a first-class semantic graph object or a distribution-level container referencing SPG objects?
- **Context:** This affects the boundary between program semantics, distribution, dependency resolution, and provenance.
- **Recommendation:** Initially keep Package as a distribution/identity concept unless a concrete semantic use case requires it inside the SPG.
- **Related:** [Libraries and Templates](research/packages-and-ecosystem/RT-12/LIBRARIES-AND-TEMPLATES.md), sections 3 and 12.

<a name="ll-011--define-library-identity-and-publication-requirements"></a>

#### 9.1.4.2 LL-011 — Define Library identity and publication requirements

- **GitHub issue:** [#354](https://github.com/aivibeflow/LLMLang/issues/354)

- **Status:** Open
- **Priority:** P1
- **Question:** Is Library a package subtype, a reusable semantic role, or both; and what minimum public specification must a library expose?
- **Context:** Consumers need to know which claims are verifiable when implementation details are private or opaque.
- **Recommendation:** Treat Library as a reusable component role and require machine-readable public contracts for semantic integration; make verification limits explicit for opaque implementations.
- **Related:** [Libraries and Templates](research/packages-and-ecosystem/RT-12/LIBRARIES-AND-TEMPLATES.md), sections 3 and 12.

<a name="ll-022--define-the-package-content-index-and-dynamic-provider-model"></a>

#### 9.1.4.3 LL-022 — Define the package content, index, and dynamic-provider model

- **GitHub issue:** [#355](https://github.com/aivibeflow/LLMLang/issues/355)

- **Status:** Repository representation and exact binding dependencies accepted; distribution format and dynamic Provider model open.
- **Decision record:** [ADR-024](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/024-package-directory-and-protobuf-dumps.md), [ADR-030](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/030-per-table-package-dumps.md), [ADR-061](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/061-exact-package-dependency-versions.md) govern the repository profile.
- **Priority:** P1
- **Question:** What logical content model, human-readable manifest schema, binary index format, compression and sparse-lookup strategy, and provider protocol should support both static packages and dynamically assembled packages?
- **Context:** Consumers need to inspect package contents and merge indexes efficiently without downloading all objects. A provider should be able to receive exact root Content Hash values and construct an archive from its local content store, including the exact required dependency closure. Indexes may become large enough that whole-file decompression or full in-memory loading is undesirable. An initial TOML manifest schema and package-identity proposal now exist. The archive prototype parses the v1 manifest and recomputes the prototype logical index and Package Content Root Hash; the canonical typed encoding and digest algorithm remain research-only, not normative.
- **Options to investigate:**
  - A human-readable text manifest (TOML is the current candidate), separated from the compact binary indexes.
  - A compact sorted index loaded wholly into memory for small packages.
  - Independently compressed sorted blocks with a block directory for larger indexes.
  - Optional one-level or hierarchical sparse indexes for random access to large or remote indexes.
  - Static prebuilt archives versus dynamic provider-built archives sharing one logical package model.
  - Provider operations for metadata query, index retrieval, dependency resolution, package construction, and exact object retrieval.
- **Recommendation:** Use a human-readable text manifest, with TOML as the current candidate; do not encode the manifest as a binary index. Reserve compact binary encoding for canonical machine indexes (and object payloads whose own formats require it). Keep the package index compact and sorted by explicitly specified keys; support binary search and deterministic streaming merge. Investigate independently compressed blocks as the scalable representation and make sparse lookup optional/derived, not mandatory for every package. A generated `INDEX.md` may aid browsing but is not authoritative. Treat dynamic packaging as materialization of exact requested roots plus an explicit required-dependency closure against one consistent content-store snapshot. Never silently substitute a different dependency hash. Compute logical package identity from a canonical typed projection, not raw manifest text or archive bytes; separate it from provider metadata, timestamps, signatures, compression, and transport. An exploratory executable prototype now exercises the candidate PMI invariants; its algorithm, table shapes, and current test coverage are not normative. A first logical schema for Objects, Dependencies, Exports, and Modules plus a deterministic in-memory merge prototype has also been added; it is not a streaming or binary index implementation. See [Package Manifest and Content Identity](research/packages-and-ecosystem/RT-12/PACKAGE-MANIFEST-AND-IDENTITY.md) and [Package Identity Prototype 01](research/packages-and-ecosystem/PROTOTYPES/PACKAGE-IDENTITY-01/README.md).

- **Next gaps:** Compare candidate rules for dependency kinds, conditions, empty modules and Stable IDs. Test which tables affect identity. Implement and test a Content Store snapshot adapter, investigate multi-provider composition and extend manifest-to-index checks to cache payloads and any additional identity-bearing tables. Measure disk-backed traversal and ZIP central-directory memory alongside alternative archive formats. Report the trade-offs and recommend a design for the tested workloads. Binary index blocks, compression, sparse lookup, provenance and trust remain subsequent work.
- **Related:** [Package System: Static and Dynamic Packages](research/packages-and-ecosystem/RT-12/PACKAGE-SYSTEM.md), [Package Manifest and Content Identity](research/packages-and-ecosystem/RT-12/PACKAGE-MANIFEST-AND-IDENTITY.md), [illustrative manifest.toml](research/packages-and-ecosystem/examples/package/manifest.toml), [Libraries and Templates](research/packages-and-ecosystem/RT-12/LIBRARIES-AND-TEMPLATES.md), [Global Semantic Artifact Store](research/packages-and-ecosystem/RT-12/GLOBAL-SEMANTIC-ARTIFACT-STORE.md), and research area RT-12.

<a name="ll-012--define-template-instantiation-and-migration-semantics"></a>

#### 9.1.4.4 LL-012 — Define template instantiation and migration semantics

- **GitHub issue:** [#356](https://github.com/aivibeflow/LLMLang/issues/356)

- **Status:** Open
- **Priority:** P2
- **Question:** How are template instances represented, customized, detached, and migrated when a template changes?
- **Context:** Template updates must not silently overwrite local modifications or rewrite existing programs.
- **Options to investigate:** Copied semantic objects with provenance; parameterized references; hybrid model with explicit generated/customized/detached states.
- **Recommendation:** Instantiation should produce ordinary traceable SPG objects; updates should be explicit migrations represented as reviewable change sets.
- **Related:** [Libraries and Templates](research/packages-and-ecosystem/RT-12/LIBRARIES-AND-TEMPLATES.md), sections 6–8 and 12.

---

<a name="runtime-and-system-interfaces"></a>

### 9.1.5 Runtime and system interfaces

<a name="ll-013--select-the-initial-posix-edition-and-conformance-profile"></a>

#### 9.1.5.1 LL-013 — Select the initial POSIX edition and conformance profile

- **GitHub issue:** [#357](https://github.com/aivibeflow/LLMLang/issues/357)

- **Status:** Open
- **Priority:** P1
- **Question:** Which POSIX edition and which mandatory/optional/implementation-defined feature profile should the first LLMLang POSIX library target?
- **Context:** Conformance claims are meaningless without a precisely scoped edition and profile.
- **Recommendation:** Evaluate a small, explicit POSIX Core profile first. Record optional and implementation-defined behavior separately.
- **Related:** [POSIX Runtime Architecture](research/runtime-and-systems/RT-10/POSIX-RUNTIME-ARCHITECTURE.md), section 13.

<a name="ll-014--choose-the-llmlang-facing-posix-api-shape"></a>

#### 9.1.5.2 LL-014 — Choose the LLMLang-facing POSIX API shape

- **GitHub issue:** [#358](https://github.com/aivibeflow/LLMLang/issues/358)

- **Status:** Decided for synchronous regular-file I/O. The wider POSIX interface remains open.
- **Priority:** P1
- **Question:** Should the public API mirror POSIX closely, or expose a safer typed façade while preserving a documented mapping to POSIX semantics?
- **Context:** A direct mapping improves familiarity and portability; a typed façade can make ownership, errors, and capabilities explicit but may change the surface API.
- **Decision for files:** Use the typed `stdlib.io` interface for LLMLang. A POSIX compatibility interface follows its own descriptor and error conventions. The [stdlib 0.9.42 baseline](draft/packages/stdlib/README.md#available-backends) covers seven regular-file operations and three standard-stream constructors on hosted Linux x86-64 and Apple Silicon macOS. Check each target independently. [IO06–IO09](plan-stdlib-io.md#io06-public-parity) separate parity from provider, borrower and coroutine cleanup. [ADR-060](draft/adr/060-stdlib-io-sync-files.md)
- **Related:** [POSIX Runtime Architecture](research/runtime-and-systems/RT-10/POSIX-RUNTIME-ARCHITECTURE.md), section 13.

<a name="ll-015--define-the-first-portable-and-native-runtime-vertical-slices"></a>

#### 9.1.5.3 LL-015 — Define the first portable and native runtime vertical slices

- **GitHub issue:** [#359](https://github.com/aivibeflow/LLMLang/issues/359)

- **Status:** Open
- **Priority:** P1
- **Question:** Which minimal functions and runtime mechanisms should be implemented first to validate both the portable runtime and the native Linux syscall runtime?
- **Context:** The project needs a bounded end-to-end milestone exercising compiler semantics, errors, resources, and ABI boundaries.
- **Recommendation:** Use the selected `stdlib.io` regular-file operations for the first native file slice and verify the public contracts end to end. Process startup and portable runtime coverage remain open. [ADR-060](draft/adr/060-stdlib-io-sync-files.md)
- **Related:** [POSIX Runtime Architecture](research/runtime-and-systems/RT-10/POSIX-RUNTIME-ARCHITECTURE.md), section 13.

<a name="ll-016--select-initial-native-architectures-and-isolate-syscall-abi-details"></a>

#### 9.1.5.4 LL-016 — Select initial native architectures and isolate syscall ABI details

- **GitHub issue:** [#360](https://github.com/aivibeflow/LLMLang/issues/360)

- **Status:** Accepted for the first native Linux profile; additional architectures need separate evidence.
- **Decision record:** The [first delivery milestone](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/PLAN.md#L949) selects Linux x86-64. [ADR-036](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/036-canonical-platform-identifiers.md), [ADR-040](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/040-native-primitive-contracts.md), [ADR-050](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/050-function-target-scopes.md), [ADR-059](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/059-linux-syscall-result-domains.md) constrain target selection and isolate architecture-specific primitive and syscall boundaries.
- **Priority:** P2
- **Question:** Which Linux architectures should be supported first, and how should architecture-specific syscall stubs and ABI details be isolated?
- **Context:** Native runtime portability depends on keeping architecture-specific mechanics behind explicit target-specific artifacts.
- **Follow-up:** Keep platform-specific stubs behind exact target bindings; do not infer native AArch64 or RV64 support from a bounded comparison.
- **Related:** [POSIX Runtime Architecture](research/runtime-and-systems/RT-10/POSIX-RUNTIME-ARCHITECTURE.md), section 13.

<a name="ll-017--define-the-trusted-low-level-runtime-boundary"></a>

#### 9.1.5.5 LL-017 — Define the trusted low-level runtime boundary

- **GitHub issue:** [#361](https://github.com/aivibeflow/LLMLang/issues/361)

- **Status:** Open
- **Priority:** P1
- **Question:** Which runtime components may initially be implemented as trusted assembly, compiler intrinsics, or external code, and how is that trust boundary represented?
- **Context:** Native syscall entry and a small number of machine-specific operations may be difficult to express or verify in the initial language implementation.
- **Recommendation:** Minimize the trusted computing base, enumerate every trusted primitive, and expose explicit contracts and verification limits.
- **Related:** [POSIX Runtime Architecture](research/runtime-and-systems/RT-10/POSIX-RUNTIME-ARCHITECTURE.md), section 13.

<a name="ll-018--specify-posix-concurrency-and-environment-dependent-semantics"></a>

#### 9.1.5.6 LL-018 — Specify POSIX concurrency and environment-dependent semantics

- **GitHub issue:** [#362](https://github.com/aivibeflow/LLMLang/issues/362)

- **Status:** Open
- **Priority:** P2
- **Question:** How should LLMLang's memory/concurrency model relate to POSIX threads, signals, blocking I/O, scheduling, and Linux kernel ordering guarantees?
- **Context:** These behaviors are observable and cannot be treated as incidental implementation details.
- **Recommendation:** Use the accepted memory model in ADR-052 as the baseline. Test candidate mappings to POSIX and kernel behavior and report where refinement or compatibility remains unproven.
- **Related:** [POSIX Runtime Architecture](research/runtime-and-systems/RT-10/POSIX-RUNTIME-ARCHITECTURE.md), section 13.

<a name="ll-019--scope-posix-conformance-and-formal-verification-claims"></a>

#### 9.1.5.7 LL-019 — Scope POSIX conformance and formal-verification claims

- **GitHub issue:** [#363](https://github.com/aivibeflow/LLMLang/issues/363)

- **Status:** Open
- **Priority:** P1
- **Question:** How are optional and implementation-defined POSIX behaviors represented, tested, and verified, and what exactly does a conformance or proof claim cover?
- **Context:** A single “POSIX-compatible” label can hide unsupported options, assumptions, and unverified environment behavior.
- **Recommendation:** Publish feature-scoped conformance and evidence claims with explicit assumptions and exclusions.
- **Related:** [POSIX Runtime Architecture](research/runtime-and-systems/RT-10/POSIX-RUNTIME-ARCHITECTURE.md), sections 10 and 13.

---

<a name="ll-020--define-llvm-backend-role-and-semantic-boundary"></a>

#### 9.1.5.8 LL-020 — Define LLVM backend role and semantic boundary

- **GitHub issue:** [#364](https://github.com/aivibeflow/LLMLang/issues/364)

- **Status:** Production backend decision open. Shared typed semantics and the Rust seed are accepted. The [bootstrap plan](plan-bootstrap.md) uses direct LLVM IR for the first native full compiler and its self-rebuild.
- **Decision record:** [ADR-016](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/016-compiler-bootstrap.md), [ADR-039](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/039-unified-compilation-and-contract-verification.md) do not select LLVM or a Debug/Release/JIT split.
- **Priority:** P1
- **Question:** Should LLVM be the initial native-code backend, an optional backend among several, or only one implementation of a replaceable backend interface; and what exact semantic guarantees must the LLMLang-to-LLVM lowering preserve?
- **Context:** LLVM can provide IR processing, optimization, target code generation, object emission, and JIT infrastructure. LLVM IR/bitcode is not the canonical semantic representation of LLMLang, and LLVM's own semantics (including poison/undefined behavior, overflow flags, pointer rules, floating-point flags, and memory ordering) may not match LLMLang semantics.
- **Options to investigate:**
  - LLVM as the initial optimized native backend, an optional backend, or one backend behind a stable LLMLang-owned interface.
  - Cranelift as a candidate for fast Debug compilation and/or JIT workloads; do not assume it is a replacement for LLVM without comparative evidence.
  - A direct native backend for a narrowly justified target/use case where measured requirements cannot be met through existing backends.
  - WebAssembly through LLVM or a dedicated toolchain, evaluated as a target/runtime profile rather than assumed to be a separate compiler architecture.
  - A mode-specific strategy (for example, different backends for Debug, Release, and JIT) only if the same semantic conformance requirements can be demonstrated.
  - A target support matrix covering architecture, operating system, ABI, object format, linker, sysroot/system libraries, runtime, and required tooling.
- **Recommendation:** Keep every backend behind a replaceable boundary and preserve SPG/LLMLang semantics as the source of truth. Evaluate LLVM as the leading native-code candidate. The first LLVM build establishes feasibility for its tested inputs. Establish a small semantic subset and conservative lowering contract before implementation claims. Select the production backend and any Debug/Release/JIT split after comparing the same reproducible workloads for compile latency and throughput, runtime behavior, output size, memory use, target coverage, diagnostics, debug information, toolchain burden and semantic conformance. Build a custom backend only where the evidence justifies that choice. Treat LLVM verification and compilation as distinct from proof of source-contract correctness.
- **Decision gate:** Report the target support matrix, benchmark protocol, workload corpus, semantic-conformance checks, candidate results and maintenance costs. Explain which initial configuration and Debug/Release/JIT split the evidence supports or why the decision remains open. Record unknown and unsupported combinations explicitly. Require semantic-conformance evidence alongside benchmark results.
- **Related** — [LLVM Backend Architecture](research/compiler-and-translation/RT-13/LLVM-BACKEND-ARCHITECTURE.md) · [Translation and Target Backends](research/compiler-and-translation/RT-13/TRANSLATION-AND-TARGET-BACKENDS.md) · [LLVM integer preservation evidence](research/compiler-and-translation/RT-13/RESEARCH-SCENARIO-96A-LLVM-INTEGER-PRESERVATION.md)

<a name="ll-021--define-semantic-action-caching-and-incremental-compilation"></a>

#### 9.1.5.9 LL-021 — Define semantic action caching and incremental compilation

- **GitHub issue:** [#365](https://github.com/aivibeflow/LLMLang/issues/365)

- **Status:** Open
- **Priority:** P0
- **Question:** What is the canonical model for cacheable compiler/tooling actions, their Action Keys, dependency closure, environment inputs, and reusable outputs/evidence?
- **Context:** Semantic Hash identifies immutable program meaning; it is not sufficient as a build cache key. A computation's result can also depend on action implementation, toolchain, target, configuration, runtime, and other environment inputs. Tests and proofs must be reusable only for the exact inputs and assumptions they cover.
- **Options to investigate:** Cache at file/module/function/action granularity; byte-deterministic versus semantically deterministic outputs; local/workspace/remote/global cache layers; optional cache-index files in package archives; language-version versus compiler-build version granularity; conservative handling of incomplete dependencies and nondeterministic actions.
- **Recommendation:** Model compilation and analysis as a typed dependency graph of actions. Keep Semantic Hash, Action Key, and Artifact Hash distinct. Permit reuse only when dependency closure and all result-determining inputs are captured; otherwise invalidate conservatively or mark the action non-cacheable. Every result records a composite `LanguageVersion`, the digest of the append-only ordered component registry used to interpret it, and a separate `ToolchainIdentity`; these are distinct Action Key inputs whenever result-determining. The initial registry is `language-components.toml`; its entries are append-only and new coordinates are appended only at the end. Permit optional package-distributed cache indexes for validation, compilation, tests, and proofs; key them by exact Action Key (not bare object hash), address payloads by Artifact Hash, and ensure cache metadata never affects semantic package identity. Reuse across behavior-changing toolchain versions is forbidden unless explicit compatibility evidence exists.
- **Related:** [Semantic Compilation Cache](research/toolchain-and-collaboration/RT-11/SEMANTIC-COMPILATION-CACHE.md), [Package System: Static and Dynamic Packages](research/packages-and-ecosystem/RT-12/PACKAGE-SYSTEM.md), [Global Semantic Artifact Store](research/packages-and-ecosystem/RT-12/GLOBAL-SEMANTIC-ARTIFACT-STORE.md), [Formal Verification](research/formal-verification/RT-07/LLMLang-FORMAL-VERIFICATION.md).

<a name="ll-024--define-the-toolchain-server-and-semantic-development-api"></a>

#### 9.1.5.10 LL-024 — Define the Toolchain Server and semantic development API

- **GitHub issue:** [#367](https://github.com/aivibeflow/LLMLang/issues/367)

- **Status:** Architecture accepted; operational validation and broader profiles remain open.
- **Decision record:** [ADR-015](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/015-toolchain-server-semantic-api.md), [ADR-017](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/017-mcp-agent-object-format.md), [ADR-031](https://github.com/aivibeflow/LLMLang/blob/523cb96d38dce567e42341a256f8a9af6e1c67be/draft/adr/031-llmlang-server-mcp-package-authoring.md) adopt the transport-neutral Toolchain, MCP adapter, isolated Workspaces, Change Sets and scoped package-authoring surface.
- **Priority:** P0
- **Question:** What transport-neutral Toolchain API, workspace/Change Set lifecycle, storage contract, transaction model, and repository synchronization protocol should LLMLang provide to agents and other clients?
- **Remaining scope:** Validate transaction and recovery behavior, persistent storage profiles and multi-client synchronization. The accepted architecture does not establish operational support.
- **Options to investigate:** An in-memory engine with explicit checkpoints; a persistent embedded semantic/workflow store; a shared remote service; MCP-native implementation versus a transport-neutral domain API with MCP/CLI/IDE adapters. Git-visible repository inputs must remain sufficient to reconstruct accepted source meaning under ADR-014.
- **Recommendation:** Start with a modular monolith, transport-neutral typed API, in-memory prototype, and a storage abstraction designed to admit a persistent embedded backend. Keep accepted SPG snapshots immutable; use expected-hash preconditions and optimistic concurrency; separate semantic acceptance, filesystem export, Git commit, and push. Do not make an external database the sole source of truth.
- **Related:** [RT-19 — Toolchain Server and Semantic Development API](research/toolchain-and-collaboration/RT-19/RT-19-TOOLCHAIN-SERVER-AND-SEMANTIC-DEVELOPMENT-API.md), [ADR-015](draft/adr/015-toolchain-server-semantic-api.md), [Toolchain Prototype 01](research/toolchain-and-collaboration/PROTOTYPES/TOOLCHAIN-SERVER-01/README.md), [Development Engine RFC](research/toolchain-and-collaboration/RT-14/RFC-DEVELOPMENT-ENGINE.md), [Git semantic repository](research/toolchain-and-collaboration/RT-15/GIT-SEMANTIC-REPOSITORY.md), [ADR-014](draft/adr/014-git-semantic-merge.md).

<a name="ll-023--define-complete-llm-patch-planning-and-validation-gated-commit"></a>

#### 9.1.5.11 LL-023 — Define complete LLM patch planning and validation-gated commit

- **GitHub issue:** [#366](https://github.com/aivibeflow/LLMLang/issues/366)

- **Status:** Discussion
- **Priority:** P0
- **Question:** How must the Toolchain determine, before implementation, every function version and call-site reference that will change when a callee evolves, while allowing different callers to preserve or migrate to different immutable callee versions?
- **Context:** Function versions are being explored as content-addressed objects identified by hashId. A changed callee can require caller contract changes and/or caller hash changes when a hash-relevant reference is rewritten. These are distinct propagation relations. A caller that needs new behavior may migrate, while another must preserve the old callee version. Shared callers may need version splits. The agent must execute every approved plan item, and Git commit must be gated by successful validation of the exact candidate.
- **Questions to resolve:** Call-site identity and reverse-reference completeness; compatibility evidence for migrate/preserve/adapt/fork; contract propagation boundaries; hash closure and entry-point roots; version splitting for shared callers; plan revision and approval; evidence invalidation; exact-tree commit, concurrency, retries, and failure recovery.
- **Recommendation:** Introduce a versioned Change Impact Plan with separate Dependency Analysis and Change Implementation Plan views. Make compatibility decisions edge-specific. Validate completeness server-side before permitting mutations. Enforce every planned function/reference change. Expose one authorized completion operation that validates and audits the frozen candidate and creates a Git commit only if all mandatory gates pass; keep remote push separate.
- **Related:** [RT-20 — LLM Patch Planning, Caller Migration, Hash Propagation, and Verified Commit](research/toolchain-and-collaboration/RT-20/RT-20-LLM-PATCH-PLANNING-AND-HASH-PROPAGATION.md), [RT-19](research/toolchain-and-collaboration/RT-19/RT-19-TOOLCHAIN-SERVER-AND-SEMANTIC-DEVELOPMENT-API.md), [Development Engine RFC](research/toolchain-and-collaboration/RT-14/RFC-DEVELOPMENT-ENGINE.md), [RT-05 identity research](research/packages-and-ecosystem/RT-12/GLOBAL-SEMANTIC-ARTIFACT-STORE.md), [RT-06 dependency research](research/semantic-representation/RT-06/RESEARCH-SCENARIO-25-FORMAL-SEMANTIC-DEPENDENCY-ANALYSIS.md).

<a name="ll-028--define-backend-independent-proof-selection-and-evidence-orchestration"></a>

#### 9.1.5.12 LL-028 — Define backend-independent proof selection and evidence orchestration

- **GitHub issue:** [#390](https://github.com/aivibeflow/LLMLang/issues/390)
- **Status:** Open for implementation and evaluation. [ADR-018](draft/adr/018-formal-verification-backends.md) records the original backend profile, amended by [ADR-082](draft/adr/082-native-verification-ir-and-vcg.md) for native generation and optional external frameworks.
- **Priority:** P0
- **Question:** How should LLMLang classify proof obligations and select, combine, and validate backends such as Lean, SMT, and TLA+ without making backend-specific semantics authoritative or silently weakening a contract?
- **Context:** Contract meaning and authoritative LLMLang semantics must remain independent of proof engines. A single contract may generate heterogeneous obligations, and one obligation may benefit from complementary or independent backends. RT-32 investigates one Lean route; it does not settle whether all evidence should reduce to Lean.
- **Questions to resolve:** Obligation taxonomy and typed planner inputs; versioned backend capability profiles; deterministic and auditable selection/abstention; backend-specific translation correspondence; proof certificates and trusted computing base; combination of complementary/diverse results; finite model bounds and environment assumptions; proven/disproven/unknown/unsupported/error semantics; evidence provenance and dependency closure; caching and invalidation; whether Lean is useful as an optional checker for selected results without requiring universal reduction to Lean.
- **Recommendation:** Keep Contract IR backend-independent. Select one or more backends per proof obligation from explicit capability profiles, and abstain when required semantics or evidence strength is unsupported. Preserve each translation/correspondence obligation and all assumptions. Never aggregate partial, unknown, unsupported, or untrusted results into proven.
- **Related:** [RT-33](research/formal-verification/RT-33/RT-33-PROOF-BACKEND-SELECTION-AND-ORCHESTRATION.md), [RT-32](research/formal-verification/RT-32/RT-32-VERIFIED-SPG-TO-LEAN-PIPELINE.md), [RT-07](research/formal-verification/RT-07/LLMLang-FORMAL-VERIFICATION.md), [contract formalization corpus](research/formal-verification/CONTRACT-FORMALIZATION-CORPUS/README.md).

<a name="ll-029--build-a-representative-proof-obligation-benchmark"></a>

#### 9.1.5.13 LL-029 — Build a representative proof-obligation benchmark

- **Status:** Open — proposed executable seed infrastructure in [#393](https://github.com/aivibeflow/LLMLang/issues/393); independent validation, backend integration and evaluation remain open. See [seed corpus and follow-ups](research/formal-verification/PROOF-OBLIGATION-BENCHMARK/README.md).
- **Priority:** P0 (supports RT-33)
- **Question:** Can the Toolchain reliably generate a complete and sound obligation set, classify heterogeneous obligations, select eligible verification backends, validate translations, and aggregate evidence without hiding uncertainty?
- **Context:** The CF corpus (CF-001–CF-005) tests semantic fidelity of natural-language-to-contract formalization, not the downstream proof pipeline. RT-33 requires representative obligations beyond simple array algorithms and explicit tests for unsupported or incomplete evidence.
- **Scope:** Instantiate the multi-label taxonomy in [the Proof Obligation Benchmark](research/formal-verification/RT-33/PROOF-OBLIGATION-BENCHMARK.md): six obligation forms and ten semantic domains. Cover boundary, negative, conditional, and composed cases; include multi-backend scenarios and explicit abstention tests. Evaluate contract formalization, obligation generation, and backend verification as separate layers.
- **Recommendation:** Exercise the public seed set across structurally different domains and at least one multi-backend case. Expand toward the proposed 80-case coverage matrix only where cases add distinct semantic or planner coverage. Cross-check expected obligations against independently derived witnesses or a separate oracle. Report disputed labels and their effect on scoring. Keep public development results separate from any evaluation on unseen cases.
- **Related:** [RT-33](research/formal-verification/RT-33/RT-33-PROOF-BACKEND-SELECTION-AND-ORCHESTRATION.md), [Proof Obligation Benchmark](research/formal-verification/RT-33/PROOF-OBLIGATION-BENCHMARK.md), [CF corpus](research/formal-verification/CONTRACT-FORMALIZATION-CORPUS/README.md), [Issue #390](https://github.com/aivibeflow/LLMLang/issues/390).

<a name="ai-authoring-contexts"></a>

### 9.1.6 AI authoring contexts

<a name="ll-026--define-the-knowledge-context-model"></a>

#### 9.1.6.1 LL-026 — Define the Knowledge Context model

- **GitHub issue:** [#368](https://github.com/aivibeflow/LLMLang/issues/368)

- **Status:** Open
- **Priority:** P1
- **Question:** What versioned, provenance-preserving, bounded representation defines the knowledge made available to an LLM agent for a specific development task, and how can the Toolchain assemble it without silently omitting required or exposing unauthorized information?
- **Context:** A Knowledge Context is intended to describe the information an agent may rely on: selected requirements, contracts, design decisions, implementation objects, dependency information, diagnostics, verification evidence, project documents, and explicitly admitted external sources. It is not a runtime variable scope, an unstructured prompt, or automatically the same thing as the complete semantic dependency closure.
- **Questions to resolve:** Source and trust classes; exact object/snapshot/version references; required versus optional entries; deterministic selection versus relevance ranking; completeness and omission evidence; stale, conflicting, unavailable, or unknown inputs; token/size budgets; access control, redaction, and data minimization; context manifest identity and provenance; cache/reuse and invalidation; relationship to semantic dependencies, snapshot identity, and action-cache identity; agent-facing rendering and retrieval APIs.
- **Recommendation:** Research an immutable context manifest pinned to an explicit baseline, with typed entries, source provenance, inclusion rationale, required/optional status, access restrictions, and explicit completeness/unknown outcomes. Do not claim completeness from relevance ranking alone, and do not silently treat missing or stale sources as absent.
- **Related:** RT-14 AI-native authoring; RT-05 representation and identity; RT-06 dependency analysis; RT-16 security and trust; RT-19 Toolchain Server; [Development Engine RFC](research/toolchain-and-collaboration/RT-14/RFC-DEVELOPMENT-ENGINE.md); [Open-question research program](research/research-management/RESEARCH-PROGRAM-OPEN-QUESTIONS-2026-11-19.md).

<a name="ll-027--define-the-task-context-model"></a>

#### 9.1.6.2 LL-027 — Define the Task Context model

- **GitHub issue:** [#369](https://github.com/aivibeflow/LLMLang/issues/369)

- **Status:** Open
- **Priority:** P1
- **Question:** What explicit, versioned object describes an agent's development task, its scope, constraints, expected outputs, dependencies, and completion obligations throughout planning, execution, review, and handoff?
- **Context:** A Task Context should distinguish the task being performed from the Knowledge Context supplied to inform it, from runtime execution state, and from authorization grants. It may refer to a baseline snapshot, target semantic objects, requirements, a Knowledge Context, a Change Set, a Change Impact Plan, acceptance criteria, and required validation evidence.
- **Questions to resolve:** Task identity and revision lifecycle; objective and traceability to requirements; in-scope and out-of-scope objects; constraints and non-goals; prerequisites and dependency ordering; expected deliverables; acceptance and verification obligations; state transitions, cancellation, retries, delegation, decomposition, and handoff; concurrent agents and ownership; approval boundaries; binding to baseline snapshots and Change Sets; provenance and audit history; relationship to RT-20 planning and RT-19 workspace transactions.
- **Security boundary:** A Task Context describes what work is requested and what obligations apply; it MUST NOT itself grant capabilities or elevate authority. Authorization must be evaluated through the independent RT-16 capability and policy model.
- **Recommendation:** Research a typed task record with explicit objective, scope, constraints, linked Knowledge Context and baseline, expected outputs, prerequisites, and machine-checkable completion obligations. Keep lifecycle and schema alternatives open until they are tested against multi-step and delegated agent workflows.
- **Related:** RT-14 AI-native authoring; RT-02 requirements and intent; RT-16 security and trust; RT-19 Toolchain Server; RT-20 patch planning; [Development Engine RFC](research/toolchain-and-collaboration/RT-14/RFC-DEVELOPMENT-ENGINE.md); [Open-question research program](research/research-management/RESEARCH-PROGRAM-OPEN-QUESTIONS-2026-11-19.md).

<a name="ll-030--define-assumption-identity-conditional-proof-closure-and-trust-policy"></a>

#### 9.1.6.3 LL-030 — Define assumption identity, conditional proof closure and trust policy

- **Status:** Open
- **Priority:** P0
- **Question:** How should explicit foreign/environment/TCB premises, authorization, evidence, closure, consistency and invalidation be represented and exposed without equating assumptions with proofs?
- **Recommendation:** Compare typed versioned claims and scoped authorization, PDG property-specific dependency closure, independent status dimensions, and strict versus conditional admission. Preserve exact provider/contract/ABI identities and distinguish proof from trust approval. Coordinate with LL-008, LL-009, LL-017, LL-019 and LL-028.
- **Related:** [RT-36 — Formal Verification Assumptions, Trust Boundaries and Conditional Proof Management](research/formal-verification/RT-36/RT-36-FORMAL-VERIFICATION-ASSUMPTIONS-AND-TRUST.md), [Issue #436](https://github.com/aivibeflow/LLMLang/issues/436).

<a name="deferred-engineering-tasks"></a>

## 9.2 Deferred engineering tasks

<a name="deferred-001--repair-canonical-query-semantics-lean-module"></a>

### 9.2.1 DEFERRED-001 — Repair canonical query semantics Lean module

- **GitHub issue:** [#343](https://github.com/aivibeflow/LLMLang/issues/343) (Deferred / someday; excluded from the active execution sequence).

- **Status:** Deferred / someday
- **Priority:** P3
- **Task:** Reintroduce and complete the canonical query semantics proof prototype, then add it to the Lean build only after it compiles and its theorem is kernel-checked.

- **Prior attempt:** See the [record of the failed Lean experiment](RESEARCH.md#historical-prototype-failures).
- **Suggested approach when resumed:** Start with a small supported constructor subset (for example literals, symbols, negation, addition, and subtraction); design a structurally recursive evaluator or a non-dependent helper with an explicit size measure; prove the subset's translation/evaluation theorem first; then extend operators incrementally. Handle list-valued Boolean operators only after defining and testing their exact fold/identity semantics. Keep every increment behind the pinned Lean CI gate and do not add unproved `sorry`/unsafe/partial shortcuts.
- **Acceptance criteria:** The module builds under the pinned Lean 4.34.0 and Logos revision; the semantic-preservation theorem is accepted by Lean's kernel without `sorry` or untrusted shortcuts; positive and adversarial tests pass; the active Lean CI workflow remains green. The result must still be described as query-level correspondence only, not source-program-to-query or whole-program correctness.
- **Related:** `research/PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding/LLMLangLogosBinding.lean`, `SourceQuerySemantics.lean`, and Scenarios 29–33.

<a name="maintaining-design-questions"></a>

## 9.3 Maintaining design questions

- Add a new item when a discussion exposes a durable unresolved design question, not for every implementation task or transient note.
- Search this register before adding an item; extend an existing ID when the question is the same.
- Use the stage sections for research tasks and milestones, and link implementation bugs to their issues.
- When a durable project decision resolves a question, move the record with its stable ID and decision summary to [RESEARCH.md](RESEARCH.md#accepted-decisions). Link the durable decision document.
- If a decision is later reopened, preserve its history and explain why the prior decision is being reconsidered.
- Review this file when changing foundational documents so that resolved or newly discovered questions do not drift out of sync.
