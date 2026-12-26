# RT-00 GitHub Actions artifact citation provenance

- **Study** `corpus-reconciliation` · criterion c5
- **Experiment** RT-00-CITATION-ACTIONS-ARTIFACTS-01
- **Applicability revision** `e021792caf17a37c5006d9309cae531a00cdcd77`
- **Evidence** Read-only GitHub REST metadata and exact current citation coordinates

The [historical citation backlog](RT-00-CITATION-HISTORICAL-BACKLOG.md)
retains 37 initial redirects. Thirty-one occur on URLs that name both a
GitHub Actions run and an artifact. This study asks whether the exact
records remain visible and whether their metadata agrees with the cited
run and its head. A recoverable origin lets LLMLang reviewers distinguish
a link to a specific executable observation from a generic pointer to a
workflow that may have run many times.

The [protocol](CITATION-ACTIONS-ARTIFACTS-01/protocol.json) fixes the redirect
cohort before acquisition. Every URL has the exact public
`owner/repository/actions/runs/{run}/artifacts/{artifact}` path. We check
the current containing blob through Git and query artifact metadata by ID.
A second REST endpoint obtains metadata for the cited run independently
of the artifact. The two responses must agree on run ID and head commit
when both supply them. The status, timestamps, names and available
digest fields are retained as structured projections.

```mermaid
flowchart LR
    L["Pinned citation and historical redirect"] --> A["Exact artifact metadata lookup"]
    L --> R["Exact workflow run lookup"]
    L --> C["Check current Git source coordinates"]
    A --> J["Compare artifact ID, run ID and head commit"]
    R --> J
    J --> E["Retain metadata-backed provenance"]
    C --> E
    E --> F["Archive bytes require separate retrieval and digest check"]
```

The graph separates current research text, the run that produced the
named artifact, and the underlying archive that would support an
independent replay.

## Results

| Check | Outcome |
| --- | --- |
| Current citation coverage | 31 artifact URLs, 55 occurrences, 24 containing documents |
| Artifact metadata visibility | 31 of 31 visible, listed as unexpired, and exposing a digest |
| Cited run visibility | 26 of 26 unique runs visible and reporting success |
| Artifact-to-run correspondence | 31 of 31 artifact records match the cited run ID and the separately observed run head |
| Identity controls | Changing the artifact ID or the associated run ID causes refusal |

The observation window was `2026-12-20T02:36:18Z` through
`2026-12-20T02:36:24Z`. The metadata is a dated observation. It
strengthens the origin and head attribution of citations including
[RT-06 scoped binding](../../semantic-representation/RT-06/RT-06-SCOPED-BINDING-READ-DEPENDENCIES.md),
[RT-13 LLVM preservation](../../compiler-and-translation/RT-13/LLVM-PRESERVATION-REPRODUCTION.md),
and [RT-26 cancellation accounting](../../runtime-and-systems/RT-26/RT-26-CANCELLATION-ACCOUNTING.md).
The [evidence](CITATION-ACTIONS-ARTIFACTS-01/evidence.json) records every
affected path, source block and associated exact visible record. The
recorded success is a workflow status. Reproduction of a claim still
depends on the relevant job, archived content and research checks.

Use Git and Python 3.12.14 to replay the [observations](CITATION-ACTIONS-ARTIFACTS-01/observations.json)
with the [checker](CITATION-ACTIONS-ARTIFACTS-01/check.py). The acquisitions
used GitHub CLI 2.46.0. Both hash seeds produced identical output. The
protocol retains the executor commit used for the observation and the
published commit carrying the same citation ledger bytes. Reproduction
resolves the published commit and checks the ledger SHA-256.

```sh
study=research/research-management/RT-00/CITATION-ACTIONS-ARTIFACTS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$study/observations.json" \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

For a new observation, supply a different receipt path with `--observe`.
The fresh metadata records a new temporal window. A 404 would mean the
artifact record was unavailable on the observed route. Explicit expiration
is a separate API field. A future archival check can acquire permitted
artifact bodies and compare each resulting ZIP digest with the digest
associated with the exact record. Body and claim-level comparisons, six
other redirect URLs, and the broader evidence gaps keep c5 open. Hosted
diagram rendering was outside local verification.
