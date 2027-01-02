# RT-00 runtime and checker gate relationships

- **Research item:** [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) and [§0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules), RT-00.
- **Status:** Completed for 29 pairs in the second targeted tranche.
- **Outcome:** Independent checks recover the dated RT-04 result counts and distinguish related experiment scopes. The RT-04 alternatives summary still presents obsolete progress wording at this pin.
- **Baseline:** `e1e58bfd09af2b7b3cc8101a6623bb0ee0e359de`.
- **Evidence type:** Exact source review, bounded fixture re-execution and independent checks of retained artifacts.
- **Decision status:** No decision requested.
- **Updated:** 2026-12-19.

## Problem and existing evidence

The [whole-corpus relationship audit](RT-00-CORPUS-SUPERSESSION-CONTRADICTION.md) kept 138 pending pairs that carry a replacement or conflict cue. The [first decision-facing tranche](RT-00-PLAN-AUTHORITY-RELATIONSHIPS.md) reviewed 26. This review asks whether selected technical reports among the remaining 112 change a production or acceptance gate, replace a historical result, or work at compatible boundaries. A comparison treats mismatched observation scopes, phase preconditions and evidence classes as explicit premises. An incompatible proposition at a shared scope would warrant a contradiction finding.

## Scope, method and alternatives

The selection uses the same frozen queue as the first tranche. It excludes all pairs disposed there, and retains every remaining pending strong-cue pair connected to one of the 11 identifiers below. The anchors were selected for current runtime, source-semantics and proof-admission relevance. Their exact IDs make the resulting cohort reproducible. This selection does not estimate prevalence across the corpus. Every nominated endpoint has a pinned passage in the review ledger.

| Source block IDs | Chosen technical scope | Resulting pairs |
| --- | --- | ---: |
| 10, 189 | Cleanup composition and worker handoff | 4 |
| 59, 107 | Proof and checker transport evidence | 6 |
| 174, 206, 243 | Revision publication, list observation and human acceptance | 3 |
| 254, 283 | Source feasibility and historical checker scope | 12 |
| 358, 644 | Exact release admission and operation lifetime | 4 |
| **Total** | **Selected from the remaining strong-cue pairs** | **29** |

```mermaid
flowchart LR
    O["Frozen occurrence and pair ledgers"] --> F["Remove 26 adjudicated pairs"]
    F --> A["Select exact nominations from 11 source blocks"]
    A --> P["Bind source and scope at the second checkpoint"]
    P --> R["Check artifacts, historical tests and observations"]
    R --> S["Record bounded dispositions"]
    F --> U["Retain the 83 unreviewed strong pairs"]
```

The replay reuses the existing source-object reader. It verifies the original queue digests and the exact source block of each cue, then reads the new endpoint versions. It runs the two tiny historical RT-04 test snapshots in isolated scratch directories. Other checks independently compare exact recorded artifacts, reconstruct narrow admission predicates or derive contrasts from saved observations. A new lexical scan would assess different wording. A full compile or machine replay would add implementation evidence beyond the relationship question studied here.

## Results and affected gates

