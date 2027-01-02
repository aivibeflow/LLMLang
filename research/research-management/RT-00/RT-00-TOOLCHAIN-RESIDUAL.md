# RT-00 toolchain and collaboration evidence review

**Stage 0 corpus-claim-evidence c3 and c4 remain open.** The 341 remaining
toolchain documents have scoped assessments. The strongest negative
controls concern three different decisions. Identical deliveries can
follow repeated compiler work. Ordinary verification can publish the
wrong caller selection. Independent edits can commute and still break a
joint invariant. None of these findings changes an ADR.

## Scope and evidence

The [protocol](TOOLCHAIN-RESIDUAL-01/protocol.md) was published at
`31cad948bd5a4424d6f1b26ac7183ecdd7fb95d3` before collecting results.
The [inventory](CLAIM-INVENTORY-01/inventory.jsonl) and
[preceding ledger](MANAGEMENT-RESIDUAL-01/ledger.json) at
`8af40ae040c26d5566803ed5ca7a9b1e7d8ddeaf` fix eligibility. The
original direction tree is `5c85f355cd5120d2a5dbf1bca5f90b35ff1a7fc6`
at `6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9`.

| Family | Documents | Outstanding lines | Earlier records retained | Supporting paths |
| --- | ---: | ---: | ---: | ---: |
| RT-11 | 81 | 5,377 | 0 | 297 |
| RT-14 | 29 | 3,715 | 0 | 91 |
| RT-15 | 7 | 863 | 0 | 5 |
| RT-17 | 9 | 667 | 0 | 18 |
| RT-19 | 44 | 2,757 | 20 | 103 |
| RT-20 | 27 | 2,665 | 34 | 69 |
| RT-21 | 2 | 212 | 0 | 4 |
| RT-22 | 1 | 322 | 0 | 0 |
| RT-23 | 14 | 1,180 | 0 | 27 |
| RT-24 | 100 | 5,962 | 18 | 238 |
| RT-27 | 21 | 1,171 | 25 | 68 |
| Direction, guides, prototype and benchmarks | 6 | 444 | 0 | 8 |
| Total | 341 | 25,335 | 97 | 928 |

The [review](TOOLCHAIN-RESIDUAL-01/review.psv) groups related assertions
by the principal decision in each document. Each numbered row gives the
evidence class and scoped proposition, a disconfirming test or unsafe
inference, and the affected decision. The
[ledger](TOOLCHAIN-RESIDUAL-01/ledger.json) binds these 341 groups to
435 inclusive source spans, with exact path, Git blob, document SHA-256,
span SHA-256 over lines joined by LF, scope and reproduction status.
[Thirty-two narrower assessments](TOOLCHAIN-RESIDUAL-01/decisions.psv)
within 20 groups separate observations with different tests, including
operational and formal evidence. They use the parent document numbers
and original line numbers. They add no new documents or line credit.
The groups summarize related assertions rather than independently
replicating each nested measurement.

Of 341 documents, 291 were pending and 50 partial. The excluded records
are 49 workspace recovery, 23 migration and 25 RT-27 assessments. We
subtract the union of earlier spans. In documents 326 and 336 the
earlier records overlap at line 28 and lines 15–17 respectively.
Reproduction notes in partial documents support claims about scope or
reported replay only. The earlier findings keep their original weight.

The [package map](TOOLCHAIN-RESIDUAL-01/contexts.txt) associates
251 packages with reports that contain or reference them. The 928 paths
cover 918 distinct Git blobs. Identical bytes retain their roles. A
package citation can identify a comparator, input, or superseded record.
The 1,743 inline links retain the referring line, target, original blob
and literal fragment where resolved in public inventory. Neither the
links nor the shared packages certify independent execution. For 45
documents without a local package association, attribution relies on the
report and its available references. The four navigation records and
34 protocols or fixture inputs receive no experimental credit.

## Source consistency and historical applicability

The [builder](TOOLCHAIN-RESIDUAL-01/check.py) inspects path-labelled
SHA-256 fields in plain JSON, using declared producer roots for aliases.
It compares 370 in-direction fields and 548 other named fields against
the corpus, representing 301 distinct path and expected digest pairs.
Repeated fields are references to the same bytes. Of 918 comparisons,
908 agree directly. The ten differences are listed in the ledger with
expected and observed digests. Full historical checks explain each.

