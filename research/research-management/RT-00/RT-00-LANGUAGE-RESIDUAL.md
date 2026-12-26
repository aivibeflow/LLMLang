# RT-00 language-design evidence review

The public language-design remainder contains **473 related claim groups in
369 documents**. The checks below support narrow comparisons. In particular,
accepting a serialized edit, verifying a provider and observing a final
balance answer different questions from preserving intent, verifying an
owned caller and preventing early visibility.

Stage-0 `corpus-claim-evidence` **c3 and c4 remain open**. No criterion or
architecture decision changes. The [protocol](LANGUAGE-RESIDUAL-01/protocol.md)
was published at `a4a6552ee60d8b7fde3c400ae43fc2e0e473c915` before this
audit. The source is `6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9`.
The [inventory](CLAIM-INVENTORY-01/inventory.jsonl) and
[preceding residual](FORMAL-RESIDUAL-01/ledger.json) at
`75cc869d51399f7acbc7d1617bdd1b8507f52b86` define the eligible population.

## Accounting

| Scope | Documents | Open lines reviewed | Groups | Supporting paths |
|---|---:|---:|---:|---:|
| Direction and topic guides | 4 | 291 | 4 | 0 |
| Local prototypes | 0 | 0 | 0 | 4 |
| RT-01 | 165 | 14,184 | 216 | 1,137 |
| RT-02 | 27 | 3,780 | 32 | 86 |
| RT-03 | 43 | 3,980 | 63 | 106 |
| RT-04 | 99 | 6,513 | 117 | 241 |
| RT-31 | 31 | 2,418 | 41 | 103 |
| Total | 369 | 31,166 | 473 | 1,677 |

The [ledger](LANGUAGE-RESIDUAL-01/ledger.json) binds each document number
to an exact path, blob and SHA-256. The [review](LANGUAGE-RESIDUAL-01/review.psv)
records the number, evidence class, one or more claim summaries, scope
limit, disconfirming observation or invalid inference, and affected
decision. Numeric prefixes specify inclusive ends except for the last
group, which extends to the document end. The ledger intersects each
group with outstanding intervals and hashes LF-joined lines without a
final separator. Class, outcome and decision fields apply to all groups
in that document. Results and adverse observations appear in the claims.
A group can include examples, method, scope and related conclusions.
These are grouped judgments, not a count of individually reproduced
sentences. The inclusion rule uses no warning filter.

Of 2,134 paths, 353 documents were pending and 16 partially covered.
The 33 [cleanup and value receipts](VALUES-CLEANUP-ACCOUNTING-CLAIM-AUDIT-01/claims.json)
on those 16 retain their previous anchors and supporting blobs. One more
report, the marker-pair study, stays with its 13 [prior groups](CLAIM-INVENTORY-01/claims.json).
Its protocol and supporting materials remain linked. Another 87 paths
(16 Markdown, 71 other) stay metadata-only. No content credit is assigned
to them. Public sealed-study conclusions cannot establish restricted
outcomes. This closes the open interval assignment for this direction
only.

[Contexts](LANGUAGE-RESIDUAL-01/contexts.psv) associate each of 269
packages with a lead document and related comparisons. In the ledger,
file tuples give the direction-relative path, Git blob, size, SHA-256
and first equal-byte path if repeated. There are 1,638 distinct supporting
byte strings. These joins include inputs, harnesses, negative cases,
summaries and raw observations. Package membership does not make each
file an independent assertion or corroborating measurement. The 94
additional reference pins include prototypes, earlier supports and
cross-direction producers. A linked external file does not retire its
own direction. For surveys the report itself is the inspected source.
External specifications, original model environments and private library
materials were not independently reacquired.

## Findings and decision limits

The [controls](LANGUAGE-RESIDUAL-01/controls.py) and archive comparisons
give 24 groups a specific additional check in `independent_scope`.
Other results stay attributed to their archived producers, with proposed
tests and design alternatives kept prospective. The checks below use
finite recomputation and receipt inspection. No new live model,
participant, native build, solver, proof kernel or service run occurred.

* **RT-01, groups 4, 164 and 165.** Rejoining the eight BAML format
  cases gives eight first accepts versus four strict. All four deficits
  are fenced replies. Both routes finish at eight with twelve actual
  shared calls. In the separate XGrammar trial strict acceptance moves
  from zero to two of eight. Applying the same normalization to both
  leaves two each and seven paired normalized replies byte-identical.
  The strict benefit does not demonstrate better task understanding.
  Across SGLang seeds 37 and 91 each fork and independent arm gets zero
  of six free versus six of six constrained per seed. Token counts are
  432 versus 266 per arm per seed. The pair check compares prompts,
  response bytes, token IDs and archived verdicts. These 48 calls reuse
  three tasks. The earlier timeout remains a separate acquisition cost.
