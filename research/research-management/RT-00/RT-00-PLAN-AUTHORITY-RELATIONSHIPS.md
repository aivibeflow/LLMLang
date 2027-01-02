# RT-00 plan authority and verification evidence relationships

- **Research item:** [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) and [§0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules), RT-00.
- **Status:** Completed for 26 decision-facing pairs selected from the prior queue.
- **Outcome:** The five groups retain compatible technical scopes. The native VCG research protocol carries stale progress wording, and the matched CPC/Alethe comparison requires a precise distinction between query-core equality and transport-byte equality.
- **Baseline:** `e0e1dfb32d147ccb9d9ada361a08d8c8d3f6783c`.
- **Evidence type:** Exact source review and executable checks of pinned artifacts and reported observations.
- **Decision status:** No decision requested.
- **Updated:** 2026-12-19.

## Problem and existing evidence

The [corpus relationship review](RT-00-CORPUS-SUPERSESSION-CONTRADICTION.md) leaves 138 pending pairs with a replacement or contradiction cue at `c85c8a892d035670601ee456259013083dc5a555`. Some references concern current architectural authority. Others describe a contradiction inside a proof or a test fixture. This tranche checks whether claims in selected linked documents refer to the same subject, input, authority, version and observation. Two same-scope propositions that cannot both hold would warrant a contradiction finding. A later result may instead supersede only a specific status or evidence boundary.

## Scope, method and alternatives

Select every pending pair nominated by any of the following five source blocks in the frozen occurrence ledger. Each block was chosen as a plan-bearing authority boundary, and its stable ID fixes the selection. The five nominations yield nonoverlapping groups. This rule was applied before adjudication and does not select the top results of a search across the full corpus.

| Existing occurrence | Why it warrants review | Pairs |
| --- | --- | ---: |
| 50 | The formal-verification index juxtaposes accepted architecture, research prototypes and a production migration audit. | 7 |
| 105 | The CPC comparison links the Alethe scope and the open plan checker gate. | 3 |
| 361 | DEP-019 combines abstract memory relations, concurrent call isolation, and native atomic outcomes. | 4 |
| 476 | Component immutability and two meanings of commit cross accepted and candidate boundaries. | 9 |
| 608 | The kernel roadmap links optional external proof evidence and a hosted I/O proposal. | 3 |
| **Total** | **Selected from 138 pending strong-cue pairs** | **26** |

```mermaid
flowchart LR
    Q["Frozen strong-cue queue"] --> C["Select pairs from five authority-bearing occurrences"]
    C --> P["Read exact current endpoint passages"]
    C --> E["Check prior source versions and stored artifacts"]
    P --> R["Adjudicate by affected claim and authority"]
    E --> R
    Q --> U["Preserve 112 unreviewed strong pairs"]
```

The previous queue's path pairs and source blocks remain immutable. The checker binds those blocks at their original pin, reads every selected endpoint and authority at the new pin, and records each pair's disposition. It checks relevant artifacts through exact identities and independently reconstructs selected predicates and finite schedules. Refreshing a lexical scan would test candidate discovery. It would not resolve the selected source claims. A newer successful test also cannot substitute for checking the older evidence's scope.

## Material findings

