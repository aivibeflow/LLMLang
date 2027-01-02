# RT-00 mechanical review of the full residual adjacency queue

**Study:** `corpus-reconciliation/c5` · **Phase:** Partial. **Protocol:** [published before source comparisons](ADJACENCY-RESIDUAL-BATCH-01/protocol.json), commit `93a99f149cf6a708cfcc640cdf18c8be184e8bda`. **Current comparison tree:** `153976c60f209f761da543f3a8b7e3e3760287f9`.

## Question and method

The [prior RT-12 audit](RT-00-RT12-ADJACENCY.md) left 322 residual adjacency pairs. This batch asks which frozen source and target identities carry forward without rereading the changed tree, and which can be grouped by exact source cue. It processes all remaining prior ordinals exactly once, against the preceding [RT-05 queue](RT05-ADJACENCY-01/evidence.json), without reopening the seven adjudicated RT-12 rows. The two relevant input concepts are different: a Git blob fixes a file's bytes, while one recorded cue identifies a source block and referenced target path or fragment. Neither establishes that a substantive assertion transfers.

```mermaid
flowchart LR
  A["322 residual pairs"] --> B["335 associations to 203 frozen cues"]
  B --> C["308 pinned endpoint blob lookups"]
  C --> D["206 pairs: exact source and target blobs"]
  C --> E["116 pairs: current context must be reread"]
  D --> F["Independent relationship and evidence review"]
  E --> F
```

The [ledger](ADJACENCY-RESIDUAL-BATCH-01/evidence.json) retains the source ranges, raw block digests, target revision, possible fragments, both endpoint identities and exact applicability for each cue. Two cues point to multiple fragments in one target; the ledger retains both rather than multiplying the pair count. The ordinal set and frozen cues are checked against the earlier published records before comparison.

## Results and scope

| Mechanical disposition | Pairs |
| --- | ---: |
| All recorded endpoint blobs match | 206 |
| At least one endpoint differs; compare old and current contexts | 116 |
| Endpoint lookup unresolved | 0 |
| **Total** | **322** |

All 308 distinct endpoint paths resolved through exact-revision repository reads. The 335 pair-to-cue associations collapse to 203 distinct blocks across 170 distinct source files. Batch reviewers by source block, not by arbitrary ordinal chunks. The largest source groups are the research index (30 pair associations), option matrix (13), taxonomy (9) and dependency map (8). The path-type labels are priority aids only: 113 pairs touch a plan/navigation path, 16 evaluation paths, 8 ADRs, and 185 are other-to-other. A path name is not an evidence class. ADR approval, covered profile, native replay and scientific conclusion remain independent assessments. Two historically pinned ADR references (ordinals 104–105) retain their original target revision even though current endpoints differ.

Duplicate and already reviewed ordinals and a cue attributed to the wrong source are rejected. Mutating the source blob or omitting its lookup withholds exact scope and leaves the semantic result unset. No rows are marked semantically resolved. The 206 exact-source pairs can be reviewed against stable coordinates; the 116 changed-source pairs need explicit scope comparison and should not be promoted automatically. The full register question also retains external citation, translation, and upstream snapshot gaps outside this cohort. This batch changes no research criterion or normative decision.

## Reproduction

The source-attribution and ref comparison were run using the [independent checker core](ADJACENCY-RESIDUAL-BATCH-01/audit.mjs) with GitHub file metadata at the exact baseline and immutable inputs. The checked-in Node.js CLI adapter uses Git blob identities in a full history checkout; the full-history CLI was not executed in the connector run.

```sh
node research/research-management/RT-00/ADJACENCY-RESIDUAL-BATCH-01/audit.mjs > rt00-residual-replay.json
```

Compare the CLI output with the `summary` and `detailed` fields of the retained ledger. The reported negative controls exercise this mechanical layer only.
