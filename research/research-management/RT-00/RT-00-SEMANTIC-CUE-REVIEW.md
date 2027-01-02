# RT-00 semantic review of the final strong-cue cohort

- **Registry study ID** `corpus-reconciliation`, criterion c4.
- **Experiment** RT-00-SEMANTIC-CUE-REVIEW-01.
- **Baselines** Original queue `c85c8a892d035670601ee456259013083dc5a555`, final tranche adjudication `ed47c9fde55b0fa52cc119adaf37ef195a5fb6af`, applicability review `bd87b16ad9690f912fdb02d22f63f78a082d2fdb`.
- **Evidence** Pinned source readings, independent finite reconstructions and the maintained Python test file.
- **Decision status** No design or authority decision requested.

## Problem and scope

The [corpus reconciliation criterion](../registry/stage-0.json) asks for the
32 remaining flagged pairs and semantic checks beyond the text screen.
A sentence can mention contradiction, deprecation or replacement when it
describes a model, a faulty candidate or a historical result. Different
words can also describe incompatible claims. Exact source bindings make it
possible to inspect which proposition is asserted and whether both
statements concern the same subject, observation, profile and revision.
The [preregistration](SEMANTIC-CUE-REVIEW-01/scope.md) fixes the queue and
the complementary source blocks from the previous 157-block review.

## Checks and findings

| Check | Falsifier | Observed result | Remaining scope |
| --- | --- | --- | --- |
| Recover the last 32 pairs and bind both endpoints. | A duplicate, missing, added, unbound or already adjudicated pair. | The original 138 nomination keys contain earlier disjoint tranches of 26, 29 and 51. The exact difference has 32 pairs and 64 endpoint marker occurrences. All 64 markers resolve uniquely at the applicability pin. Six marker occurrences are on a changed PLAN line and retain its original inventory scope. | The 411 remaining adjacency-only pair readings belong to a separate stratum. |
| Read the meaning of the original unbound cues. | An uncovered block or incompatible present claim that the reading treats as mere wording. | Read all 222 blocks outside the prior research-management census. The role ledger records 115 proposed rules, methods or examples, 92 measured or formal fixture statements, 10 lineage or context statements, four versioned third-party references and one externally attributed source. The source-role reading did not identify an incompatible same-profile result in the measured comparisons below. | No external source was accessed. Role classification is a scoped reading and does not independently reproduce every claim in a block. |
| Test claims across scope and chronology. | A finite observation differs from the reconstructed property, or the current fixture does not support published present coverage. | The zip, wake and Git observations reconcile with independent reasoning on the named finite inputs. The exact current QF_LIA test file passes 30 tests. Scenario 32 preserves historical wording for 27 compatibility-fixture tests and an older decoder task, alongside a later implementation and CI reference. | Archived timestamps and report wording do not establish which historical environment produced an unlabeled count. Record unresolved attribution and any future broader discrepancies under c5. |

The [original strong-cue review](RT-00-STRONG-CUE-QUEUE-CLOSURE.md) gives
19 compatible-scope dispositions, 10 navigation relationships, two scoped
supersessions sharing one historical run attribution gap, and one
chronological extension. The [unbound-cue recovery](RT-00-UNBOUND-CUE-RECOVERY.md)
found exact destinations for eight original blocks and read the source
roles of 157 blocks in research management. The new role ledger records the
222 other blocks and retains their original source, blob and line ranges.
The 32 pair dispositions and 222 source roles are different units. A new
lexical search at a later revision would produce a different population.

~~~mermaid
flowchart LR
    A["138 frozen strong-pair nominations"] --> B["106 adjudicated in three earlier tranches"]
    A --> C["32 final pairs"]
    C --> D["Rebind both endpoints at the applicability pin"]
    E["379 frozen unbound cue blocks"] --> F["157 prior source-role judgments"]
    E --> G["222 complementary judgments"]
    D --> H["Compare exact scopes and underlying evidence"]
    G --> H
~~~

The diagram separates adjudicated pair identity from the role of a source
block. The runner independently reconstructs the partition and validates
the two kinds of source identity, while a separate source-role review identifies the
different claims.