* **32 and 60**. Three cross-crate records and two linked-edit records
  pin the older incremental checker. The checker at `8b162e75` and
  `6a87c588` hashes to
  `721e8e52483c92a131faa18082e364f7b8e9ce731c68590773709de196c25ddc`.
  The corpus checker hashes to
  `b35b1a0427541849a9f3bd5b9d703afa20829453057d00e11bbcc63836f8334f`.
  The earlier runner compares the checkout bytes to its own source pin.
  The later runner calls that check with a research root defaulting to
  the working directory. A default replay from the corpus root cannot
  satisfy this equality. The separate server checkout does not supply
  those research bytes. This is a source precondition failure deduced
  from the check and actual bytes. No compiler invocation was attempted.
* **29 and 160**. The earlier PLAN and stage-3 registry match
  `f65b79c82e9399439205ff004d5fdf6b956442cc`. The stage-7 register
  matches `1a8ac7405b947119760204c0754011e14e1f59dd`. An evolving
  registry cannot replace these inputs.
* **153 and 229**. The earlier crash and canonical-layout receipts
  reference older impact_planning.py bytes. Git commits
  `5c502e33b1ea44d9963b68493cbcee6c86cc2204` and
  `e7d5181f72601f6c5e446beeb3b397bc90241fbc` respectively contain the
  identical receipt and that input. This establishes coexistence only.
  **138** compares equal crash cases and controls across the Darwin
  replay despite the changed planning module. Its nested generation
  record matches the earlier one. Equal outcomes do not establish
  identity of every input.

Other apparent mismatches disappear at the producer's path. The nested
Darwin crash inputs belong to sqlite-git-crash-recovery. The native
merge replay in **279** refers to the earlier driver fixture, including
its evidence.json. Both reported replay hashes equal that fixture's
actual ledger digest. Of twelve cases, three closed, three lost closure
and six were pending. The replay summary cannot replace its subject.

There are 7,067 additional file-labelled fields outside this path join.
The ledger retains counts by field and the originating hashed packages.
These include generated worktree, export, inventory and table digests.
No claim of reconstructing their underlying bytes follows. The scan also
does not enumerate every possible scalar, compressed map or unlabelled
reference. The [language review](RT-00-LANGUAGE-RESIDUAL.md)'s 104
unresolved producer references and the [management review](RT-00-MANAGEMENT-RESIDUAL.md)'s
six RT-35 records lacking separate support remain unchanged. Earlier
[formal findings](RT-00-FORMAL-RESIDUAL.md) remain at their own pins.

## Independently checked comparisons

Numbers below identify review rows. [Controls](TOOLCHAIN-RESIDUAL-01/controls.py)
record the exact extent of additional checks for 21 groups. Everything
else is scoped source assessment or attribution to archived evidence.

**9, 35, 71 — ordinary build versus other consumers.** All five recorded
server blobs agree across the three historical revisions, the corpus,
the previous isolated tip and fetched main
`dee9cf9e6024dabe69e74587fa616e13ca99aa63`. Source inspection confirms
build dispatch, native compilation, rustc selection and execution, and
the regular-static-archive restriction. The separate GNU thin-archive
discovery experiment cannot establish ordinary Toolchain acceptance.
Likewise **15** reports a Bazel HTTP cache consumer. It supplies no
ordinary LLMLang remote-admission observation.

In the archived ordinary build, both repetitions contain all six roles.
All twelve have a successful compiler event, result 41 and matching
reported 3,550,272-byte primary and 162-byte header identities. We
hashed the retained header text and checked the five producer source
objects. The consumed edit changes generated Rust, while unconsumed and
exact repeat preserve the edited translation. Median consumed warm build
time was 496.88 ms versus 385.16 ms clean. Two samples per role and no
observed native cache admission cannot estimate a population speedup or
a false-hit rate. The more limited proof, metadata and debug comparisons
in **31, 51–53, 60 and 68** retain their own separate boundaries.

**100, 111, 112 — context evidence.** We paired the archived task and
revision keys across arms and recomputed strict acceptance from exact
patch, rule visibility and scope. No model or grader was rerun.

| Study | Full first → final | Bounded | Incomplete | Stale |
| --- | ---: | ---: | ---: | ---: |
| Earlier live replay, eight revisions | 2 → 3 | 3 → 4 | 0 → 2 | 0 → 3 |
| Native qualification, two per arm | 0 → 0 | 0 → 0 | 0 → 0 | 0 → 0 |
| Explicit lookup evaluation, eight revisions | 6 → 6 | 7 → 7 | 0 → 4 | 0 → 3 |

