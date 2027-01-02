# Recovery of the first historical E link scan

**Registry study ID:** corpus-reconciliation

**Research item:** RT-00 / c5 / E-EXACT-SCAN-RECOVERY-01

**Status:** Completed for the named historical scan. Criterion c5 stays open.

**Outcome:** Supported within scope

**Decision status:** No decision requested

**Baseline:** 880badf2bbc31db96039658d7b6e9729ae80011e

**Evidence type:** Executable and archival

**Updated:** 2026-12-20

## Problem and hypotheses

The [E attribution report](RT-00-ATTRIBUTION-DISCREPANCY.md#link-scan-attribution)
distinguished four early offline scans. The [discrepancy ledger](RT-00-CORPUS-C5-LEDGER.md)
joined three archives and left the earliest scan without its ZIP or original
job evidence. The question was whether the missing archive and job evidence
could be joined to the exact early run. A second check tested whether rescanning
the same tree reproduced the totals and the full reported error and exclusion
records. A wrong run, wrong archive hash, mismatch in the compared records, or
an error target present in the historical tree would falsify the matching claim.

## Protocol and completion criteria

The [original protocol](E-EXACT-SCAN-RECOVERY-01/protocol.json) was recorded
locally at `4fb3541790b3ba89af693f52f0408215af85f344` before archive acquisition
and the exploratory replay. It was first shared after those observations. The
[confirmation protocol](E-EXACT-SCAN-RECOVERY-01/rerun-protocol.json) was published
at `e4c5f51751f94f36f393d0940836af6fe8391c0a` before the clean-worktree
reruns and independent controls. Public registration applies to the confirmation.

| Criterion | Observable result | Independent check and remaining scope |
| --- | --- | --- |
| Recover the exact ZIP and job | 20,512 bytes match the frozen digest and GitHub's digest. The job records the merge, scanner identity, command, counts and exit status. | [ZIP](E-EXACT-SCAN-RECOVERY-01/hosted-artifact.zip), [job lines](E-EXACT-SCAN-RECOVERY-01/job-scan-lines.json) and [API provenance](E-EXACT-SCAN-RECOVERY-01/provenance.json). An altered ZIP and a neighboring run ID are refused. |
| Reconstruct the scanned tree and compare output | All 533 file entries match the exact tree. Both reruns match the counts, complete error and exclusion line multisets, and grouped error coordinates. | [Replay](E-EXACT-SCAN-RECOVERY-01/replay.py) reconstructs all directory identities. Omitted, duplicate and substituted entries are refused. Successful checks are summarized in aggregate. |
| Bind each error to its historical input | All 82 errors point to 30 absent paths across seven source blobs. | An [independent parser](E-EXACT-SCAN-RECOVERY-01/audit.py) checks the archived groups, source coordinates and target absence. Omission, duplication, target substitution and a changed target presence verdict are refused. |
| Account for the wider c5 scope | The earliest exact archive and material job lines are recovered. | Remaining bilingual, citation, upstream and adjacency scope is tracked in the [ledger](RT-00-CORPUS-C5-LEDGER.md). |

## Prior art and sources

The [earlier attribution](RT-00-ATTRIBUTION-DISCREPANCY.md#link-scan-attribution)
enumerated the four candidate runs using retained metadata. The
[byte acquisition follow-up](RT-00-CITATION-ACTIONS-ARCHIVE-BYTES.md) showed
that the connector could deliver other exact historical ZIPs. This check
combines those methods with a new local scan of the earliest input.

## Formal model and assumptions

The input is a tree of committed regular files. A blob is the byte content of
a Git file object. The root tree identity fixes paths, file modes and blob IDs.
An occurrence is one link check in the scanner total and the unique count is
the scanner's deduplicated count. The comparison assumes the reported GitHub
artifact digest identifies the historical ZIP. The checkout identity appears
in both that ZIP and the original job log.

## Experiments and method

```mermaid
flowchart LR
    J["Archived job and ZIP"] --> A["Historical totals and diagnostic records"]
    T["Pinned historical Git tree"] --> L["Local offline lychee replay"]
    L --> C["Compare totals and diagnostic records"]
    A --> C
    A --> I["Independent grouped-error recount"]
    T --> I
    I --> D["Exact source positions and absent paths"]
```

The first comparison combines archived and local scanner output. The
independent recount uses a separate parser against the same archived evidence
and checks its file locations against historical Git source.

- The historical [GitHub job](https://github.com/aivibeflow/LLMLang/actions/runs/44941928320/job/136960803774)
  checked out merge `9b780f67b3e4a33cee32e3e0c0200ea395be1848`, tree
  `7f203c34025675f241d545d5934bde0cf768d688`. Its workflow head
  `8ce8653fa159cdb63edf8939589c49c6ed732314` was one merge parent.
- Artifact `14722285577` was acquired through the GitHub connector. Its
  SHA-256 is `d7ba71ff44531e7fb64acc046d72e19eb662a8cbb086c41bf67f50f78000af1e`.
  The complete ZIP and six selected lines from the 1,574-line job log are
  retained. The job ran Linux X64 lychee 0.24.2 in the container pinned to
  `sha256:e2d19e57cf6ab037026f20b8e449a1f30d9d7f81eef4194763aab2eab20bd28d`.
- The local run used Linux x86_64, Python 3.12.14, Git 2.56.1 and the standalone
  Linux x86_64 lychee 0.24.2 binary with SHA-256
  `87e6e75195df5753f08c53b5c0a13694b8328edd8df009914ae9e29b5000162d`.
  The [tree fixture](E-EXACT-SCAN-RECOVERY-01/tree.json.gz) records the exact
  recursive tree. The historical merge commit was unavailable locally. All
  directory object IDs were reconstructed, 532 file entries were read from
  local Git objects and the one [recovered blob](E-EXACT-SCAN-RECOVERY-01/recovered-blob.gz)
  from the GitHub Git blob API was verified against
  `8235f135739b65f1c5be7c5e43ed0c1adf857a46`.
- The scanner runs used `--offline --include-fragments --root-dir <scan-root>
  --no-progress --verbose` with globs `research/**/*.md` and
  `research/**/*.mdx`. Each local scan has a 120-second cap. The temporary
  root is normalized to the original `/input`. Multisets preserve the
  multiplicity of diagnostic lines and disregard emission order. Summary
  elapsed time is excluded.

**Fixture:** [Exact archive and digest](E-EXACT-SCAN-RECOVERY-01/provenance.json)
and [recursive Git tree](E-EXACT-SCAN-RECOVERY-01/tree.json.gz).

**Tool versions:** Python 3.12.14, Git 2.56.1 and lychee 0.24.2 on Linux x86_64.

**Expected output:** Scanner exit 2 with byte-equivalent evidence JSON and nine
rejected negative controls.

Run from a full checkout with the historical Git objects. Set `LYCHEE` to
the absolute path of the pinned release binary. The commands should exit 0.
The scanner subprocess should exit 2 because the fixture contains missing paths.

```sh
set -eu
study=research/research-management/RT-00/E-EXACT-SCAN-RECOVERY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/replay.py" "$LYCHEE" > "$out/$seed.json"
  cmp "$study/evidence.json" "$out/$seed.json"
done
python3 -B "$study/audit.py" > "$out/audit.json"
cmp "$study/audit.json" "$out/audit.json"
```

## Results and evidence classification

| Observation | Archived | Confirmed local |
| --- | ---: | ---: |
| Markdown / MDX inputs | 253 / 3 | 253 / 3 |
| Link occurrences | 2,890 | 2,890 |
| Unique links as counted by lychee | 1,318 | 1,318 |
| Accepted occurrences | 1,641 | 1,641 |
| Error occurrences | 82 | 82 |
| Excluded occurrences | 1,167 | 1,167 |
| Scanner exit | 2 | 2 |

The [experimental result](E-EXACT-SCAN-RECOVERY-01/evidence.json) preserves all
82 error coordinates. There are zero archive-only and zero replay-only lines
in each compared multiset. The error multiset contains 164 lines because lychee
emitted each diagnostic twice. The exclusion multiset contains 1,167 lines.
The GitHub job recorded success after retaining the scanner's exit status.

The [independent tally](E-EXACT-SCAN-RECOVERY-01/audit.json) found 32 errors in
three OCI pages, 44 in three MCP pages and six in the Alive2 README. Multiple
references can point to the same missing path. The evidence binds each error
to its source blob, line, column, target and fragment. The table gives the
matched totals directly because a chart would repeat the same five counts.

## Limitations, alternatives and decision boundary

The earlier metadata-only join distinguished runs but could not verify archive
contents. The recovered evidence supports using these counts for the exact
historical revision. A replay with the original container would address
container-specific effects. The offline comparison tests local paths and
recorded exclusions. Current external pages and rendered fragments require a
separate online test against the authoritative origins. Successful occurrences
were archived in aggregate, so comparing each successful record would require
additional instrumentation.

The broader c5 review still needs the outstanding adjacency readings,
unreviewed bilingual sections, and disposition of citation and upstream
coverage gaps. No draft rule or language decision changes.

## Draft impact and traceability

The [autonomous research plan](../../../PLAN.md#autonomous-research) requires
this evidence to remain separate from adoption decisions. The
[Stage 0 registry](../registry/stage-0.json) records the report under
corpus-reconciliation/c5 as additional evidence for the still-open criterion.

## Reproduction and quality-gate review

Q1 passes through the study, commit, run and artifact identities. Q2 passes
within the pinned fixture and scanner scope. Q3 passes for the archival and
experimental observations. Q4 passes for nine rejected controls. Q5 passes
because the conclusion applies to the historical scan and leaves c5 open.
Verification is programmatic. Human review and browser-rendered Mermaid were
not exercised.
