# RT-00 c5 residual sources: public acquisition, translation and custody

**Study:** `corpus-reconciliation/c5` · **Status:** Partial · **Applicability tree:** `153976c60f209f761da543f3a8b7e3e3760287f9` · **Protocol:** [publication before current source checks](C5-RESIDUAL-ABRIDGED-01/protocol.json) at `98198622d6bec6c0ad212fa68d120c0efd6d1190` · **Public checks:** 2026-12-20 UTC.

This is a targeted follow-up to the [c5 handoff](RT-00-FINAL-RESIDUAL-C5-HANDOFF.md) and [cumulative discrepancy ledger](RT-00-CORPUS-C5-LEDGER.md). The [receipt](C5-RESIDUAL-ABRIDGED-01/evidence.json) records paths, revision roles, affected claim coordinates and dispositions without rewriting historic observations. No global citation census was repeated.

```mermaid
flowchart LR
  H["Historical source and claim coordinate"] --> C["Current public acquisition or scoped refusal"]
  C --> P["Confirmed text or retained evidence gap"]
  H --> B["Pinned bilingual and upstream checks"]
  B --> P
  P --> F["What remains open, without changing past results"]
```

## Public citations and the MCP route

- [Zenodo record 11061097](https://zenodo.org/records/11061097) supplies first-party release metadata for the 2024.04.23 non-incremental archive; the [SMT-LIB benchmark page](https://smt-lib.org/benchmarks.shtml) also confirms its release route and names StarExec for historical releases. Neither supplies the three exact Sudoku submission members and bytes in this acquisition. The community link and exact StarExec listing were unreadable through the tool. The selected submissions retain their existing exact Git provenance, not a release-membership claim.
- The [official CC BY 4.0 deed](https://creativecommons.org/licenses/by/4.0/) is now readable. Its existence and general terms are distinct from the exact licence notices in the source files, already recorded by the submission report.
- The exact [Nanoda source manifest at 4c544ed4](https://github.com/ammkrn/nanoda_lib/blob/4c544ed4099c8227f07d5de77ad1e69fb0740a27/Cargo.toml) declares version 0.4.17. The archived proof run retains its checker binary identity. The exact docs.rs API route did not return content through the search tool, and a version string does not connect the archived binary to this source revision.
- The live official [MCP Transport Markdown](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports.md) at line 42 links to `#_meta`, and the [Overview Markdown](https://modelcontextprotocol.io/specification/2026-07-28/basic/index.md) references and declares the `_meta` section at lines 175 and 289. The old pinned source requested `#meta`. Record the current deployed document link separately; it does not establish the historical HTML ID or prove that the historical fragment is now an alias.

The [archived URL dispositions](CORPUS-C5-LEDGER-01/citations-summary.json) still describe 1,316 requests, of which 726 were not successful initial responses, with 1,170 affected occurrences in 262 documents and 622 gaps tied to exact historical coordinates. Keep the [existing occurrence ledger](CORPUS-C5-LEDGER-01/citations.json.gz) (blob `d9ae0918b230a5ad5f573ef57088994f14071a04`) rather than erasing those points or treating reachable text as a source-level proof. The four targeted citation checks above do not assess served text, redirects and fragments for that full cohort.

## Upstream scope and recovered original Lean logs

The independent tally confirms the retained 38 OCI/Alive2 omissions (32 and 6) refer to 13 distinct pinned upstream target blobs, not to files copied locally. REAPI's 14-import assembled fixture remains separate from the intentionally partial snapshot. No new upstream source file was installed. Exact target and fragment bytes are useful for claim attribution within the bounded fixture, not full deployment or archive completeness.

The connector returned both original Scenario 32 Lean job logs: [run 44180154227, job 134382013245](https://github.com/aivibeflow/LLMLang/actions/runs/44180154227/job/134382013245) and [run 44185102839, job 134399556362](https://github.com/aivibeflow/LLMLang/actions/runs/44185102839/job/134399556362). The [selected original lines](C5-RESIDUAL-ABRIDGED-01/lean-excerpts.json) bind successful builds, the exact `lake env lean --run Main.lean` command and Lean 4.34.0 to checkout `121612be` (decoder /1) and `7f63cff6` (decoder /2), respectively. The second explicitly rejects /1 and reports the factor-binding tests passed. This updates custody for the Lean logs, not the original Python compatibility fixture or the original 27-test transcript. There is no retained public route to that original local fixture in the attribution packet. The first E archive and scanner lines were [already recovered](RT-00-E-EXACT-SCAN-RECOVERY.md); we did not download them again.

## Technical translation and access boundary

An independent structural comparison finds all 85 shared numbered sections/stages, only English §18A.9 unpaired, and exact English prose in both §3.4 blocks. Compared with the previous paired concept blobs, the only English numbered body change is §12.4 (the ADR-082/083 updates); the Russian architecture note is in the preamble, not a numbered-body edit. A reader must not infer equal line correspondence or independent stylistic sign-off. The exact seven known clause differences are recorded with ranges in the receipt: localization (§3.4), unsupported-evidence disposition and consumer strength (§5.1), TCB and transformation wording (§§15.1/15.2), canonical algorithm/compositional modality (§§18A.1/18A.4), and the absent conditional-proof section (§18A.9). The shared two proof obligations are not contradicted. The current architecture references and the existing coverage matrix companion are pinned separately, not counted as accepted translations.

For the T50 and T55 rows (88, 89), the repository returns the exact target blob and only its first heading, which identifies the path as an organizer answer key. The [two public reports](../../language-design/RT-01/RT-01-T50-ORGANIZER-CONTROLS.md) and [the other linked report](../../language-design/RT-01/RT-01-T55-ORGANIZER-CONTROLS.md) give the exact links and claim ten public controls each. No answer key body, hidden rows or archive inputs were accessed or copied. This records the technical access disposition for both open pointers, not verification that the cited rows are all publicly released or that their results reproduce.

## Reproduction and remaining scope

The [independent checker](C5-RESIDUAL-ABRIDGED-01/check.mjs) reconstructs the bilingual heading delta, cross-checks the archived citation disposition arithmetic and the OCI/Alive2 target roster, then checks each Lean log's schema, checkout and command. A duplicate concept heading, an omitted citation disposition and a swapped decoder schema are all refused. Its core ran on exact pinned connector JSON/text and archived log excerpts; the full-history Node/Git adapter was not separately run. It does not attempt to infer human review or raw hosted fragment behavior.

**c5 remains open.** The previous occurrence archive locates the 726 URL gaps but does not complete current external-body/redirect/fragment dispositions for all affected claims. Remaining exact evidence boundaries include release membership for the three Sudoku submissions, versioned API docs and original source-to-binary lineage, historical MCP HTML alias behavior, original Python fixture custody, and the organizer rows' content. Broader bilingual technical equivalence outside the explicitly read clauses and independent language sign-off are not complete. No old evidence was overwritten and no currently inaccessible source is silently promoted.
