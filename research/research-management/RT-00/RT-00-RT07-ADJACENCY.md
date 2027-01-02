# RT-00 residual RT-07 evidence relationships

**Study** `corpus-reconciliation/c5` · **Experiment** `RT07-ADJACENCY-01` · **Updated** 2026-12-20.

**Status** Partial.

**Baseline** `ef8dd373c13216569ab910e8aab776897324e63c` for current applicability and `c85c8a892d035670601ee456259013083dc5a555` for frozen cues.

## Problem, prior alternatives and scope

A reference between verification reports can join claims about different subjects. The earlier `c5` audits distinguish evidence extensions, complementary checks and changes in applicability. This study compares all remaining adjacency-only pairs with both reports directly inside RT-07. An adjacency-only pair in the frozen queue lacks an explicit conflict or replacement cue. The comparison asks which source, result or trust claim transfers, and what would falsify that reading. [RT-13 prior stratum](RT-00-RT13-ADJACENCY.md) · [Preregistration](RT07-ADJACENCY-01/protocol.json)

The previous four adjacency partitions contain 83, 18, 24 and 12 disjoint pairs from the frozen 494. This study resolves 17 of the 357 residual pairs and leaves 340 outside the selected direct RT-07 stratum. There are 28 distinct reports and 22 frozen cue blocks. Eleven report blobs changed between the frozen and current revisions, all in the Dafny cluster. Each endpoint retains its original and current Git blob. Each frozen cue retains its exact original line span and content digest. The ledger records exact current line links for all affected statements and one falsifying outcome per pair. [Claim readings](RT07-ADJACENCY-01/review.tsv) · [Source and result ledger](RT07-ADJACENCY-01/evidence.json)

~~~mermaid
flowchart LR
    A["Original adjacency-only queue"] --> B["Subtract four exact earlier reviewed strata"]
    B --> C["Bind 17 direct RT-07 pairs"]
    B --> D["340 other pairs still unreviewed"]
    C --> E["Recompute finite observation and handoff oracles"]
    C --> F["Join Dafny, Toolchain and Logos receipts by subject"]
    E --> G["Evidence boundary for each affected claim"]
    F --> G
~~~

The diagram follows the pinned ordinal selection and two ways to validate a reading. The review records 12 evidence extensions, four complementary boundaries and one historical extension that changes present availability. Counts track the extent of the review.

## Results and independent checks

| Comparison | Independent result | Consequence for the affected claims |
| --- | --- | --- |
| Declared observation profile and joint result/trace sets | The seven-field combinatorial product reproduces 279,936 profile comparisons, including 61,741 incomplete cases and 211 definite differences missed by terminal-only fields. The distinct joint model reproduces all 65,536 ordered set comparisons and its exact result digest. Its separately projected marginals falsely admit 20,912 pairs. | Missing-field handling and loss of correlation are separate. The equal-marginal witness gives a Boolean observer that detects the differing result/trace combination. |
| Path observations and deterministic/finite-control semantics | A direct path-prefix traversal checks all 512 two-location observations, including reachable deadlock and divergence. Of 262,144 ordered pair comparisons, dropping both control tags adds 47,628 invalid admissions. The three-location cohort independently reproduces 32,768 graphs, 98,304 starts and 239,631 liberal-only accepts with possible divergence across its postconditions. | A returning path can coexist with divergence. These graph facts clarify what must survive projection and do not transfer the deterministic state/result trace model to arbitrary scheduling. |
| Sequential and recovery handoff | The independent sequential check matches all 60 declared pairs, 972 concrete refinement cases and 1,728 outcome/trace observations. The recovery check matches 65,536 admissions, 4,096 compositions and all 157,464 inclusion checks, with the exact composition digest. | Sequential continuation uses successful intermediate states. Recovery uses selected error-code/post-state pairs. Three separate negative controls distinguish state rollback, cancellation caught as a retry and omitted prefix effects. |
| Dafny verifier and native Toolchain source correspondence | Recomputed 16 accepted and ten refuting invocations from the 26 archived Dafny observations. Joined nine conditional interpretations to exact O0/O3 subject implementation identities across P02–P05, checking each unsafe boundary, status and reported source identity. One additional P04 `delete_unrelated` native trial has no corresponding subject in the selected proof receipt. | `ASSUMPTIONS_RECORDED` still applies to the exact native subjects. A Dafny refutation, Lean check of a recognized interpretation and an observed native fault cover different propositions. Live guidance and general lowering correspondence remain open. |