The qualification returned Wait sixteen times. Its 2,408 input positions,
sixteen decoded tokens and sixteen stops account for 32 emitted positions
including stops and 2,424 recorded forward positions. The later evaluation
contains 51 calls. Bounded and full model wall times sum to 33.984 and
44.287 seconds respectively. Review CPU costs are separate. Two exact
stale guesses initially lack current evidence. The one-task advantage
in the later study cannot establish general model superiority.

**127, 149, 207 — client checks and recovery.** Across 252 distinct
editor coordinates each client retains 36 correct repairs. Range, token
and occurrence checks admit 26, twelve and zero wrong repairs respectively.
Recounting the five measured store pairs gives a 31.70 ms median SQLite
minus JSON uninterrupted commit delta. Subtracting marginal medians
would give 67.73 ms. Restart deltas after staged and published exits are
−8.56 and −20.07 ms. Neither store dominates every span. For both Git
backends, veto and kill leave retryable inspections. Only kill blocks
ordinary retry on locks. Later isolated settlement cannot count as
unassisted recovery or power-loss testing.

**175, 194 — wrong selection despite verification.** Both Git blob pins
match the original omission receipts. We joined selected entries and
public bindings through caller bodies, exact edges and constant providers.
Complete, omitted binding and omitted entry respectively give (38,38),
(38,37), (37,38) and (92,92), (92,91), (91,92). All six publications
record VERIFIED. Adding ten explicitly synthetic perturbations gives
sixteen status acceptances, fourteen with the edge roster, eight with
either single selector layer and two with the full rule. The case labels
supply the synthetic perturbations. No new publication was made.

**201, 228, 264, 295, 308 — graph and invariant checks.** The three-node
bootstrap denominator is 512 edge sets × eight presence masks × four
root choices. Adding 72 four-node and twelve register cases reconciles
16,468 statuses. In the caller model the exact gate removes the recorded
600 false accepts and 600 false refusals but leaves 9,945 unknown of
10,530. This comparison checks accounting alone.

A separate enumeration of 27 stores and twelve edits in both positions
reconstructs all 3,888 cases. All 1,458 footprint-independent cases
commute. Of 384 with valid base and parents, 24 exceed merged capacity.
For example, from (1,0,0), setting the last two cells separately to one
keeps each parent at two and leaves a merged sum of three in either
order. The archived Lean statement requires its support premises.
The finite calculation provides no new kernel check. The eight packet
digests distinguish an unavailable provider from a binding retarget.
Of 84 competing callee classifications, twelve are retarget conflicts
and 72 update/update. A uniform update prediction misses those twelve.

**319, 327 — storage limits.** Nine timing records cover three trials per
layout. The reported 34 reconstructions per layout imply 306 in the
timed batch. We checked the roster and arithmetic only. Full cache still
reads 20,342 metadata bytes per layout. Half cache decodes 256 records
in scan versus 128 in indexed and zip. Metadata validation and payload
savings answer different questions.

## Reproduction and remaining obligations

Run from the repository root with Python assertions enabled.

```sh
audit=research/research-management/RT-00/TOOLCHAIN-RESIDUAL-01
python3 -B "$audit/check.py"
python3 -B "$audit/validate.py" --original
```

The [validator](TOOLCHAIN-RESIDUAL-01/validate.py) enumerates the original
tree independently, subtracts prior coverage, checks source and receipt
joins and rejects 25 mutations. Full mode needs the historical objects
named in the receipts, the two coexistence commits above and the fetched
main revision. In particular the linked-edit baseline is
`6a87c588821c7daa4be01480b8787709132f947e`. Omitting `--original`
skips the historical comparisons. Both commands passed in full. No
compiler, model, proof, Git fault experiment or service was re-executed.

The ledger's `outside` field retains **631 documents** (578 pending,
53 partial), **48,391 lines** and **2,754 supporting candidates**.
Runtime and systems is largest at 230 documents, 15,431 lines and 1,154
candidates. Semantic representation has 152 documents and compiler and
translation has 138. The residual includes smaller directions and
cross-cutting material. This partition supplies evidence to both open
criteria without declaring global completion.
