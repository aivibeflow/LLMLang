# RT-00 — Pinned research Markdown coverage and RT-27 storage claim audit

**Study:** `corpus-claim-evidence/c3,c4` · **Outcome:** Partial, both global criteria remain open  
**Input:** `b8b6605b72a50525e6290eab9159370586fbb232` · **Research subtree:** `494f518e20dd48f3c7f00bc6b894414fd399c082`  
**Protocol:** [preregistration](MARKDOWN-COVERAGE-RT27-01/preregister.json), published and verified at `b813f0e3262ed8697318b9a7f97aeab83f77f7e1` before observations  
**Decision:** No ADR, production policy or registry change

## Corpus boundary and remainder

The unit is every tracked Markdown path under `research/`, using a case-insensitive `.md` suffix, at the pinned Git tree. The local Git listing and the independently returned, nontruncated GitHub tree agree on all **2,036 exact path/blob pairs**. The test does not select only paths with structural warnings; citation, cross-link or adjacency alone is not review evidence. Matching blob content under a different path is not automatically a reviewed target.

| Disjoint disposition | Markdown paths | Interpretation |
| --- | ---: | --- |
| Named coordinates reviewed | 152 | Eight older exact coordinate-bearing ledgers plus the new RT-27 ledger bind 360 receipt spans, including overlaps and receipts with open limits. Every one of these 152 documents still has unaccounted line ranges. |
| In scope, no exact receipt from this join | 1,866 | May contain scientific, architectural, setup or administrative prose; unresolved, not asserted wholly unaudited. Research management reports and indexes can carry evidence and are not excluded by their names. |
| Protected-title metadata only | 16 | Include path and Git blob in the denominator; do not read or reproduce organizer/private body. |
| Positively excluded blank templates | 2 | Exact format aids without study results or case data. |
| Pure navigation excluded | 0 | A heading/link-only index rule is tested; no file qualified. |
| **Total** | **2,036** | **This is not a material-claim denominator.** |

Before RT-27, 131 paths and 335 spans were positively joined. Prior scope is verified by exact ledger/blob/path and bounds; selected JSON receipts also match the stored claim anchor in the exact interval, or exact archived quote where available. For the RT-13 archive its pinned line is the review boundary. One file can repeat a scientific proposition across many physical locations; 360 spans are not 360 unique scientific assertions. The 127 protocol/administration-like names are routing hints, not exclusions. Protocols that make claims or contain expected results remain included. The partition distinguishes content that can be excluded positively from a conservative inclusion queue; it has not semantically disentangled all mixed unreviewed documents. It does not assume the other prior prose-only audits had no scientific findings; those are not credited without an exact transferable receipt. Non-Markdown artifacts are out of the Markdown map, not out of the global c3/c4 acceptance criteria.

[Summary and schema](MARKDOWN-COVERAGE-RT27-01/partition-summary.json) · [paths 1–700](MARKDOWN-COVERAGE-RT27-01/partition-1.json) · [701–1400](MARKDOWN-COVERAGE-RT27-01/partition-2.json) · [1401–2036](MARKDOWN-COVERAGE-RT27-01/partition-3.json). A residual interval means that the census has not identified named reviewed coordinates there; it is a candidate for subsequent content review, not an automatic claim.

```mermaid
flowchart LR
    G["Pinned research Git tree"] --> M["Complete Markdown path/blob map"]
    L["Exact review ledger, location and target blob"] --> J["Scoped join"]
    M --> J
    J --> A["Named reviewed locations"]
    J --> R["In-scope residue"]
    J --> P["Protected metadata or confirmed template"]
```

## New independent RT-27 tranche

[Claim register](MARKDOWN-COVERAGE-RT27-01/rt27-claims.json) binds **25 named groups across all 21 direct RT-27 Markdown sources**. It records the exact coordinates, class, falsifier, effect on design and known limitations. The storage question is whether local synthetic storage, index, archive and collector measurements support separable choices about physical representation, logical closure and cache/reclamation; they do not establish a universal layout winner.

| Subject | Independently checked | Limits that survive |
| --- | --- | --- |
| Layered Git reconstruction | 14 archived trial rows, 70 archived query slots, 42 raw phase measurements. Recompute the five closure sizes per degree from an integer-coordinate frontier oracle; preserve 130,944 vs 2,095,104 archived edge counts, and 2,883,584 vs 10,747,904 checkout bytes. Check paired positions and inclusive empirical percentiles. | No fresh clone timing, old graph artifact decoding, remote workload, cycles or representative repository. Source pack sizes are original recorded bytes, not derived from the oracle. |
| Retained-root SQLite | 40 archived databases, 960 incoming-query slots and 360 distribution sample cells. Stable exact survivor digests by size and logical sweep distinguished from VACUUM. Fresh independent CPython 3.12.16 / SQLite 3.55.0 test checked eight in-memory cases, 192 lookup observations, four sizes, both index profiles, exact retained IDs/payloads/edges and active-root-only miss. | Fresh controls cover rows, not file sizes, timings, concurrent publication or power loss; one synthetic graph shape per size. |
| Cache-first and framing | 390 cache rows across two archived sizes, six base and seven LZ4/control codec profiles, five cache levels and three repetitions; checked miss decode counts and zero full-hit payload, with positive metadata. Exact 229 (123/17/89) deployed archive frame counts from per-table rows; nine cache-first rows independently compared. | Archive aggregation, no new decoder/codec or current storage profile-run evidence. LZ4-versus-base headline speed and pack ranking not transferred. |
| Storage versus semantic acceptance | 24 distinct locality/layout/shard case coordinates and equal roots for each paired input, 21 segment selections and 10 compactions, exact 1.0446 active/live maximum and 70,375 active bytes removed; 8 offline vs 4 external-KV recoveries and 10 refusal rows; 24 clean textual merges vs 8 validations and 16 semantic refusals. | Archive recount, not fresh Git or semantic checker execution. Segment ratios are active payload only; historical retained storage and new filesystem operation costs remain separate. |
| Source limits and weaker receipts | Exact archived ledgers and documented scope of range lineage, typed prototype packs, projections, chunk boundaries, journal, divergent histories, and envelope; early five-number exploration explicitly open. | For scope-only rows source identity/count is not scientific reproduction. The old reference microbenchmark's external aggregate, size/timing rankings, deployed range reproduction and production/representative workloads remain distinct follow-ups. |

Missing and duplicate sample, swapped phase, and wrong source blob controls were independently exercised. The corpus map additionally checks pure-link versus narrative-index examples and exact interval subtraction; two same-named paths do not join. [Raw audit output](MARKDOWN-COVERAGE-RT27-01/rt27-evidence.json).

## Reproduce and continue

On an exact baseline checkout, make these immutable audit files available (e.g. from this report commit without replacing any baseline data). Then run, from repository root:

```sh
audit=research/research-management/RT-00/MARKDOWN-COVERAGE-RT27-01
python3 -B "$audit/partition.py"
python3 -B "$audit/replay.py" "$audit/preregister.json"
```

The Git tree must be locally available; byte-mismatched audited files fail closed. Output JSON is deterministic for one tool-version disclosure and uses no Git writes. The audit was run from a checkout with the same research subtree and each consumed input validated by pinned blob. Reproduction exercises source and raw observations, not raw-text-to-adoption. Review additional public report strata by their candidate intervals, look up exact historical receipts where they exist, and keep the protected paths outside producer review. Do not close c3 until the identified material claims (including mixed reports and unwarned paths) are enumerated, or c4 until the evidentiary and decision-impact dispositions are independently checked at those exact claims.