The independent oracle uses simple paths for reachable terminal tags and cycles, explicit result/trace sets for projection, and relational paths for ordered handoff. It reads the pinned archive alphabets and never imports their prior runner logic. The recent changes to Dafny reports increase the exact available correspondence. Historical comparisons retain the old snapshots and solver profiles. The P01 shifted-write and forward-order mutations, bounded P02 timeout and pure-model repeat, and two-/three-participant frame claims and four-participant histories are individually distinguished in the ledger. No new native, participant or verifier run follows from this receipt audit. [Independent oracle](RT07-ADJACENCY-01/oracle.py) · [Dafny acceptance](../../formal-verification/RT-07/RT-07-DAFNY-ACCEPTANCE-CORPUS.md) · [Native transfer boundaries](../../formal-verification/RT-07/RT-07-DAFNY-NATIVE-TRANSFER.md)

### Historical discrepancy in Logos proof availability

The earlier checkpoint pair records that the runtime checker built but the complete rule proof had still to be checked. The current bibliography contains a later exact original-build and resumed-build record for the same upstream Logos, Lean, Mathlib and `Cpc.ApiCorrect` source. Those receipts agree on the compiled module digest. The later roster has 614 completed rule batches, 1,900 API build jobs and 983 jobs for the additional nonvacuity target. The independent check recomputes the transitive name-set digests and joins the two root theorem names to a compiled-origin archive that agrees on the exact API module. All four relevant verdict and composition theorem receipts bind the same 2,118 native computation names in 194 modules and three standard axioms. The one native name reached by the model-witness theorem is part of the full set. [Historical runtime checkpoint](../../formal-verification/RT-07/RT-07-LOGOS-CHECKER-TRUST-BOUNDARY.md#upstream-verification-project) · [Subsequent pinned proof](../../formal-verification/RT-07/RT-07-LOGOS-VERDICT-PROOF-2026-11-25.md#resumed-build-and-restricted-comparison) · [Exact native axiom origins](../../formal-verification/RT-07/RT-07-LOGOS-NATIVE-AXIOM-ORIGINS.md)

This resolves the availability discrepancy for the archived proof at that exact scope. A cold independent full proof rebuild, packaging of the compiled artifact for this replay, and production admission of the native-axiom set remain outside it. The recorded standard-only policy rejects the native-axiom set. The audit leaves the broader source-to-runtime trust boundary and SCW-34 open. The paired source-owned byte-gate and typed decoder results are a separate bounded SCW-31 conclusion. [Typed JSON correspondence](../../formal-verification/RT-07/RT-07-TYPED-JSON-CORRESPONDENCE.md) · [Current Scenario 34](../../formal-verification/RT-07/RESEARCH-SCENARIO-34-SOURCE-TO-QUERY-SEMANTIC-CORRESPONDENCE.md)

## Limitations, decision boundary and traceability

Criterion `c5` stays open. The 340 remaining direct and cross-folder adjacency pairs, and earlier citation, translation and upstream-coverage gaps, retain their prior disposition. In the named study, exact subject joins and finite negative controls establish transfer boundaries. Universal claims still require their scoped correspondence and policy evidence. The work does not propose a specification or change verification architecture. [Stage 0 registry](../registry/stage-0.json) · [Cumulative discrepancy ledger](RT-00-CORPUS-C5-LEDGER.md) · [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)

## Reproduction and quality review

Use CPython 3.12.14 and Git 2.56.1 from a repository with the pinned objects. The runner obtains exact original and current content directly from Git and compares it with issue-relative reading coordinates. No external acquisition is needed. Replays under both seeds exited zero and produced byte-identical evidence. The table contains finite categorical populations, so it carries no time or uncertainty series.

~~~sh
study=research/research-management/RT-00/RT07-ADJACENCY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/$seed.json" || exit 1
  cmp "$out/$seed.json" "$study/evidence.json" || exit 1
done
~~~

Q1 traceability, Q2 method, Q3 evidence classification, Q4 negative checks and Q5 decision scope pass for the bounded review. Independent reconstruction shares the archived inputs and model definitions. The source-role reading remains a review of the archived reports. External reviewer and hosted diagram rendering were outside this replay.
