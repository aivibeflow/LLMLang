# RT-00 cumulative corpus discrepancy ledger

- **Study** `corpus-reconciliation/c5`
- **Protocol** [CORPUS-C5-LEDGER-01](CORPUS-C5-LEDGER-01/protocol.json)
- **Baseline** `51c6cc70fc15581d8652d68a9459fd76190bd47a`
- **Evidence** Historical receipt joins, current source checks and an offline citation catalog replay.

A historical citation, an archived measurement and a current claim can refer to different revisions. Reading the latest report alone can assign a historical observation to the wrong inputs or hide a formerly missing source. This audit joins the corpus reconciliation study's complete registered report list to its outstanding discrepancy records at a fixed baseline. It checks which reviewed evidence transfers to that baseline. It keeps the remaining obligations visible for deciding whether a claim can support later LLMLang design work.

The runner checks all 44 registered report paths, Git blobs and SHA-256 digests. The [review roster](CORPUS-C5-LEDGER-01/review.tsv) gives each report a reading boundary and an outstanding item or limit. The [joined ledger](CORPUS-C5-LEDGER-01/ledger.json) binds these readings to the files and gives targeted discrepancy rows their affected sources. The roster includes 17 relationship, eight citation, six inventory, four translation, four upstream, three attribution and two authority reports.

```mermaid
flowchart LR
    A["Pinned registry and Git tree"] --> B["44 registered reports and affected sources"]
    A --> C["Markdown citation coordinates"]
    C --> D["Four dated acquisition ledgers"]
    D --> E["Archived route outcomes and unobserved requests"]
    B --> F["Exact section, artifact and upstream comparisons"]
    E --> G["Outstanding gaps and bounded findings"]
    F --> G
```

The citations branch reconstructs occurrence coordinates and attaches the latest retained observation for each exact request URL. The other branch checks section bytes, artifact identities and retained source presence. A matching source blob preserves the evidence for the cited text. The interpretation of that evidence still depends on its recorded scope.

## Citation acquisition and historical attribution

For 1,896 tracked research Markdown and MDX documents, the maintained renderer profile reconstructs 1,316 web request URLs and 2,613 citation occurrences. Several occurrences may issue the same request, and fragments travel with the occurrences. The previous four acquisition ledgers cover 1,317 distinct URLs across older trees. Eight baseline URLs have no acquisition observation in that archive set. Of nine older URLs absent from the new catalog, seven had no successful initial response. The join preserves those seven as historical gaps.

| Latest archived request disposition | Baseline URLs | Baseline occurrences |
| --- | ---: | ---: |
| Reachable on initial route | 590 | 1,443 |
| Redirect | 37 | 63 |
| Transport error | 678 | 1,094 |
| HTTP method unsupported | 1 | 2 |
| Missing response | 1 | 2 |
| Excluded by probe policy | 1 | 1 |
| Never observed within the four ledgers | 8 | 8 |
| **Total** | **1,316** | **2,613** |

There are 726 URLs outside the successful initial-route class, with 1,170 occurrences in 262 documents. Of those URLs, 622 retain at least one exact historical citation coordinate. A successful initial request establishes the dated probe outcome. The report leaves destination contents, redirects, served anchors and present service behavior to separately scoped checks. The [summary](CORPUS-C5-LEDGER-01/citations-summary.json) and [complete gap coordinates](CORPUS-C5-LEDGER-01/citations.json.gz) preserve the archive dates, source paths, Git blobs, source excerpts and fragments. A changed containing blob and a removed acquisition row are both rejected by the replay's negative controls.

All eight new request URLs point to exact Git revisions of this repository. The ledger resolves all eight tracked local Git blobs separately and retains the surrounding report text. The original four request gaps singled out in r39 still have archived transport-error status. The [benchmark submission report](../../formal-verification/RT-33/RT-33-SMT-LIB-SUBMISSIONS-SUDOKU.md) can cite its retained source files and verbatim licence metadata. Zenodo release membership, the historical StarExec listing and the served Creative Commons text still require their own sources. The [affine checker report](../../formal-verification/RT-33/RT-33-SMT-KERNEL-EXPORT-RECHECK.md) retains its exact checker identity. The served Nanoda 0.4.17 API documentation and source-to-binary correspondence are separate outstanding checks. The scope remains exact repository-source attribution for those claims.

