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

## RT-05 ordinary semantic identity claim tranche

**Study** `corpus-claim-evidence/c3,c4` · **Experiment**
`ORDINARY-SEMANTIC-IDENTITY-CLAIMS-01`

**Input** [Draft #1098](https://github.com/aivibeflow/LLMLang/pull/1098) at
`89ae7c729cf8b80e9fab6dbc852445520f975879`, tree
`2751e894bcbbd381ea683ccd4838ebb5052892b9`, Stage 0 registry blob
`3e51ed4c476c828e6d10e5a9d0d30f01c720a230`

**Registration** [Frozen selection](ORDINARY-SEMANTIC-IDENTITY-CLAIMS-01/preregister.json)
published at `138f24719fb8e5b331403978963c2a8e256f6070`. The subsequent
`3541bf4b2c8818e10f055aff9b082f206710c7b6` pinned the existing named-record
prototype module and its package initializer. The selection was published
before examining archived observations. The final fixture pins were read
back before running any of the four fixtures.

### Selection and prior credit

The four public RT-05 reports address one question. Which semantic information
must survive normalization of a typed operation or its captured state when
the result, ordered effects, or source occurrences remain observable?
The cohort covers the entire material scope of the four preregistered report
blobs. The
[claim map and check receipt](ORDINARY-SEMANTIC-IDENTITY-CLAIMS-01/evidence.json)
bind 19 groups to exact coordinates, supporting Git objects, evidence classes,
reproduction results, limits, falsifiers and affected decisions. Each group
keeps the coupled observations and boundary claims for that experiment
together.

The three coordinated Markdown partitions contain all four exact
path/blob pairs and zero credited intervals for them. Nine other scoped
ledgers were checked for report matches, including the RT-05 adjacency
review and later direct-claim cohorts. No selected report appeared as a
target in those nine ledgers. Corpus listings, dependency references and
the research-register headlines supply context without separate claim
credit. This is a join against the 12 named inputs, with no inference
about unindexed prior work. Earlier RT-27 counts and claim spans stay
as published.

Selection used the subject and exact available reports, independently of
diagnostic warnings. The [structural run](ORDINARY-SEMANTIC-IDENTITY-CLAIMS-01/structure.json)
issued 36 warnings across the four reports. All four were flagged. This
adds a bounded tranche to c3. The outstanding corpus-wide requirement
still includes unflagged reports. The exact pinned source and per-claim
dispositions add evidence to c4 while keeping both criteria open.

```mermaid
flowchart LR
    A["Exact report path, blob and lines"] --> B["Check coordinated claim spans"]
    B --> C["Material claims with separate scope and falsifier"]
    C --> D["Pinned native or finite fixture replay"]
    C --> E["Independent trace and coordinate oracle"]
    D --> F["Bounded applicability to named decisions"]
    E --> F
```

The checks distinguish a reviewed source locator, an original environment
replay, and an independent semantic check. Scope conditions travel with
the claim through all three.

### Results and decision relevance

| Claim groups | Fresh replay and independent check | Remaining boundary |
| --- | --- | --- |
| **NR-01–05** [Named records](../../semantic-representation/RT-05/RT-05-NAMED-RECORD-EVALUATION-2026-11-25.md#results) | Replayed 3,888 matched Rust/CPython observations. Independently evaluated 162 exact cases against eight masks, reconstructed the 162/79/27 projection classes, kept all 177 observationally equivalent pairs in the filtered representation, and confirmed 228 distinct pairs and 592 mismatches under field-only evaluation. With mask 7, cases 8 and 35 return errors 2 and 3 with ordered prefixes `[5]` and `[6]`. All five malformed controls refuse on replay. | LL-004 encoding and LL-005 dependency roles must keep the declared observation boundary. LL-020 source/lowering evidence remains scoped to this literal-and-effect grammar. Defaults, escaping or dropped owners, and maintained frontend correspondence remain outside it. |
| **SI-01–04** [Shared instructions](../../semantic-representation/RT-05/RT-05-SHARED-INSTRUCTION-PROVENANCE-2026-11-25.md#results) | Independently reconstructed all 160 guarded comparisons and the first witnesses for 32 mismatches. The six source spans across three revisions match a direct source scan. Fresh mapping controls refuse missing/swapped spans, stale source and wrong target, while an exact map for a deliberately different operation passes the location check. | LL-005 and LL-006 need occurrence-level links when storage shares instructions. LL-008 and LL-020 separately need behavior preservation with the actual input state and effect order. This study has no native source-map or compiler-extraction claim. |
| **MR-01–05** [Mutable references](../../semantic-representation/RT-05/RT-05-MUTABLE-REFERENCE-TOPOLOGY-2026-11-25.md#observations) | Independently checked 336 admitted input graphs, 184 classes, 1,948 relabeling/order coordinates and all archived reference and projected recipe traces. One shared table matches the complete observed vectors. Root-local copies change 4,758 traces and merge 161 distinct paired classes, 156 with distinct behavior. The original replay checks 46,752 recipe vectors per runtime, idempotence and four malformed controls. | LL-004 and LL-005 may use this bounded example of the need to preserve cross-root aliasing. LL-002 persistent identity across edits and ADR-052 source-level alias and ownership reasoning require other evidence. The finite ordered roots and edges do not model concurrency or general graph structure. |
| **BM-01–05** [Bound receivers](../../semantic-representation/RT-05/RT-05-STATEFUL-BOUND-METHOD-2026-11-25.md#results) | Independently matched the 108 contexts, five recipes, before/after traces and per-descriptor deltas. With one code/type key, all 5,778 context pairs share a class and 527 vectors change. Values-only joins 27 distinct pairs and changes 135 vectors. The exact shared-cell descriptor preserves these contexts and traces. The native C and Rust replay records 8,640 vectors and three malformed refusals. | LL-001 and ADR-020 keep method code binding distinct from the captured storage state observed here. LL-004, LL-005, LL-020 and ADR-052 still require source-defined capture and lifetime, provider/runtime correspondence, and evidence about subsequent mutation. |

The control for named record case 8 keeps the original terminal data and
reverses only its effect prefix. The independent audit rejects it. It
also rejects a missing or duplicated case, a missing source occurrence,
and a wrong pinned object. All four reports preserve a useful distinction
between decoded structure and the observations a consumer can make.
The audit compares encoded keys only as opaque equality classes. The
accepted [per-table package dump](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/030-per-table-package-dumps.md)
and [ownership](../../../draft/adr/052-ownership-and-memory-model.md)
decisions retain their existing scope. No selected fixture executes
ordinary package persistence or establishes a new production policy.

The four report-stated historical baselines resolve as local commit
objects:
`12a7cfa69e8e7ee49dc4b991ecb9359aebde3dda`,
`9f6a3d96c086b38113ba2427a2efd832d8fd127d`,
`22434aae074df1c4abd7ee9347eca51da728c78d` and
`6bf099cc937a95a170cdbcc074122cab13210f0c`.
The fresh commands run exact fixture bytes pinned at the draft baseline.
Their byte agreement establishes reproducibility of those archived inputs.
The original execution and publication chronology were outside this audit.

### Reproduce the tranche

Use CPython 3.12.14, Rust 1.85.1 (`4eb161250`, LLVM 19.1.7), Debian
GCC 14.2.0-19, and Node 22.23.5 (V8 12.4.254.21-node.57) on Linux x86-64.
Put those tools on `PATH`, and run from the repository root with the
baseline available in local Git history. The fresh fixture receipts
are byte-identical to the already tracked archives, so the branch
links those rather than storing another copy.

```bash
set -euo pipefail
rt=research/semantic-representation/RT-05
audit=research/research-management/RT-00/ORDINARY-SEMANTIC-IDENTITY-CLAIMS-01
out=$(mktemp -d)
for seed in 37 91; do
  for name in NAMED-RECORD-01 SHARED-INSTRUCTION-PROVENANCE-01 \
              MUTABLE-REFERENCE-TOPOLOGY-01 STATEFUL-BOUND-METHOD-01; do
    LC_ALL=C PYTHONHASHSEED=$seed timeout 180s python3 -B "$rt/$name/run.py" \
      > "$out/$name-$seed.json"
    cmp "$rt/$name/evidence.json" "$out/$name-$seed.json"
  done
done
for seed in 37 91; do
  PYTHONHASHSEED=$seed timeout 60s python3 -B "$audit/audit.py" "$out" > "$out/audit-$seed.json"
  cmp "$audit/evidence.json" "$out/audit-$seed.json"
done
```

The independent audit implements its own bounded operand evaluator,
occurrence-span reader, graph observation state, and method-state
transition. It shares the original synthetic input contracts and reads
the raw and retained-difference rows. Fresh execution of the original wrappers supplies the runtime and
malformed-admission checks. The evidence remains scoped to these reports.
A reviewer still needs to evaluate its applicability to any maintained
compiler, current storage format, or semantic refinement. The next
related check would bind the same observable-prefix and live-alias
controls to one ordinary typed lowering and store/import round trip.
Hosted diagram rendering and separate reviewer confirmation remain
unverified.
