# RT-00 current research text affected by historical citation gaps

- **Study** `corpus-reconciliation` · criterion c5
- **Experiment** RT-00-CITATION-HISTORICAL-BACKLOG-01
- **Applicability revision** `e021792caf17a37c5006d9309cae531a00cdcd77`
- **Evidence** Historical transport observations and current Git source coordinates

The [latest citation delta](RT-00-CURRENT-CITATION-BACKLOG.md) located four
new transport failures. Older failures can still affect the current research
text after the original containing files move or change. The four historical
acquisitions cover different pinned trees, and their aggregate URL counts
therefore cannot describe the current exposure. This study joins the
acquisitions against every current rendered request URL and retains the
affected source coordinates. It helps LLMLang reviewers find the original
evidence boundary before reusing a claim or treating a previously failed route
as permanent.

```mermaid
flowchart LR
    L["Four dated acquisition ledgers"] --> V["Validate catalog digest, roster and historical Git coordinates"]
    P["Current pinned research tree"] --> C["Extract rendered request and exact source coordinates"]
    V --> J["Join by the identical request URL"]
    C --> J
    J --> A["Current affected text with dated acquisition result"]
    J --> B["Removed routes retained as historical evidence"]
```

The join preserves requested fragments and exact containing blob identities
on both sides, even though a HEAD request omits the fragment. The outcome
comes from the latest archived acquisition of that exact request URL. It is
an observation about acquisition at that time. The containing text and
its claim scope still come from the current pin.

## Results

| Latest archived disposition | Current request URLs | Current citation occurrences |
| --- | ---: | ---: |
| Reachable initial route | 590 | 1,442 |
| Transport failure | 678 | 1,094 |
| Redirect with destination outside this check | 37 | 63 |
| Missing response status | 1 | 2 |
| HEAD unsupported | 1 | 2 |
| Excluded request | 1 | 1 |
| No archived disposition | 0 | 0 |
| Total | 1,308 | 2,604 |

The parser covered 1,755 research Markdown and MDX files. All 1,308 request
URLs have a matching archive entry. The 718 requests without a successful
initial route cover 1,162 occurrences across 256 current documents. Among
the 718 URLs, 622 have at least one current citation coordinate that exactly
matches a cited path, blob, block line, link kind and fragment in their
selected historical acquisition. The other 96 URLs have current
coordinates that changed. They retain the same request identity and their
own current Git coordinates.

The four acquisitions contain 1,317 distinct request URLs in union. Nine
URLs disappeared from the current rendered catalog. Seven of those carry
a historical unsuccessful disposition and are preserved separately in the
backlog. Some have known exact source alternatives, including the five
pinned replacement sources in the [citation delta](RT-00-CURRENT-CITATION-BACKLOG.md#observations-and-affected-claims).
The older [source acquisition follow-up](RT-00-CORPUS-CITATION-REACHABILITY.md#observations)
likewise has separate outcomes for replaced paths, the unsupported Go HEAD
route and unrecovered documentation. Those recorded alternatives do not
change the latest archived result for the original request URL.

## Verification and remaining scope

The [protocol](CITATION-HISTORICAL-BACKLOG-01/protocol.json) fixed the
four archive inputs and observable controls before measurement. The
[checker](CITATION-HISTORICAL-BACKLOG-01/check.py) confirms every archive's
catalog digest and expected result roster. A separate Git tree listing
checks the source paths and blob identities. A set union independently checks
coverage against the categorized current rows. The checker refuses both a
changed containing blob and an omitted archive result. The two seeds produce
identical [backlogs](CITATION-HISTORICAL-BACKLOG-01/backlog.json) and
[summaries](CITATION-HISTORICAL-BACKLOG-01/summary.json). The table reports
categorical counts without inferred uncertainty or a timing metric.

Use Git 2.56.1, Python 3.12.14, markdown-it-py 4.0.0 and linkify-it-py 2.0.3.
The comparison runs offline against retained Git objects.

```sh
study=research/research-management/RT-00/CITATION-HISTORICAL-BACKLOG-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$out/backlog-$seed.json" \
    > "$out/summary-$seed.json" || exit 1
  cmp "$study/backlog.json" "$out/backlog-$seed.json" || exit 1
  cmp "$study/summary.json" "$out/summary-$seed.json" || exit 1
done
```

The coverage applies to the stated Markdown parser and the four archived
acquisitions. A fresh check would require the exact same URL to observe
changed transport, or pinned source bytes to verify a claimed replacement.
Raw HTML, external fragments and redirected bodies remain outside this
test. Translation parity, unresolved semantic cases and other upstream
coverage keep criterion c5 open. The diagram follows the two independent
input paths in the script. Hosted rendering was outside local verification.