The earlier [E attribution report](RT-00-ATTRIBUTION-DISCREPANCY.md#link-scan-attribution) separated four historical scan candidates. Joining exact artifact ID, run ID and SHA-256 from the later [connector receipt](CITATION-ACTIONS-ARCHIVE-BYTES-01/connector-observations.json) reconciles three of the four prior download gaps with observed exact ZIP acquisition.

| Reported occurrences | Scan revision | Run | Artifact | Joined archive evidence |
| ---: | --- | ---: | ---: | --- |
| 2,890 | `9b780f67` | 44941928320 | 14722285577 | Prior metadata and attempted acquisition only |
| 2,891 | `94f459d4` | 44942627405 | 14721939022 | Later observed exact ZIP |
| 2,891 | `3643ea09` | 44942704138 | 14721739745 | Later observed exact ZIP |
| 3,142 | `1e20da50` | 44951564661 | 14725687794 | Later observed exact ZIP |

The repository preserves verified connector receipts. This audit did not obtain the missing first ZIP, replay the per-occurrence scan classifications or obtain workflow job logs. The [affected E document](RT-00-E-GLOBAL-LINK-AND-ANCHOR-AUDIT-2026-11-21.md) is linked with its baseline blob. The [Scenario 32 claim](../../formal-verification/RT-07/RESEARCH-SCENARIO-32-CANONICAL-TYPED-RELATIONAL-QUERY-IR.md) is unchanged from the r37 applicability revision. Its exact historical source evidence still distinguishes the 27-case and 30-case Python cohorts and the Lean version-1 and version-2 decoder runs. The original external compatibility fixture and log and the raw Lean job logs remain unavailable. This audit does not constitute a new execution of those experiments.

The [subsequent first E scan recovery](RT-00-E-EXACT-SCAN-RECOVERY.md) obtained artifact 14722285577 and the material job log lines, and independently replayed its error and exclusion diagnostics on the exact historical tree.

## Translation and upstream coverage

All 16 named concept section comparisons retained the previous section bytes or the previous absence of a heading in both editions. Sections 3.4, 5.1, 18A.1, 18A.4 and 18A.9 keep the results of the [bilingual parity review](RT-00-BILINGUAL-COMPANION-PARITY-2026-12-18.md). These results include one untranslated section, one evidence-disposition distinction, two modality differences and one missing Russian section about explicit conditional-proof assumptions. Within the separately reviewed sections 14 through 17, eight readings are aligned, section 15 is structural and sections 15.1 and 15.2 retain obligation strength differences. The ledger records line ranges and SHA-256 digests for both [English](../../language-design/RT-01/LLMLang-CONCEPT.md) and [Russian](../../language-design/RT-01/LLMLang-CONCEPT.ru.md) sources. It separates these older candidate statements from the [current companion notes](RT-00-COMPANION-ARCHITECTURE.md). The former missing English coverage matrix has a [published counterpart](../../formal-verification/VERIFICATION-COVERAGE.md) with the 15 plus seven historical comparison rows. Independent language sign-off and evaluation of newer implementation evidence are separate from that bounded translation review.

All 38 [previously recorded missing relative destinations](RT-00-OMITTED-SNAPSHOT-TARGETS.md#coverage-and-affected-claims) have unchanged containing Git blobs and absent local targets at baseline. The 32 OCI occurrences and six Alive2 occurrences resolve to 13 distinct historical upstream Git blobs across the two pins. The row retains the exact referring file, line, target, fragment and upstream revision. The Alive2 reference snapshot remains a README-only source boundary for the observations in that study. The [RT-13 comparison](../../compiler-and-translation/RT-13/RT-13-ALIVE2-VELLVM-COVERAGE-2026-11-24.md) used its separately recorded build revision.

Both local source blobs of the [MCP renderer check](RT-00-PINNED-SNAPSHOT-ROUTES-2026-11-25.md) remain exact. Its transport page requests `#meta`, while the pinned target uses `_meta`. Pinned GitHub HTML and the independent local checker agree on the distinction. The official deployment route did not return an origin response in the archived observation. Hosted anchor behavior remains open. The named cases establish applicability of selected omissions and source claims. Completeness of all copied upstream proof or build resources requires a separately defined import and evidence boundary.

## Outstanding work

The original strong relationship population has 138 scoped dispositions. The [r43 adjacency receipt](LANGUAGE-ADJACENCY-01/evidence.json) leaves 369 of the original 494 adjacency-only ordinals after the 83 scenario, 18 Toolchain and 24 language-design readings. The runner recomputes that partition and retains exact outstanding ordinals, including 445, the one eligible deferred language pair. The original strong-queue receipt separately identifies unbound source blocks and unresolved endpoints.

Criterion c5 stays open. It still needs the remaining adjacency readings and independent bilingual review outside the named sections, acquisition or explicit evidence disposition for unresolved cited content, and a complete boundary for omitted upstream evidence. Current findings offer reproducible claim coordinates and precise next checks. The later recovery accounts for the first exact scan archive and material job log lines. Publication membership still requires an authoritative release manifest. This ledger supports bounded use of the retained claims and changes no LLMLang semantics or policy.

## Reproduction

Run from a full repository checkout with the named Git objects and the historical runners available. The replay used Python 3.12.14, Git 2.56.1, markdown-it-py 4.0.0 and linkify-it-py 2.0.3. It makes no network requests. Compare decompressed citation bytes for cross-version gzip interoperability.

```sh
study=research/research-management/RT-00/CORPUS-C5-LEDGER-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$study/check.py" "$out"
cmp "$study/ledger.json" "$out/ledger.json"
cmp "$study/citations-summary.json" "$out/citations-summary.json"
cmp <(gzip -dc "$study/citations.json.gz") <(gzip -dc "$out/citations.json.gz")
```

The diagram's paths and labels were checked in source. Hosted diagram rendering, external acquisition and new experimental measurements were outside the replay.
