# RT-00 claim audit: RT-35 function discovery and binding

- **Registry study:** `corpus-claim-evidence/c3,c4`
- **Cohort:** All 17 direct Markdown reports in RT-35 at `696c0a627d794b880b86c4d693e190baf183d789`, regardless of structural warnings. The [protocol](RT35-CLAIM-AUDIT-01/preregister.json) preceded measurement at `6de16ccecab104794df56cb0bf007fe836156ec4`.
- **Outcome:** 41 material claim groups with exact path/blob, line interval, evidence class, check, limitation, falsifier and affected requirement or ADR. No architecture decision or corpus-wide closure.

| Check | Observation | Limit |
| --- | --- | --- |
| Ranking versus binding | Reconstructed all 8,640 context × channel × cutoff outcomes from pinned ranks and a separate position-based resolver. The 36 contexts reuse six synthetic families, and 72 cards contain 66 exact artifacts. Hybrid cutoff 3 to 5 raises hits from 28 to 35 and false uniqueness from 17 to 20. Full agreement begins at k=42, 47, 39, 8 and 27 for structured, lexical, single vector, multi-aspect and hybrid. Lexical k=39 has all 48 confirmed pairs but one unresolved alternative remains unseen until k=47. | The verdict does not call producer compatibility/selection functions but shares the corpus and ranker. No cutoff generalizes to deployment. |
| Compatibility and authority | Recomputed 2,187 ternary compatibility cases (1 compatible, 2,059 excluded, 127 unknown). Matched all 384 response coordinates, 180 resolution coordinates and 108 query-provenance cases. Allowed empty projections are not refusals; stale or incomplete evidence remains pending. | Policy/proof responses are inputs. No production authentication, side-channel or automatic binding behavior is established. |
| Active ranking context | Fresh SQLite FTS5 runs crossed both insertion orders, four archive cases and two collection layouts. All 16 rankings and 32 scores match an independent BM25 calculation and archived results. Parse skew reverses top-one in the shared FTS table while scoped IDs do not change. Dedicated order and scores are invariant. | Equal-length ASCII data and one fixed query; no usefulness, update cost or timing finding. |
| Local generation and scale | Recounted 35 archived generation scenarios: full-key protocol gives ten exact and 18 refusals; the seven split-publication controls give five incomplete outcomes despite readiness. Across 60 reference contexts, recomputed 540 archived shortlist results: combined k=8 yields 2/4/4 false uniques at 64/512/4,096 rows despite 18/20 confirmed pairs at each size. | Archived results; no fresh crash, durability, concurrency or scale timing exercise. |
| Invocation and providers | Recalculated all 36 archived offset results, +11 for original/retained and +17 for current. Archived provider tiers show 42 initially, tie 43/42 after the contract edit, provisional exact 41 below required 42, and exact 44 after correction. The nine adapter cells contain six publications and three holds. | No fresh invocation or adopted automatic policy. The research adapter chooses an explicit authoring action; publication does not show that the old scope had a unique winner. Prior Q3 target-order review is retained, not counted as new execution. |

## Reproduce and inspect

The [claim ledger](RT35-CLAIM-AUDIT-01/claims.json) includes 11 fresh finite/SQLite groups, seven archive recalculations, 12 scoped archived observations, two retained prior reviews, six proposal/existing-scope groups and three open capabilities. An archived or proposal classification is not executable proof.

The [checker](RT35-CLAIM-AUDIT-01/check.py) verifies exact Git blob identities and source coordinates and then reads the original observation rows. It writes no files and calls no remote service. CPython 3.12.16 and SQLite 3.55.0 produced identical [receipts](RT35-CLAIM-AUDIT-01/evidence.json) under seeds 37 and 91. Wrong source coordinate, fabricated evidence promotion, duplicate attempt, foreign projection and stale binding controls all refused.

```sh
d=research/research-management/RT-00/RT35-CLAIM-AUDIT-01
PYTHONHASHSEED=37 PYTHONDONTWRITEBYTECODE=1 python3 -B "$d/check.py" . "$d/claims.json"
```

Run from a checkout matching the frozen RT-35 and prototype source bytes. The bounded evidence informs [LL-003](../../../PLAN.md#ll-003--specify-contract-based-analogue-discovery-and-substitution) and [provider selection](../registry/stage-6.json) under the existing exact invocation and target-profile boundaries (ADR-020/036). It does not select a ranker or establish a maintained automatic bind. The rest of the pinned corpus and unperformed independent reproductions remain open under c3/c4.
