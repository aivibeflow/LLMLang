# RT-00 final residual relationship dispositions and c5 handoff

**Study:** `corpus-reconciliation/c5` · **Scope:** 76 residual pairs · **Status:** c5 open · **Baseline:** `153976c60f209f761da543f3a8b7e3e3760287f9` · **Protocol:** [registered before reading](ADJACENCY-FINAL-RESIDUAL-01/protocol.json) at `f6f86987392db1594a7d0a4a698f7190dd1afcb5`.

This pass accounts for every row carried forward from the [prior 151-pair study](RT-00-RESIDUAL-CROSS-STUDY-SCOPE.md). It compares the actual source cue with the linked target's claims at the pinned revision, normalizes relative paths and verifies the historical absolute Git links explicitly, and rereads changed chunks rather than transferring old qualifiers silently. The [ledger](ADJACENCY-FINAL-RESIDUAL-01/evidence.json) retains the exact identities, line ranges, review decisions and limits. An identity match is an input-scoping check, not a scientific result.

```mermaid
flowchart LR
  A["76 residual rows"] --> B["74 scoped decisions"]
  A --> C["2 open organizer pointers"]
  B --> D["30 navigation, 27 prerequisites, 17 bounded extensions"]
  C --> E["Verify explicitly released pointer scope only"]
  D --> F["Separate remaining c5 source and translation work"]
  E --> F
```

There are 74 scoped passes: 30 navigation/roadmap links, 27 prerequisites/composition edges and 17 bounded evidence extensions. The two open ordinals (88/89) concern cited organizer pointers for T50/T55. Their public reports assert ten organizer controls each. We did not read the target organizer ledger, authenticate target content, or treat either as a participant result. The narrow follow-up is to bind the exact released public calibration roster and anchor without opening private holdouts; if no authorized released roster is available, record that exact evidence gap and leave it open.

The previous passes and this one match all 322 ordinals once: 47 + 48 + 151 + 76. Including the earlier seven RT-12 rows gives 329 accounted relationships, with 327 scoped dispositions and two open, rather than an inferred completion from matching pair identities. This is adjacency-cohort accounting, not the full corpus c5 criterion; c3/c4 remain separate.

Examples: ordinals 104/105 name two archival accepted ADRs with distinct repository-profile scopes at the explicitly referenced commit, not a verdict on every merge or filesystem. Ordinals 472–474 distinguish MCP schema validation, locally rendered fragment availability and the assembled REAPI imports; none proves served upstream publication or that omitted external files were vendored.

## Independent check: exact REAPI import fixture

[The independent recount](ADJACENCY-FINAL-RESIDUAL-01/check.mjs) traverses the archived import graph from its source node rather than copying the producer count. It finds 8 direct imports, 14 other reachable files, 15 total source/descriptor identities and 23 deduplicated directed edges. It separately reads the three recorded omission statuses. Removing a reachable source, adding a duplicate edge and changing an omission to a successful exit refuse. The checker core ran with [the original JSON at the pinned tree](RT-00-REAPI-IMPORT-CLOSURE.md#reproduction); the full Git CLI adapter was not independently executed. This is an archived graph and metadata recount, not recompiling Protobuf, rerunning the omission jobs, or demonstrating source/snapshot completeness. No fresh measurements are made.

## Minimum c5 follow-up without another global scan

Registry `corpus-reconciliation/c5` asks that each outstanding discrepancy or inaccessible source be tied to its exact revision and affected claim, including translation, citation and upstream gaps. It does not require treating inaccessible material as recovered.

| Work | Starting evidence | Smallest useful next action |
| --- | --- | --- |
| External citations | [C5 ledger](RT-00-CORPUS-C5-LEDGER.md) and [historical backlog](RT-00-CITATION-HISTORICAL-BACKLOG.md) already index bound locations and prior acquisitions. | Use the 726 out-of-success-class URL rows at their dated checkpoint; group by exact destination/redirect plus claimed fragment and review only where the archival ledger lacks an authoritative citation disposition. Start with Zenodo release membership, historical StarExec listing, served licence text and Nanoda 0.4.17 API docs. Confirm authoritative content or record exact last attempt and downgraded claim, not a new HTTP census. |
| Bilingual technical parity | The [named concept discrepancies and later execution review](RT-00-BILINGUAL-EXECUTION-ASSURANCE.md) distinguish proposal text, accepted ADR-082/083 policy, and an already supplied English coverage matrix. | Freeze the remaining numbered EN/RU sections using existing structural correspondence; compare unreviewed substantive clauses and adjudicate specifically the known untranslated/missing passages, modality and evidence-disposition differences against their exact dated versions. Independent language sign-off belongs on these judgments where needed; no repeated table translation or formatting-only review. |
| Upstream completeness and provenance custody | [Omitted target replay](RT-00-OMITTED-SNAPSHOT-TARGETS.md) already ties 38 missing occurrences to exact source coordinates; [E archive recovery](RT-00-E-EXACT-SCAN-RECOVERY.md) now supplies the exact first archive and historical diagnostic replay; REAPI import closure is scoped as above. | Document intended versus actually copied boundaries per MCP/OCI/Alive2/REAPI snapshot, and decide the effect of still missing deployed MCP fragment, release membership and intentionally partial Alive2/source build material. For missing Scenario 32 original compatibility fixture and raw Lean job evidence, use the retained run and exact source IDs to seek authoritative logs or record unavailable plus affected claims. Do not redownload the recovered E archive or equate a successful clean replay with the original run. |
| Organizer citations | Two retained pointer-only rows (88/89). | Confirm a released public calibration roster against exact anchors or record explicit inability to verify without accessing withheld artifacts. |

No shared register, decision, implementation, or release status was changed.