## Semantic comparisons and attribution

- **Local bounds and shared length.** A local length bound on each argument
  admits unequal lengths. A shared index requires both lengths to match.
  For Boolean strings of lengths zero through four, there are 31 strings
  and $31^2 = 961$ ordered pairs. The stricter condition admits
  $\sum_{i=0}^{4} 4^i = 341$ pairs, leaving 620 whose prefix zip truncates.
  Trying each of five declarations creates 4,805 cases. The underlying
  example explains why a local array bound cannot replace a relational
  constraint for complete pairing. [Length comparison](../../language-design/RT-04/RT-04-LENGTH-REFINEMENT-AND-DEPENDENT-ZIP-2026-11-25.md)
- **Threaded wake and assignment cleanup.** Independently construct the
  $2 \times 3 \times 3 \times 4 = 72$ histories and check the archived trace
  has exactly three polls, a destructor entry before readiness and a stable
  terminal state. In 54 histories the obsolete waker was signaled and both
  wrong-current-waker controls fail. The tested wake positions are two body
  intervals. They do not describe a separate pending cleanup phase in the
  assignment. [Wake experiment](../../language-design/RT-01/RT-01-T33-THREADED-WAKE.md)
- **Git reference visibility and retained receipts.** Reconstruct 308
  schedule rows across four Git profiles and check their stored vectors.
  All 96 pinned reads are coherent, including 44 whose receipts are no
  longer current by recheck. There are 56 mixed unpinned reads across the
  profiles. All profiles report old refs at the prepared boundary and new
  refs after commit. That boundary measurement does not establish
  atomicity for readers taking multiple reads at different times.
  [Multiref experiment](../../toolchain-and-collaboration/RT-19/RT-19-COHERENT-MULTIREF-READS-2026-11-25.md)
- **QF_LIA renderer and decoder chronology.** Scenario 31 scopes its
  supersession to the first textual query representation. Scenario 32's
  typed structural digest and transport digest have distinct subjects.
  Its header now says 30 focused tests, while §5 calls a 27-test
  compatibility-fixture run the latest confirmed one and §6 lists adding a
  decoder as remaining. §7 reports the decoder and pinned CI, and its
  decoder source exists at this applicability pin. The current 30-test
  Python run confirms the maintained profile, while the historical 27 and
  later Lean claims retain their own provenance. The Lean CI run was not
  repeated in this review. [Scenario 31](../../formal-verification/RT-07/RESEARCH-SCENARIO-31-STRICT-QF-LIA-PROFILE.md)
  · [Scenario 32](../../formal-verification/RT-07/RESEARCH-SCENARIO-32-CANONICAL-TYPED-RELATIONAL-QUERY-IR.md)
  · [Pinned decoder source](../../PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding/LLMLangLogosBinding.lean)

## Reproduction and remaining work

Use Git 2.56.1 and CPython 3.12.14 in the full checkout at the declared
applicability pin or a descendant with identical QF_LIA test and source
inputs. The [role ledger](SEMANTIC-CUE-REVIEW-01/roles.tsv) records the manual
classifications and the [receipt](SEMANTIC-CUE-REVIEW-01/evidence.json) binds
them to exact historical blocks. The separate executable verification and
enumerations check selected claims rather than verifying that prose agreed
with the labels. Categorical counts are represented in the table and
diagram.

~~~sh
study=research/research-management/RT-00/SEMANTIC-CUE-REVIEW-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "/tmp/semantic-cue-$seed.json" || exit 1
  cmp "$study/evidence.json" "/tmp/semantic-cue-$seed.json" || exit 1
done
~~~

This completes c4 for its fixed flagged population and complementary
semantic checks. Criterion c5 remains open for the full outstanding
discrepancy inventory, including historical link-run attribution, indirect
relationships, inaccessible sources and upstream snapshot coverage. A
different endpoint, conflicting observation, or exact altered test count
would reopen the affected disposition. No accepted specification,
historical report or archive artifact changes. Hosted Mermaid rendering
and an independent human re-read of the 222 role judgments remain pending.