* **RT-01, groups 24–25, 31, 121–122, 137 and 155–158.** Keep the
  development exit mismatch alongside the later corrected oracle.
  Of 19,683 synthetic readiness profiles, four prerequisites leave
  243 shadow-or-better profiles and the remaining five leave one
  canary candidate. This grants no production authority. T41 projection
  counters total 2,586 calls, 197,992 instructions, 11,181 loads and
  3,852 skipped suffix positions per matching record. The FIFO action
  counts sum to 2,034 and 366, and the generation queue to 1,452.
  T54 has 3,408 rows and 2,448 state-changing edges. In T55 subtracting
  35,920 stutters from 45,912 rows leaves 9,992 rows, 1,840 above the
  distinct 8,152 pairs. Multiple actions can share a successor. Counting
  those rows as new states or transitions would overstate coverage.
* **RT-02, groups 175, 179 and 191.** Rebuilding the 484 traces yields
  319 original permissions. Omitting the failed-reservation exception
  adds 110. Moving the origin adds and removes 22, while switching the
  condition adds 55 and removes 11. Both latter cases are incomparable.
  All twelve complete-domain variants match. Incomplete enumeration
  cannot discharge absence of a reverse witness. Both admission fields
  pass only the defect-free subset of 64. This does not validate human
  intent or rescue the failed producer calls in group 192.
* **RT-03, groups 219, 229 and 233.** Ten of 25 two-edge sums are
  negative. Only these ten pairs support checked pruning. The fifteen
  remaining SAT labels lack a replayed model in that experiment. Across
  192 resource observations the two solvers report 55 and 62 unknowns,
  respectively. Those caps are tool-specific. In the separate 108
  source-bound controls, the classification yields 36 pruned, 18
  possible with evidence and 54 unresolved. The process deadlines in
  groups 224–225 remain bounded observations. The recorded recurrence
  theorem assumes a particular abstract observer.
* **RT-04, groups 279, 284 and 297.** Each visibility mode includes 24
  cancellation requests among 48 cases, but only six terminal cancellations.
  The compensated mode restores all six and still exposes twelve early
  changes across the full 48. Transactions expose zero. Omitting
  compensation loses all six restorations. Independent products over
  per-input choices recover 19,110 unsafe shared-domain acceptances
  among 261,121 contract pairs. In a different two-input encoding,
  923,521 pairs are individually feasible but only 829,921 jointly so.
  Overlap alone falsely admits providers in 674,880 pairs and raw
  intersection falsely refuses in 515,200. Publication, verification
  and executable behavior also diverge in groups 236–239, including
  published callers that fail native compilation and unsupported owned
  obligations despite working provider controls.
* **RT-31, groups 355, 358 and 363–365.** The earlier pilot's nine
  successes do not transfer to the pinned selection workflow. All 18
  supported edits there still refuse after retry. The three true
  unsupported tasks, one per surface, need no repair. In the separate
  local editor comparison, joining both raw held-out streams by digest
  to the 54 verdicts and checking per-surface wall totals recovers
  zero of eight on all surfaces in version one, then eight, four and
  four in version two. The versions kept the training examples and changed lexical context,
  clause handling and held-out tasks.
  Compare surfaces within each version. The native unmasked experiment
  still has six first parses with wrong values.

## Historical identity and unresolved inputs

For `evidence.json` objects the validator checks 555 scalar or one-level
64-hex entries in `source_sha256`, `sources_sha256`, `runner_sha256` and
`protocol_sha256`. This targeted check does not certify every nested
manifest or binary. Ledger tuples give receipt, field, label, advertised
digest, classification, resolved or candidate path and same-byte matches.

* 378 match at the expected path, including conventional local runner and
  protocol names. Another 31 have matching bytes without established
  path identity.
* 17 script references diverge at the corpus pin. They match 13 distinct
  earlier scripts at `e6e13777ac4a6ed5af457c60e89d1abf6ae2e64c`.
  Another 25 references bind 23 earlier templates. Decoding each
  `canonicalBody` recovers its earlier UTF-8 bytes including the final
  newline. The [historical identities](LANGUAGE-RESIDUAL-01/history.psv)
  preserve the original blob and SHA-256. This confirms the documented
  packaging change in group 50. Current runner hashes must not replace
  the original receipts.
* 104 entries remain unresolved by this scoped join. They comprise
  87 agent-task references, ten draft references, four external language
  module paths and one each for a server, mutation script and example.
  These are unverified dependencies, not evidence that files never
  existed or that the reported observation failed.

## Reproduce

From repository root with Python 3.12 and the specified Git objects, run

```sh
audit=research/research-management/RT-00/LANGUAGE-RESIDUAL-01
python3 -B "$audit/check.py"
python3 -B "$audit/validate.py" --original
```

The first command rebuilds the ledger in memory. The second checks the
source population, prior exclusions, exact span cover, file and producer
joins and historical Git objects. Sixteen mutations test omitted and
duplicated documents, stale or swapped identities, changed conclusions,
overlap, missing disconfirmation or context, lost artifacts and corrupted
experimental outcomes. Without `--original`, historical script identities
are only compared with the recorded manifest. The full check used the
archived tree.

The ledger's `outside` field retains each remaining direction. At this
same pin, **1,276 documents** (1,173 pending and 103 partial),
**99,802 lines** and **4,349 supporting candidates** remain outside
formal verification and language design. Both global criteria stay open.
