# RT-00 claim inventory and two December publications

Study `corpus-claim-evidence`, c3 and c4 **open**. No decision requested.
The [protocol](CLAIM-INVENTORY-01/protocol.md) was pushed and its remote
tip verified at `bfc531a711b227a6458b8e872b57c310582c2bc6` before measurement.
Source commit `6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9`, research tree
`426c4486c9ee80b6ae3a73b73bf8c6ab5eb51958`. The audit does not count itself.

## What remains to review

Which claims can be carried forward exactly, and which assertions do the
two new reports support? The [whole-tree partition](CLAIM-INVENTORY-01/inventory.jsonl)
and [direction and study totals](CLAIM-INVENTORY-01/summary.json) include all
10,466 tracked research blobs. No warning filter, filename-level review
credit or exclusion of research management was used.

| Disjoint Markdown disposition | Files | Rule |
|---|---:|---|
| Earlier partial | 152 | 360 named receipt spans from [r39](RT-00-MARKDOWN-COVERAGE-AND-RT27-CLAIMS.md), retaining overlaps |
| Earlier line assignments | 35 | 75 [translation](RT-00-RT30-TRANSLATION-CLAIM-AUDIT.md) and 114 [FFI](RT-00-RT13-FFI-CLAIM-FAMILY-AUDIT.md) groups plus separately assigned scaffolding |
| New | 2 | Every line assigned to one of 28 groups below |
| Entire document pending | 1,922 | No transferable coordinates in these ledgers |
| Metadata only | 16 | r39 protected-title rule |
| Blank templates | 2 | Same template identities as r39 |
| Total | 2,129 | 93 additions, three changed paths with no earlier receipt to invalidate |

Outside Markdown, 71 protected paths have metadata only and 8,266 artifacts
remain candidates for independent claims, even where used as evidence.
The 549 transferred spans include recipes, boundaries and exclusions.
They retain their original evidentiary weight. Prior narrative reviews
without exact transferable scope are still historical evidence. A pending
passage may repeat an earlier proposition. The manifest assigns 163,132
residual Markdown lines across 2,074 documents. Neither lines nor files
measure the remaining material claims. This leaves c3 incomplete and c4
unverified globally. Next, read the residual intervals alongside earlier
prose reviews, split mixed passages by falsifier and check standalone
claims in data and executable assertions against the same subject.

Each JSONL row gives direction/study, path, Git blob, bytes, disposition,
Markdown line count, receipts [ledger, ID, first, last], prior nonclaim
intervals and pending intervals. Coordinates are one-based and inclusive.
Null means no line partition. Follow r39 ledger names via its
[ledger map](MARKDOWN-COVERAGE-RT27-01/partition-summary.json), r40/r41
via the named directory's evidence.json and new IDs via the ledger below.
The checker compares two Git listings, verifies historical blob identities,
checks intervals and merges overlapping coverage only for subtraction.

## Evidence and decision boundaries

[Claim ledger](CLAIM-INVENTORY-01/claims.json) binds each proposition to
its report blob, line range, SHA-256 of LF-joined lines without an added
terminator, supporting Git blobs, check, outcome, limits, falsifier and
affected decision. [Review assignments](CLAIM-INVENTORY-01/claims.psv)
are human-readable inputs. The validator checks assignments and observations
separately. It cannot establish the semantic completeness of prose by itself.

* [Public marker pilot](../../language-design/RT-01/AGENT-MARKER-PAIR-01/REPORT.md).
  Eight archived controls and four fits accompany four first answers. Both
  semantic edits left numeric stdout unchanged. Development sed used the
  wrong target and replacement. Held sed alone succeeded. The reference
  and live artifacts differ despite agreement on 15 observations. Summing
  all attempts gives semantic 0/2, 668 tokens and 18,808,704,582 ns versus
  text 1/2, 634 tokens and 26,329,676,041 ns. The paired differences are
  0 and −1 on a single project. No population preference follows.
  **Replay discrepancy** at lines 84–92. With only GATE the audit fails
  on MODEL, then on OUT if only MODEL is supplied. Setting both to unused
  paths reproduces summary.json byte for byte. The offline result does
  not verify acquisition, clocks, model provenance or unprojected logs.
* [Two-core handoff](../../runtime-and-systems/RT-38/PC99-SMP-HANDOFF-01/REPORT.md).
  Fresh producer and independent auditor runs at both seeds reproduced
  654 reachable pairs and 1,468 edges with serial dispatch, sole ownership
  and commit quiescence. Early fence and skipped invalidation retain stale
  translations, split locking permits simultaneous conflicting actions and
  masked service can deadlock. Independent rank enumeration permits all
  four plain outcomes and excludes only 00 under both stronger variants.
  Weak fairness of labels does not bound individual waiting. Physical
  ordering and actual scheduler correspondence remain open. ADR-084 is
  proposed. No hardware, upstream theorem or product result follows.

## Clean reproduction

Use CPython 3.12.14, Git and GNU timeout and cmp from repository root in a
clean checkout of this audit with its history. The archive and model
commands execute checkout scripts, so use this revision for exact replay.

```sh
a=research/research-management/RT-00/CLAIM-INVENTORY-01
python3 -B "$a/check.py"
python3 -B "$a/inventory.py"
python3 -B "$a/test.py"
```

All three passed in a detached checkout. The first two compare regenerated
evidence byte for byte. The last challenges persisted outputs with omission,
duplication, wrong subject, changed digest, interval and outcome, and checks
overlap and bounds. Fixture mutation tests in the original auditors remain
separate from these output checks.