| Group | Disposition and affected decision |
| --- | --- |
| Component immutability, runtime commit and Toolchain publication | Compatible scopes. [ADR-023](../../../draft/adr/023-immutable-components-and-toolchain-compatibility.md) and [F-PORT-002](../../../FEATURE-REGISTRY.md) apply to the identity of a published component version. The [RT-20 proposal](../../toolchain-and-collaboration/RT-20/STRUCTURE-CONTRACTS-AND-ATOMIC-COMMIT-VERIFICATION.md) applies to changing the observable state of managed instances. The [RT-23 proposal](../../toolchain-and-collaboration/RT-23/RT-23-SINGLE-INSTANCE-TOOLCHAIN-AND-INCREMENTAL-MULTI-WORKTREE.md) applies to validated new toolchain snapshots and selectors. Three of the four source blobs in the [earlier comparison](RT-00-B-COMPONENT-IMMUTABILITY-AND-RUNTIME-COMMIT-2026-11-25.md) have advanced. The current feature statuses still distinguish accepted component identity from candidate runtime and proposed Toolchain commitments. Independently evaluating the transfer and merge predicates reproduces the earlier counterexamples. Two field-disjoint updates can violate a shared invariant when combined. |
| CPC and Alethe | Compatible asserted queries and distinct transport/checker results. All 12 exact query cores agree through `(check-sat)`. Every Alethe input appends `(exit)` while the CPC input stops after `(check-sat)`. The [Alethe study](../../formal-verification/RT-33/RT-33-ALETHE-CERTIFICATE-SCOPE.md) records 30 holey and 18 invalid results across 48 exports. All 30 holey runs have exit 0. The [CPC comparison](../../formal-verification/RT-33/RT-33-CPC-SCALAR-CLOSURE.md) records 24 checked-runtime dispositions, with two producer modes yielding the same proof for each core, plus seven refusal cases. Rewording “same inputs” to “the same declarations and assertions through `check-sat`” makes the test correspondence precise. SMT-07–12 and general checker admission remain open. |
| DEP-019 memory evidence | Compatible scopes. [Scenario 118](../../language-design/RT-04/RESEARCH-SCENARIO-118-ATOMIC-EXECUTION-RELATIONS.md) distinguishes 98 layouts with added weak read values from 242 with added full witnesses. The [RMW and fence extension](../../language-design/RT-04/RT-04-RMW-RELEASE-SEQUENCES-AND-FENCES-2026-11-24.md) adds operation semantics outside that corpus. The [native store-buffering study](../../runtime-and-systems/RT-10/RT-10-ATOMIC-STORE-BUFFERING-2026-11-25.md) supplies one hardware profile and an exact total-order comparator. The [Dafny frame and shared-history study](../../formal-verification/RT-07/RT-07-DAFNY-CONCURRENT-FRAME-HISTORY-2026-11-25.md) instead separates isolation of a call from sequential consistency of individual atomic operations. The independent replay verifies six total orders, both 900,000-trial archived native denominators and all 480 schedule-and-start-value histories per route. The split route has 40 serial witnesses; atomic fetch-add has 480. These scopes keep DEP-019 a bounded hypothesis. |
| X64 kernel, proof tools and hosted I/O | Compatible authority boundaries. [ADR-072](../../../draft/adr/072-stdlib-aio-async-files.md) proposes hosted asynchronous regular-file operations. The [X64 roadmap](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-END-TO-END.md) explicitly excludes that proposal from freestanding prerequisites. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) requires LLMLang-owned formal semantics and optional external tools under a preserved migration gate. The roadmap's use of upstream Isabelle evidence is complementary and leaves the architecture and migration scopes intact. |
| VCG research status and production gate | The [native VCG protocol](../../formal-verification/RT-33/NATIVE-VCG-RESEARCH.md) still labels the work “Planned” at this checkpoint. [PLAN §2.7](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) checks the nine initial work packages and leaves VCG-10 open. The [formal verification index](../../formal-verification/README.md) could say the protocol “tracks” the accepted architecture to distinguish the research program from production implementation. Its linked rational, DIMACS/LRAT, four-bit, migration and deadline studies have distinct declared scopes. A direct solver check, one checked proof rule and an exact timeout/publication history preserve different evidence classes. The [migration audit](../../formal-verification/RT-33/RT-33-VCG-MIGRATION-GATE.md) retains the production cutover gate. |

The only documented status drift in this tranche is the protocol header. No selected pair establishes a contradiction requiring a competing architecture decision. The only false equivalences tested are about layered guarantees, transport bytes, and observation scopes. The [receipt](PLAN-AUTHORITY-RELATIONSHIPS-01/evidence.json) gives the specific disposition of each pair, records the exact lines and blob IDs of its endpoints, and retains the negative observations. The 112 other strong pairs remain unreviewed in this tranche. The 379 unbound blocks and other pending strata from the original queue remain separately visible there.

## Reproduction, traceability, limitations and decision boundary

**Fixture:** the prior queue, its five exact cue blocks, the current source passages, and the external-verification and memory-model artifacts enumerated in the receipt. The [manual review](PLAN-AUTHORITY-RELATIONSHIPS-01/review.json) captures the assessed scopes and source excerpts.

**Tool versions:** Git 2.56.1 and CPython 3.12.14 on Linux.

**Expected output:** the [runner](PLAN-AUTHORITY-RELATIONSHIPS-01/check.py) verifies the queue selection, source endpoints, proof archive identities and bounded observations, and exits 0 when the receipt reproduces byte for byte.

```sh
study=research/research-management/RT-00/PLAN-AUTHORITY-RELATIONSHIPS-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --verify "$study/evidence.json" || exit 1
done
```

The replay reads retained certificates and reported checker outcomes. It does not rerun or independently prove the proof rules, nor repeat the native experiments. The finite schedules substantiate the named comparators and no wider target behavior. Q1 traceability, Q2 scope/method, Q3 evidence classification, Q4 false-equivalence controls and Q5 decision boundary pass for the scoped review. No separate human approval or hosted diagram rendering was performed. No production file, accepted decision, required gate or plan checkbox is changed. Broader §§0.1 and 0.2 remain open.
