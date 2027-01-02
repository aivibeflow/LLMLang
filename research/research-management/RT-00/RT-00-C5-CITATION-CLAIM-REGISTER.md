# RT-00 c5: frozen citation gaps and affected passages

**Study:** `corpus-reconciliation/c5`. **Disposition:** registration complete for the frozen citation cohort; scoped c5 candidate for independent sign-off, not a registry change. **Protocol:** [exact prior registration](C5-CITATION-CLAIMS-01/protocol.json), commit `7c1cd26140b74c8b16795df3fd2cefbb36e0e559`.

The criterion says to **record** each outstanding discrepancy or inaccessible source against its revision and affected claims. It does not require restoring each inaccessible body or repairing every citation before recording is complete. A scoped absence or coverage boundary is a result. Conversely, mere reachability, a redirect, or two equal blobs are not proof of a scientific claim. We do not extend this review to new references introduced outside the frozen cohort.

## Findings

The [claim-passage overlay](C5-CITATION-CLAIMS-01/claims.json) joins all 726 non-reachable-initial-response normalized requests from [the archived backlog](CORPUS-C5-LEDGER-01/citations.json.gz) to all 1,170 distinct rendered occurrence coordinates in 262 exact Markdown blobs at `51c6cc70fc15581d8652d68a9459fd76190bd47a`. Preserve the original request URL grouping and each occurrence's fragment. Every row gives the revision-relative Git path/blob, span start and end, preceding heading anchor, conservative local context category, raw source witness and historical coordinate status. The anchor identifies affected local text, not remote semantic support. Context categories: 683 prose/headings, 248 reference-section citations, 88 list entries, 85 comparison/inventory rows, 66 evidence/reproduction contexts. Raw comparison found 1,145 literals in their local passage and 25 in local reference definitions matched to the archived rendered coordinate. There were zero missing local coordinates. The independently recomputed incidence contains no duplicate normalized URL or occurrence identity to discard.

At the observation checkpoint there were 678 transport errors, 37 redirects, eight never observed, and one each excluded, HEAD unsupported, or missing response. Current-reference status refers to presence **in the pinned Git corpus**, not live destination status. There are 1,022 unchanged dated occurrences, 140 changed/new occurrences against already-observed URLs and eight unobserved occurrences. The seven historical-only gaps retain their older request revision and exact occurrence records in the archive; report them separately, not as broken current references. The eight never-observed requests in the frozen corpus are pinned repository URLs, with target identity already recorded in the [cumulative ledger](RT-00-CORPUS-C5-LEDGER.md); a Git object is not an HTTP result.

An independent pinned tree comparison at `153976c60f209f761da543f3a8b7e3e3760287f9` found 260 unchanged containing documents. The other two, RT-33 Self-hosted SMT (lines 26, 30, 31) and RT-38 seL4 X64 end-to-end (line 11), have six affected citation occurrences on four exact source lines. All four passages are unchanged at the same line range. Their edits added local links and preserved the multiset of raw HTTP(S) tokens. This re-establishes applicability for **these 262 documents only**, not a new census of the larger tree.

The [targeted disposition overlay](C5-CITATION-CLAIMS-01/targeted-dispositions.json) is separate from the historical receipt. The archived redirect and transport labels are **not** assertions that a current reference is stale. The [targeted source review](RT-00-C5-RESIDUAL-SOURCE-REVIEW.md) remains authoritative for observed later dispositions: the CC-BY deed is now readable but its separately cited legalcode route was not rechecked here; StarExec and the SMT-LIB Zenodo community route remain unconfirmed at the exact request, and three Sudoku member-to-release matches are not established; exact Nanoda API and binary lineage remain unresolved. The old MCP fragment spelling is a confirmed mismatch in a pinned historical context; deployed Markdown now uses the corrected spelling, while historical HTML alias behavior is not observed. No other request has been promoted to stale, reachable, or authoritative by this offline review.

## Other known c5 residual cohorts