| Reviewed group | Pair disposition |
| --- | --- |
| RT-04 alternatives and prototype results | **Chronological update with stale summary.** The [alternatives report](../../language-design/RT-04/RT-04-TYPE-EFFECT-OWNERSHIP-AND-CAPABILITY-ALTERNATIVES.md) says no comparative executable corpus has run, then presents an executable declaration-level comparison. Its 27-test description is supported at exact historical revision `e1d2a20a1f50c98c82dfe53675393cc1f2e42d4f`. The [expanded results](../../language-design/RT-04/RT-04-PROTOTYPE-01-RESULTS.md) name the later `015a8299cb32b09c77e8bd35443bef203d196f5d` snapshot with 52 cases. Both exact snapshots passed all 27 and 52 tests respectively in fresh isolated runs. The 69-test combined report has a separate declared CI history. A current summary can retain the dated 27-test slice and say that a whole-architecture ranking remains open. The finite declaration, CFG and capability observations still do not supply a complete compiler or runtime-authorization gate. |
| Cleanup error composition | The [prototype summary](../../PROTOTYPES/RT-04-01/README.md) describes the six-profile [Scenario 97 comparison](../../language-design/RT-04/RESEARCH-SCENARIO-97-CLEANUP-ERROR-COMPOSITION-AND-OWNERSHIP.md) as an addition. The earlier ownership and cancellation studies still supply distinct scenarios. The negative wording explains why this replacement cue does not make a whole-document supersession. |
| Cooperative worker handoff | [T33](../../../agent-test-tasks/examples/T33-scheduler-cancellation.md) assigns separate generation-specific waits to body and cleanup. For all 36 per-optimization histories, the [handoff receipt](../../language-design/RT-01/RT-01-T33-COOPERATIVE-HANDOFF.md) projects exactly to all eight common fields in the [no-transfer receipt](../../language-design/RT-01/RT-01-T33-COOPERATIVE-CLEANUP.md), with a different cleanup worker. The administrative worker transfer is distinct from consuming a logical cleanup wait. This scope leaves arbitrary overlaps and a production scheduler projection open. |
| Held revision and conservation | The [T51 model seed](../../../agent-test-tasks/FORMAL.md#t51-calibration) and [workspace replay](../../language-design/RT-01/RT-01-FORMAL-PILOT-QUALIFICATION.md) have compatible roles. All three freshly imported serial states and the stale mutant keep total balance one. Their final balances differ. The stale operation is refused under `StaleRevision`, leaving revision one in the receipt. The production observation gates stale publication. It does not prove a concurrent ledger implementation. |
| List identity and intermediate observation | The [T45 final-state study](../../language-design/RT-01/RT-01-T45-LIST-REVERSAL.md) and [ten public controls](../../language-design/RT-01/RT-01-T45-ORGANIZER-CONTROLS.md) agree on their stated subjects. The deliberately observed intermediate fails the reciprocal-frame check while the same run reaches correct traversals. Equal payloads also do not imply node identity when an original node is replaced. Those controls expose different promises from the exclusive final-state check. |
| Requirements and human acceptance | The [typed requirement IR](../../language-design/RT-02/RESEARCH-SCENARIO-17-TYPED-REQUIREMENT-IR.md) retains declared structure and provenance. [RT-02 reconstruction](../../language-design/RT-02/RT-02-REQUIREMENT-RECONSTRUCTION-AND-HUMAN-VALIDATION.md) produces a human-review artifact from the typed model. Exact compatibility with that representation cannot itself establish acceptance of the user's intent. |
| Source alias and feasibility progression | [COR-06](../../language-design/RT-03/RT-03-04-SHARED-SEMANTICS-CORPUS.md) joins Scenarios 102 and 104–108 in a shared research corpus. Their results separate solver UNKNOWN, updated predicate identity, possible call effects, supplied may-alias targets, narrow AST-derived targets and path-sensitive refinement. A finite oracle can justify a result under exact known targets without upgrading a missing alias derivation or a stale source snapshot. |
| Proof replay versus restricted checker | The [trust replay](../../formal-verification/RT-07/RT-07-CERTIFICATE-TRUST-REPLAY.md) preserves exact archived CPC and [restricted affine results](../../formal-verification/RT-07/RT-07-RESTRICTED-AFFINE-CERTIFICATES-2026-11-25.md) under different proof routes. `2x = 1` has rational model `x = 1/2` and no integer model. UNKNOWN from the narrower affine checker on this comparison is consistent with the exact CPC outcomes on other queries. No general arithmetic or production checker admission follows. |
| DRAT and LRAT transport | Three exact DIMACS formulas match the [LRAT baseline](../../formal-verification/RT-33/RT-33-LRAT-CHECKER-BASELINE.md). [DRAT-trim recorded success](../../formal-verification/RT-33/RT-33-DRAT-MATCHED-SCOPE.md) covers all three raw exports, but the proposed terminal-empty transport refuses two whose cleanup follows the empty clause. Independent syntax checks reproduce six controls. Reference success with no proof or without an explicit terminal clause fails the configured profile; a well-formed certificate for the wrong SAT fixture fails the recorded reference check. This preserves the proof-format/admission boundary in [plan-smt.md](../../../plan-smt.md). |
| Exact release admission | The [dependency map](../RESEARCH-DEPENDENCY-MAP.md) links the [native release comparison](../planning-and-synthesis/EXACT-PROVIDER-RELEASE-2026-11-25.md) to four candidate dependency rules. The C and Rust ledger histories each preserve three accepted selection transitions and 11 refusals. The resulting local rollback returns to the original digest. This exercise covers exact declared closure and local catalog selection, not arbitrary external dependencies or portable production release policy. |
| Operation archive and selection | The [identity lifecycle comparison](../../semantic-representation/RT-05/RT-05-IDENTITY-LIFECYCLE-EXPERIMENT.md) addresses continuity across stored states, while the [operation lifetime experiment](../../semantic-representation/RT-05/RT-05-OPERATION-LIFETIME-2026-11-25.md) distinguishes deprecation, retired exact publications and new alias selections. The separate expectation check reproduces all 112 resolutions over 16 histories; alias selection admits eight unexpected executions and selects 12 wrong exact targets in this fixture. Exact readable archives do not confer current invocation rights. Selection and production archive policy remain open. |

The only selected live stale wording found is the RT-04 alternatives summary. The two exact test cohorts are positive bounded checks. They do not remove any open runtime, verification correspondence, production gate. No other selected pair establishes two conflicting same-scope current architecture demands. The parent ledger retains 83 unreviewed strong pairs after the two targeted tranches.

## Reproduction and traceability

**Fixture:** the original candidate/occurrence queue, the first-tranche receipt, the two historical Python snapshots, and the exact current source and evidence objects enumerated in [the receipt](RUNTIME-GATE-RELATIONSHIPS-01/evidence.json). [Review notes](RUNTIME-GATE-RELATIONSHIPS-01/review.json) give a disposition and pinned marker per group.

**Tool versions:** Git 2.56.1 and CPython 3.12.14 on Linux.

**Expected output:** the [runner](RUNTIME-GATE-RELATIONSHIPS-01/check.py) exits 0 when all pinned checks and two freshly rerun Python suites reproduce the archived result by bytes. It writes at most the two selected files of one historical snapshot to temporary storage at a time. The replay uses no external service.

```sh
study=research/research-management/RT-00/RUNTIME-GATE-RELATIONSHIPS-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --verify "$study/evidence.json" || exit 1
done
```

## Limitations and decision boundary

The runtime, proof and publication observations other than the two RT-04 model suites originate in the retained receipts. This study does not recollect those original observations or host timings. Q1 traceability, Q2 inspectable method, Q3 scoped evidence, Q4 false-equivalence controls and Q5 decision boundary pass for the review scope. No separate human approval or hosted diagram rendering was performed. Broader §§0.1 and 0.2 and their applicable acceptance criteria remain open.
