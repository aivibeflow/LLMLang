# RT-00 remaining formal-verification evidence

**The published contract mutation aggregate is contradicted.** The
[original table and discussion](../../formal-verification/CONTRACT-CNL-FULL-FORM-MUTATIONS.md)
report 4,974 semantically distinguishable changes and 2,818 equal outcomes.
Adding the nine rows gives **5,054** distinguishable and **2,738** equal.
The independent evaluation below confirms the rows. Keep the earlier
report intact and use the corrected counts for this fixture.

The stage-0 `corpus-claim-evidence` criteria c3 and c4 remain **open**.
No criterion closed or reopened. No decision requested. The
[protocol](FORMAL-RESIDUAL-01/protocol.md) reached the isolated branch at
`57f64ce4891e30ede3e7dc4f5bbc1a290379b672` before measurement.
The source is `6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9`. The
[previous residual](RT33-RESIDUAL-01/residual.jsonl) at
`d8a45cdfcb139e32be2cd6412b255a83eb491436` defines this partition.

## Claim assignments

| New scope | Documents | Residual lines | Groups | Supporting files |
|---|---:|---:|---:|---:|
| Contract language, schedule, overview and topic guides | 10 | 736 | 19 | 16 |
| Proof obligation benchmark | 79 | 6,840 | 151 | 835 |
| RT-07 | 95 | 6,759 | 196 | 305 |
| RT-32 | 40 | 2,309 | 79 | 151 |
| Total | 224 | 16,644 | 445 | 1,307 |

The [authored dispositions](FORMAL-RESIDUAL-01/review.psv) identify each
document by ordinal in the Markdown subset of the frozen residual. Fields
give ordinal, evidence type, successive propositions prefixed with their
inclusive end line except at EOF, limit, disconfirming outcome and affected
decision. A proposition groups related observations subject to the same
decision and failure test. The [ledger](FORMAL-RESIDUAL-01/ledger.json)
joins the proposition to exact source intervals, Git blob, SHA-256, earlier
claim IDs, producing contexts and linked prototype artifacts. Intervals
exclude all 66 earlier [observational receipts](OBSERVATIONAL-PROOF-CLAIM-AUDIT-01/claims.json)
across 33 documents. Read a split passage with that earlier context.
A group inherits its document's evidence treatment, decision and limits.
Span SHA-256 uses UTF-8 source lines joined with LF without a terminal LF.
For example 4.3 concerns the strict refusal records while 4.2 concerns the
successful dispatch population and two negative controls.

The [context assignments](FORMAL-RESIDUAL-01/contexts.psv) give each package
or shared input a lead document and optional related documents. Each package
row records relative path under formal-verification, Git blob, size, SHA-256
and first identical path. The 1,307 paths represent 1,284 distinct contents.
Matching bytes alone confer no shared claim or execution credit. Code,
generated wires, state, proof text, outputs and figures support their
corresponding experiments. The benchmark's 56 original obligations and
scope dispositions are additionally keyed by case and obligation in
`benchmark_after_review`, with exact receipt origins in `benchmark_receipts`.
The 119 linked sources and previous support paths have independent object
and digest checks. Referencing a prototype leaves its own corpus assignment
open. Documents 84, 85, 89, 112, 217 and 222–224 have no local experimental
package or pinned prototype link in this ledger. Their design, review and
navigation statements receive no fresh implementation credit.

This review retained 152 groups of tool observations, 135 formal reasoning
groups, 54 model groups, 38 design groups, 34 historical reviews, 16 finite
groups, nine protocol groups, five navigation groups and two cost groups.
The 31 `independent_scope` entries delimit the new calculations and include
shared checks. Remaining statements are classified from their pinned source
and retained materials. No independent replay is claimed for unmarked
outcomes, individual auxiliary assertions in code or every supporting
table cell. No solver, compiler, Lean, Dafny, TLC, hosted CI or external
deployment was rerun. Proof dependency inspection cannot establish that
a source translator or compiled implementation preserves a theorem.

## What the checks establish

**Contract language, 1.2.** Of 7,992 trials, 200 carry parse and render
refusals. The other 7,792 round-trip and fail exact comparison. The
[control evaluator](FORMAL-RESIDUAL-01/controls.py) uses ten atomic truth
masks on 64 retained combined observations. It checks index lookup and
frame, acquire and release order, service opportunities and completion.
It applies assumptions before existential witnesses, preserves out-of-scope
observations and compares accepted and refuted sets. Every parseable row
matches its recorded difference count, first difference and newly admitted
refutations. Insertion contributes 4,608 differences, nonempty omission 78,
role, quantifier and polarity 80 each, state 16, deadline 96 and effect 16.
Both presentations give 2,527 each. The 154 trials admitting a previously
refuted observation remain unchanged. Reader behavior itself is archived.
These data support keeping roster comparison even after semantic testing.