| Cohort | Recorded scope | Evidence boundary that remains |
|---|---|---|
| Technical discrepancies and private boundaries | The [semantic handoff](RT-00-FINAL-RESIDUAL-C5-HANDOFF.md) plus tranches accounts for all 329 original contextual rows: 327 scoped passes and the exact T50/T55 positions 88 and 89 as open, with public claim and target identity. | Organizer contents were not inspected. Tracking the inaccessible subject is not release/reproduction of those controls. |
| EN/RU concept and other companions | The [cumulative ledger](RT-00-CORPUS-C5-LEDGER.md) and [current source report](RT-00-C5-RESIDUAL-SOURCE-REVIEW.md) pin differences and their exact sections, including §3.4, §5.1, §§15.1/15.2, §§18A.1/18A.4 and missing §18A.9, plus the §12.4 delta. | Independent full stylistic or technical language equivalence outside audited passages is absent; no blanket translation approval. |
| External snapshot breadth | The [omitted target report](RT-00-OMITTED-SNAPSHOT-TARGETS.md) pins 38 OCI/Alive2 missing occurrences to 13 upstream exact targets. The [REAPI check](RT-00-REAPI-IMPORT-CLOSURE.md) distinguishes the bounded assembled import graph from the incomplete snapshot. The [historical route report](RT-00-PINNED-SNAPSHOT-ROUTES-2026-11-25.md) and updated MCP source review retain the exact fragment observation/no-alias boundary. | Upstream references were not installed or promoted to verified deployment behavior. |
| Archived experiment identity | The [E archive recovery](RT-00-E-EXACT-SCAN-RECOVERY.md) and [Scenario 32 Lean logs](C5-RESIDUAL-ABRIDGED-01/lean-excerpts.json) now account for the recovered bytes. [Attribution](RT-00-ATTRIBUTION-DISCREPANCY.md) keeps the original Scenario 32 Python fixture/transcript open at the exact report claim; [RT-12 adjacency](RT-00-RT12-ADJACENCY.md) records the historical scale producer ambiguity separately. | Neither a replacement program nor an executable current version supplies missing original raw custody. |

## Independent check and candidate verdict

From a checkout containing the pinned history use:

```sh
P=research/research-management/RT-00/C5-CITATION-CLAIMS-01
python "$P/register.py" . "$P/../CORPUS-C5-LEDGER-01/citations.json.gz"
python "$P/audit.py" "$P/../CORPUS-C5-LEDGER-01/citations.json.gz" "$P/claims.json"
```

The registration computation ran against a read-only Git object database with separately acquired exact bytes for four unavailable old/new source blobs. The independent checker reconstituted the full occurrence incidence directly from the gzip and compared it with the overlay, returning `{"requests":726,"occurrences":1170,"historical_only":7}`. It does not infer that link destinations are semantically correct. Omission, duplicate coordinate, flattened fragment and transport-to-reachable promotion were rejected. No contemporary external URL was re-fetched and no local protected source was opened.

**Scoped candidate:** the documented, frozen discrepancy-register criterion can be marked met after independent sign-off on whether the above retained cohorts exhaust the known c5 reconciliation inventory. The criterion does not close any listed scientific, acquisition, translation or snapshot limitations, and supplies no blanket guarantee for later repository additions. The separately registered `corpus-claim-evidence/c3` and `/c4` still require claim-level support/evidence audits. This branch does not edit the registry.

```research-verdict
{
  "study": "corpus-reconciliation",
  "criterion": "c5",
  "protocol": {
    "commit": "7c1cd26140b74c8b16795df3fd2cefbb36e0e559",
    "path": "research/research-management/RT-00/C5-CITATION-CLAIMS-01/protocol.json"
  },
  "observations": [
    "research/research-management/RT-00/C5-CITATION-CLAIMS-01/claims.json",
    "research/research-management/RT-00/C5-CITATION-CLAIMS-01/targeted-dispositions.json"
  ],
  "independent_check": "research/research-management/RT-00/C5-CITATION-CLAIMS-01/audit.py",
  "outcome": "At the pinned boundary the known discrepancies are exhaustively recorded. The independent audit reconstructed all 726 frozen citation-gap requests, 1,170 affected local occurrences and seven historical-only gaps; the scoped supporting reports record the other named translation, upstream, custody and access discrepancies.",
  "limitations": "Recording the named frozen gaps is not recovery, repair, live destination validation, full translation equivalence, or scientific validation. Protected organizer contents were not inspected. This verdict does not close the separate corpus-claim-evidence requirements."
}
```
