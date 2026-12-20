# RT-00 external citation backlog at the integrated research checkpoint

- **Study** `corpus-reconciliation` · criterion c5
- **Experiment** RT-00-CURRENT-CITATION-BACKLOG-01
- **Applicability revision** `483a4ab718fda7327cca3f417e373c83caf65a1a`
- **Decision status** Source availability and attribution observations

The [previous verification citation audit](RT-00-VERIFICATION-CITATION-DELTA.md)
ends at `e80332e5c07acb492cf51fe142cb7d6bda26ba95`. A link added since that
checkpoint can locate an exact primary source, point to a mutable report, or
merely cite a publication that this executor cannot reach. The
[preregistered comparison](CURRENT-CITATION-BACKLOG-01/protocol.json)
identifies each new destination and its affected source text. LLMLang can
then preserve the evidence for a claim without treating acquisition of a
citation as verification of the claim.

The same pinned Markdown parser reads both trees. It groups HTTP and HTTPS
links and images by request URL, preserves fragments as occurrence metadata,
and records each containing block's start line. A public HEAD request observes
only the initial route. The checker separately reads the affected Markdown
through Git and recomputes its Git blob identity from the bytes. This checks
the source coordinate independently of the parser, while extraction coverage
still depends on the parser.

```mermaid
flowchart LR
    P["Two immutable research trees"] --> C["Rendered citation inventories"]
    C --> D["Compare distinct request URLs"]
    D --> N["Observe new destinations without redirects"]
    D --> O["Reconcile removed destinations against prior replacements"]
    P --> G["Independently recover affected Git source blocks"]
    N --> L["Ledger binds request, disposition and affected text"]
    O --> L
    G --> L
```

The graph separates transient route observations, previously acquired source
bytes, and the exact LLMLang research text that cites them. These three inputs
can change independently.

## Observations and affected claims

| Metric | Earlier pin | Applicability pin |
| --- | ---: | ---: |
| Research Markdown and MDX files | 1,512 | 1,748 |
| Distinct request targets | 1,254 | 1,308 |
| Rendered citation occurrences | 2,535 | 2,604 |

The snapshots share 1,249 request identities. The new 59 targets account for
73 occurrences. Five removed targets account for five historical occurrences.
The source provenance check read 33 distinct containing blobs covering the
new and removed citations. The public HEAD window ran from
`2026-12-20T02:27:29Z` through `2026-12-20T02:28:02Z`. Of the 59 new
destinations, 55 returned HTTP 200 and four had curl exit 56 with HTTP
code 0. Code 0 is curl's indication that no origin HTTP response was recorded.
Counts are categorical and the table preserves both URL and occurrence
denominators.

| Unavailable destination in this observation | Affected claim and retained evidence | Remaining check |
| --- | --- | --- |
| Zenodo SMT-LIB community | The benchmark submission study cites Zenodo for official releases since 2023. Its pinned SMT-LIB project page identifies the repository, and the three examined submissions retain exact Git provenance. | Acquire an official release manifest and check membership of those exact submissions before asserting inclusion. |
| StarExec historical releases | The same study cites StarExec as the historical release route. Its observed submission files are separately available in Git. | Acquire the historical release listing separately and match the exact paths and bytes. |
| Creative Commons BY 4.0 overview | The same study records the three upstream files' verbatim licence metadata. | The remote overview's served text was unavailable in this experiment. The file metadata establishes the recorded notice. |
| Nanoda 0.4.17 API documentation | The affine proof replay retains the exact checker executable identity and replay observations. | The served API documentation remains unchecked. That document would supplement source attribution and would not establish source-to-binary correspondence. |

See the [Sudoku submission source record](../../formal-verification/RT-33/RT-33-SMT-LIB-SUBMISSIONS-SUDOKU.md)
and the [affine proof replay](../../formal-verification/RT-33/RT-33-SMT-KERNEL-EXPORT-RECHECK.md)
for the experiments and broader gates. The [evidence ledger](CURRENT-CITATION-BACKLOG-01/evidence.json)
retains the exact URL, fragment, source path, blob and block excerpt for each
of these four failures and the other new or removed targets.

The five removed citations are the hosted cvc5 proof, CPC and Alethe pages,
the SMTCoq site and the seL4 hardware page. The older audit acquired specific
replacement source blobs. All five replacement URLs
appear in the rendered current tree. The current check preserves their exact
occurrences and the identities of the historically acquired source bytes. See the
[older source ledger](CITATION-VERIFICATION-DELTA-01/sources.json).

## Reproduction and open scope

Use Git 2.56.1, CPython 3.12.14, markdown-it-py 4.0.0 and linkify-it-py
2.0.3. The [runner](CURRENT-CITATION-BACKLOG-01/check.py) reconstructs the
[exact probe input](CURRENT-CITATION-BACKLOG-01/catalog.json) and checks the
[archived acquisition](CURRENT-CITATION-BACKLOG-01/heads.ndjson).
Two seeds use the same archived acquisition. The checker rejects an omitted
HEAD result and an altered containing blob. A separate network rerun would
record a new observation.

```sh
study=research/research-management/RT-00/CURRENT-CITATION-BACKLOG-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$out/catalog-$seed.json" \
    --observations "$study/heads.ndjson" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/catalog.json" "$out/catalog-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

To make a fresh acquisition, pass a newly generated catalog to the
[earlier HEAD probe](CORPUS-CITATION-REACHABILITY-01/probe.py) with a distinct
output path and curl 8.14.1. Preserve temporal provenance. External
fragment rendering, HTTP bodies and the 1,249 shared request routes were
outside the new network measurement. Criterion c5 remains open for those
older inaccessible sources, other upstream coverage, translation and
unresolved semantic discrepancies. No architecture decision follows from
the observed network routes. The diagram was compared with the checker.
Hosted diagram rendering was not exercised.