**Benchmark, 4–15 and 19–81.** The offline finite runner reproduced its
archived output including 68 bounded passes, 40 disproofs and 80 coverage
cells. Python identity matched in this run and is compared separately.
This executes the original oracle. Independent enumeration additionally
checks the 26 omitted sum tails, 39 skip-first and 24 last-match differences,
24 deduplication and 30 descending sort failures, 64 signed four-bit
overflows, the two six-roster balanced diagonals and 24 full permutations.
Across 102 admitted byte shifts, 39 fail the second guard and 21 of the
63 wrong addresses still yield the requested byte. A value comparison
alone would miss those errors.

The earlier 13-case index and 24-case published census refer to earlier
snapshots. The cumulative audit with its separate tag supplement records
34 exact finite, 14 conditional and eight projected obligations. Rejoining
the eight updated rows by claim and dependency changes the totals to 38,
15 and three. The distinct cases with remaining gaps are POB-006 and
POB-025. The two uses of TOOLCHAIN-ROUTING for 013 and 024 share a report
and a raw input. The 95 referenced objects cover 93 paths. All 92 published
references matched their original commit and all three staged tag objects
matched by blob. The 27 subsequent source records matched both SHA-256 and
blob. These checks establish historical identity, leaving current availability
and transfer to another source open.

All 53 archived routed profiles match their submitted workspace, revision,
selected implementation and reported status. They divide into 38 scalar,
two sequence, eleven state, one floating and one concurrent profile. The
dropped tail rejects, skip-first stays UNKNOWN and concurrency remains
partial. Five strict commits refuse without backend inputs. Inner release
holds for eight reference and five deferred inputs. Of six admitted typed
requests the shift preserves three attempted bounds and zero exact selections.
Cleanup remains pending and typed indexing unsupported. These results
leave generated release and both dependent indexing comparisons open.
The independent check did not derive every emitted formula from source.

**Shared transitions, 16, 18, 75 and 80.** Joining Lean and TLC rows by
order, family, variant and parameter to the solver stream yields 712 equal
and 86 differing traces. The last two solver replies are separate controls.
All-boundary comparison finds a difference while final-only misses it.
This reconciles the 798 subjects once. Raw Lean elaboration, SMT translation
and model-checker exploration are still historical.

**Proof trust and process recovery, 105, 137–152 and 167.** Four archived
theorem dependency hashes match the same 2,121 names. Three are standard
and 2,118 native Boolean equalities map to 194 modules, including 601 in
one module. The compiled API and source hashes match the rebuild receipt.
The local model-witness replacement in 141 does not remove whole-verdict
trust. Preserve the original Lean 4.34 recursive-search failure, the
modified traversal's success and the separate 4.36 runtime boundary.
In seven quarantined mutations per solver, six have fresh repair records.
Four Z3 blind tails contradict the approved repair, including exit zero
with SAT where the fresh response says UNSAT. Quarantine remains justified.

**Provider authority, 179, 199, 202 and 213–216.** Rehashing one advertised
schema and empty response reproduces all three stores' digests. Ten tools
and four templates do not demonstrate maintained issuer admission.
Matching candidates against exact compiled/source/checker identities,
claim, obligation and current nonrevoked authorities reproduces four
closed and seven conditional offline results. Seven recorded requests
per seed retain the current missing-checker errors and distinct A and B
tool digests. In both portable replays version two has local verification
and unsupported terminal closure between published versions one and three.
A historical local result cannot authorize the changed dependency.

## Completeness and reproduction

The [independent validator](FORMAL-RESIDUAL-01/validate.py) subtracts the
[four-family](RT-00-FORMAL-CLAIMS.md) and [RT-33](RT-00-RT33-RESIDUAL.md)
partitions from the original Git population. The earlier RT-32 two-edge
receipt citation is only a cross-reference. Each current line belongs to
its earlier receipt or exactly one new span. The combined assignments cover
429 Markdown documents and 2,240 other files with no unassigned formal
path. This is a check of assignment coverage. It cannot show that every
proposition is true or independently reproduced.

Outside formal verification the unchanged [original inventory](CLAIM-INVENTORY-01/inventory.jsonl)
retains 1,526 wholly pending and 119 partial documents, 130,968 outstanding
lines and 6,026 candidate artifacts. Select rows outside
`research/formal-verification/` with nonempty ninth field or fifth field
`artifact-pending`. Ledger `outside` gives direction totals at this same
pin. No later or parallel changes to other directions are assumed.

From a clean checkout with Python 3.12.14 and Git 2.56.1 run the following.
The original publication object was fetched separately because it is
outside the branch ancestry. The validator without `--original` still
checks all pinned file hashes but omits that historical tree comparison.

```sh
git fetch origin 3db116db5686e213c15240465a4b10269ee97a28
python3 -B research/research-management/RT-00/FORMAL-RESIDUAL-01/check.py
python3 -B research/research-management/RT-00/FORMAL-RESIDUAL-01/validate.py --original
```

The first script reconstructs the ledger and runs the finite producer in
a temporary directory. The second uses an independent Git archive, table
addition and coverage check, then tests the predicates with 20 mutations.
These include scope omissions, duplicate subjects, stale blobs, prior
overlap, changed verdicts, missing negative cases and altered first witnesses.
