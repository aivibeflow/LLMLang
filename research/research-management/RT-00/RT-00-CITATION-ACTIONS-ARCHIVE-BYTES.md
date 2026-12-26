# RT-00 exact bytes of cited GitHub Actions archives

- **Study** `corpus-reconciliation` · criterion c5
- **Experiment** RT-00-CITATION-ACTIONS-ARCHIVE-BYTES-01
- **Applicability revision** `bca03c57a5e3ea9eee960cc7916637c314990f41`
- **Evidence** Two acquisition routes, exact archive digests and ZIP directory counts

The [prior metadata comparison](RT-00-CITATION-ACTIONS-ARTIFACTS.md) connects
31 cited artifacts with 26 successful workflow runs. It records the
artifact provider's size and SHA-256 fields. This study asks whether
those records still supply the expected bytes. An independently hashed
archive gives LLMLang an immutable input coordinate for a subsequent
claim review or replay.

The [original protocol](CITATION-ACTIONS-ARCHIVE-BYTES-01/protocol.json)
fixed all 31 IDs and their expected digests. The GitHub CLI route
returned nonzero for every ID and delivered zero archive bytes. A bounded
repeat of the first request reported `Forbidden` on the redirected
download. The [follow-up protocol](CITATION-ACTIONS-ARCHIVE-BYTES-01/connector-protocol.json)
fixed the same cohort and used the GitHub connector's standard download
action and configured file handoff. SHA-256 and byte counts were
independently computed from the materialized bytes.

```mermaid
flowchart LR
    P["Pinned artifact, run, size and digest"] --> C["Standard CLI archive route"]
    P --> G["Standard connector archive route"]
    C --> F["31 failed to deliver bytes"]
    G --> H["File handoff materialized 31 archives"]
    H --> S["Hash received bytes and read ZIP directory"]
    P --> S
    S --> V["31 exact size and digest matches"]
```

Both acquisition routes use the same cited artifact IDs. The independent
body check uses the actual archive bytes and the earlier metadata.

| Route or check | Outcome |
| --- | --- |
| GitHub CLI archive route | 31 of 31 failed, zero archive bodies delivered |
| GitHub connector and file handoff | 31 of 31 ZIPs delivered |
| Independent size and SHA-256 comparison | 31 of 31 matched |
| Archive sizes | 181,954 bytes total, from 682 through 22,580 bytes |
| ZIP central directories | 209 entries across the 31 matching archives |
| Receipt controls | Omitted artifact, changed run ID and changed byte digest refused |

The CLI acquisition ran from `2026-12-20T02:40:38Z` to
`2026-12-20T02:40:43Z`. The local byte-verification receipt was
recorded at `2026-12-20T02:43:24Z`. The
[CLI receipt](CITATION-ACTIONS-ARCHIVE-BYTES-01/cli-observations.json)
preserves the initial nonzero outcomes. The
[connector receipt](CITATION-ACTIONS-ARCHIVE-BYTES-01/connector-observations.json)
binds the artifact ID, run ID and head to the measured size, digest
and directory counts. Inspection did not extract any ZIP member.

## Reproduction and remaining scope

Use Git and Python 3.12.14 to replay the
[CLI summary](CITATION-ACTIONS-ARCHIVE-BYTES-01/cli-evidence.json)
and [connector summary](CITATION-ACTIONS-ARCHIVE-BYTES-01/connector-evidence.json).
The [checker](CITATION-ACTIONS-ARCHIVE-BYTES-01/check.py) reads the earlier
metadata at the pinned revision. The original CLI acquisition used
GitHub CLI 2.46.0. The replay under both hash seeds matches the archived
summaries.

```sh
study=research/research-management/RT-00/CITATION-ACTIONS-ARCHIVE-BYTES-01
out=$(mktemp -d)
for seed in 37 91; do
  for route in cli connector; do
    PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$study/$route-observations.json" \
      > "$out/$route-$seed.json" || exit 1
    cmp "$study/$route-evidence.json" "$out/$route-$seed.json" || exit 1
  done
done
```

For a fresh CLI observation, add `--observe` with a new receipt path.
For a new connector observation, materialize each file as
`llmlang-cited-artifact-{id}.zip` and supply `--connector-files` with
a transient JSON array containing `repo`, `artifact_id`, `disposition`
(`materialized` for available files), `path` and `transferred_bytes`.
The resulting receipt omits transient paths. The original build and
research claims require their own replays. Other redirect destinations
and the broader source, translation and semantic gaps keep c5 open.
Hosted diagram rendering was outside local verification.
