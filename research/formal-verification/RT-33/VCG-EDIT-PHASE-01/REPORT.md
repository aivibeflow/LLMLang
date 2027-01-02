# RT-33 consumed provider edits and ordinary verification costs

**VCG-EDIT-PHASE-01 · vcg-08-paired-benchmark · 2026-12-25 · partial**

Weakening a consumed postcondition changed the ordinary caller from
VERIFIED to UNKNOWN even though the provider still returned 7. Rebinding
to a negative implementation under that same weak promise produced a
confirmed source failure. Both changes blocked publication. Rebuilding in
an independent daemon reproduced each outcome. A direct binding conflict
and a composed invariant conflict also survived the controls below.

## Question, scope and provenance

Can incumbent verification mask a change in a consumed premise or
implementation, and what work remains after a cache hit? A stale pass,
different fresh disposition, missing call or wrong public assumption would
falsify the bounded result. This extends the [family matrix](../VCG-FAMILY-MATRIX-01/REPORT.md)
and [checked increment](../CHECKED-INCREMENT-01/REPORT.md) with ordinary
dependency edits. The [native split study](../RT-33-VCG-SPLIT-LOOP-RANK.md)
supplies loop shapes and a bounded evaluator. This study measures rebinding
and fresh comparison on those shapes. No prior execution is counted again.
The baseline is #1098 at bb00c4bf1321cd2c955b7d7019d7dd63956905a6.
All registrations were pushed to work-1098-vcg-edit-phase-dec25. Preserve
these ancestor commits for review. The isolated pushes establish publication
on that branch. Independent integration on #1098 remains for the reviewer.

| Published input or amendment | Commit | Scope |
|---|---|---|
| [Protocol](protocol.md) | 7ca06135c9b84167ed1f13ed43d6c65b19a3d845 | 5 repins, negative provider, 2 state shapes and 2 loops, one pair per build |
| [Scalar admission amendment](adaptation-protocol.md) | 759717feb83ed5855be82f7fd913e5180ae2c385 | add finite subtraction controls after frontend refusal |
| [Export and rebind supplement](supplement-protocol.md) | 6c0752f01ce68341150b547dc92d3db83060e150 | separate export-bearing cases and compare-and-swap |
| [Memory correction](memory-protocol.md) | 08cada38658e7f35001101c48203406c473278d3 | repeat both full sequences with parent PID sampling |
| [Native loop inputs](split-protocol.md) | 7924378a06f897bccc4649df75d8b237c896a237 | retained reference and four edited generic implementations |
| [Checker spans](spans.py) | 9f4073638f30c05f696a2b8141603ef22340b434 | repeat all native cases with separate payload and encoding timers |

The initial collector print failed after provider 1. The parent and countdown
qualification then exposed scalar admission. The [partial stock run](pilot.gz)
using the [pre-amendment collector](pilot.diff) stopped at that same
ValidationFailed, with 56 returned previews retained (93.524 s). These
partial attempts are outside the balanced comparisons. Costs of early
unarchived qualification, builds, startup, authoring, commit and shutdown
are unavailable. The first contract and structure cases began under the
original registration. The subsequent additions are exploratory adaptations.
No held-out or human observations. Use the pins in [SHA256SUMS](SHA256SUMS)
with the source tree above. Stock was built at ac4a5b4170b7c2a13bd58ad1311ccafa084020fd
with identical draft tree. Both new builds used disposable copies. No change
to the product, registry statuses, ADRs or normative rules.

## Method and independent semantics

~~~mermaid
flowchart LR
  A[Verify and commit provider] --> B[Import unchecked snapshots]
  B --> C[Verify v1 twice]
  C --> D[Repin existing demand revision]
  B --> E[Fresh daemon authors target directly]
  D --> F[Two previews and commit attempt]
  E --> F
  F --> G[Compare roles, calls and emitted assumptions]
  H[Interval and transition oracle] --> G
~~~

[Ordinary collector](run.py) and [supplement](extra.py) use memory MCP,
language 2.5.8.1.1. Cold means first verification in a new catalog after
authoring. Repeat means the same workspace revision. Edit follows two base
previews. Fresh uses the same dependency imports and target pin without
verification of v1. State, subtraction and native controls likewise rebuild
the same two revisions without incumbent verification. State adds a sibling
because the two structural revisions are immutable. Snapshot IDs can differ
across rebuilt catalogs. Compare exact implementation and contract pins,
checks, counterexamples, call rows, Boogie digests and state roles, omitting
reuse annotations. Source operations, applied revisions, manifests, imports,
preview responses, timings, commit results and paired published rows are
in the gzip JSON files. The fresh stock and observer paths share the compiler.

[Audit](audit_edit.py) checks source constants and public bounds independently,
interprets actual nullary scalar proof inputs with checked I32 arithmetic
and call intervals, and validates the selected Boogie required declaration
and call. A provider must meet its exact post and that interval must imply
its public guarantee. For demand, every result in [public lower, 2147483647]
must be nonnegative. The only counterexample needed at lower −1 is −1.
For structures, intersect the two bounds on the same projected I64 field,
checking both component paths, rule hashes, conflict or witness and emitted
assertions. This is finite correspondence testing with shared lowered inputs.
A wrong lowering outside the inspected shapes could pass.

## c3 results and negative evidence

Each of four complete main-plus-supplement captures has 47 subjects measured
twice. There are 12 matched edit/rebuild pairs per capture, with repeated
subjects across captures. The [phase ledger](phases.csv) includes 376 previews.
Per capture there are 64 VERIFIED, 26 REJECTED and 4 UNKNOWN, 182 scalar
check rows with body and refinement, 36 call rows, 72 state compatibility
and 44 composition rows. The two observers each captured 39 emitted Boogie
programs with 89 check rows. The rest use earlier emission or have no
scalar role. No missing selected roles, stale VERIFIED outcomes, false
decisive accepts/rejects or edit/rebuild disposition differences were found.
The UNKNOWN cases are unresolved modular failures.

| supply revision from v1 | Returned value and public minimum | Caller | First edited verdict hits / misses | Emitted BPL bytes |
|---|---|---|---:|---:|
| 2 equivalent addition | 5 + 2, 0 | VERIFIED | 0 / 3 | 4670 |
| 3 same body | 7, −1 | UNKNOWN | 1 / 2 | 4422 |
| 4 same body | 7, 1 | VERIFIED | 1 / 2 | 4416 |
| 5 alternate binding | 8, 0 | VERIFIED | 0 / 3 | 4416 |
| 6 negative implementation | −1, −1 | REJECTED | 0 / 3 | 4442 |

v3's postcondition diagnostic replayed 7 and remained unconfirmed. v6
replayed −1. v3 and v4 reuse the exact implementation role, while the
public and caller roles change. Each fresh consumer missed all three.
The separate v7 provider promised nonnegative and returned −1, failing
refinement before publication. The supplemental stale expected binding
returned Conflict. Rebinding v1 to 8 with the correct old hash retained
the interface and reproduced v5. Each capture checks 153 published run
records, including 24 call compatibility rows with exact callee and required
postcondition. These are run records from repeated requests.

Both state forms admit 0. Adding the incompatible outer bound below 0
left each contract separately inhabited and rejected the joint composition.
Initial commits failed the export precondition. The supplemental constant
export allowed both positive publications and brought all four negative
commit attempts to VerificationFailed. On each initial state shape the
edit sent 596 SMT bytes against 1472 on rebuild and 319 on either repeat.
The two countdown variants had eight refused apply attempts per capture
(two per variant per arm), before any loop obligation. The unrolled
subtractions yielded 0 and 3 and correctly separated. No scalar termination
claim follows.

### Native loop and checker boundary

[Native collector](split.py), [loop ledger](loop.csv) and [independent
audit](audit_loop.py) cover another 26 previews each on stock, observer
and second observer. Each has 10 VERIFIED reference previews, 12 UNKNOWN
countermodel reports and 4 UNSUPPORTED. The reference committed, and all
eight edited/rebuilt target commits failed verification. The old unbound
body survives as a separate verified role. The audit checks the new hash,
both target roles where admitted and the retained old role. A noncanonical
equivalent expression had no selected target wire. Even on a fresh graph
the old reference query must be distinguished from an absent new one.

On each captured selected query the prior evaluator checks all four
disjuncts over 118 heads, including six maximum-Usize probes. Stutter
and skip each violate 37 miss heads. In 21 skip violations the index
remains in bounds and rank decreases. Repeating the tail violates 44
terminal heads. The reference has zero violations. This assumes a stable
slice and returning callback. No fresh Lean or total termination proof.
For skip the edited first request started one Z3 check versus three fresh.
Each repeat started one.

Only first_iterator_event(value) issued a Boolean certificate. Every
capture had nine generations and 17 replays, with no split certificate.
The audit recomputes the key from language, registry and exact query,
checks the payload and evaluates the false assertion for both valuations.
The second observer records 26 actual Query::check spans totaling
268549 ns, including fresh checks. The reference first/repeat pair took
7975/6606 ns inside that checker. The [second build](spans.py) separately
times split_conditions including parsing (88.261 ms total) and nested final
formatting (0.423 ms). These aggregate over retained and new roles. Its
30 direct checks took 633.539 ms, with 24184 emitted bytes. Stock,
first observer and second observer wall sums were 4.437, 3.251 and
3.686 s and sampled tree maxima were 56640, 56500 and 57112 KiB.

### Separate arithmetic controls

[Detached](detached.py) uses the earlier common universal encoder with
one-unit shifted signed bounds. The state intersection reduces to testing
0 only for these exact half-lines. The 28 projections include singleton
body sanity checks, refinement, modular intervals, intersections, descent
and bounded postconditions. Simple singleton checks carry little independent
source evidence. Two fresh processes per goal per route yielded 42 Why3
Valid and 14 Unknown (sat), and 42 Z3 unsat and 14 sat. No false decisive
results or missing invocations. Why3 uses the same Z3. These calls share
a projection and do not establish independent source translation.
Median command times were 341.296 and 14.502 ms respectively. Totals were
20.970 and 0.887 s with wait4 maxima 41832 and 30720 KiB. These are
process accounting peaks, separate from the daemon tree samples.

[Off-path checker](reflect.py) tests threshold partitions, singleton
claims and finite transitions including a repeated state. Median parse
and check times over 28 certificates were 4126.5 ns fresh and 3629.5 ns
on reuse. These Python witnesses bind arithmetic projections only.
The audit rejects 84 changed input, verdict and point mutations plus
11 archive controls including duplicated or missing roles, stale publication,
changed witnesses, strengthened premise and fabricated replay. These are
offline discrimination controls. The actual stale binding and failed
commits above exercise ordinary MCP.

## c4 phase boundaries and cost

[Disposable observer](build.py) records emitted proof inputs and scripts.
[Recomputed totals](totals.txt) use interval union for generator events.
Body encoding nests in lowering and covers emitter.block only. Composition
encoding builds the joint field declarations and assertions. Solver spans
include driver work (Boogie and Z3 or direct Z3). They exclude preparation
and can omit follow-up model retrieval. Wall spans cover the client verify
request, including overhead. Blanks indicate no measured span. Zero wire
bytes mean no observed new serialization, and stock has no wire probe.
There were no certificate events in the main and export supplement.
Costs overlap and must not be added as disjoint phases.

| Capture | Verification wall s | Generator s | Solver s | Sample maximum KiB |
|---|---:|---:|---:|---:|
| Stock initial | 138.617 | 2.961 | 76.484 | 34824 daemon |
| Observer initial | 57.855 | 1.218 | 31.022 | 34776 daemon |
| Stock PPid | 141.714 | 3.319 | 77.832 | 107100 tree |
| Observer PPid | 92.495 | 2.040 | 50.398 | 106260 tree |

[Corrected sampler](memory.py) visits PPid links and sums RSS with 2 ms
sleep between samples. It can miss short peaks, double-count shared pages
and add load during verification. The initial kernel lacked per-thread
children files. The corrected observer saw two or three processes in every
request. All four runs agreed on per-request generation, verdict and solver
counts. Per capture, 424/163 generation hits/misses, 160/138 verdict
hits/misses, 46 Boogie actions and 54 direct Z3 checks. Both observers
captured 131933 BPL and 16080 SMT bytes. All 32 verified repeats avoided
solver work. All 15 other repeats still invoked a solver.

| Weakening v3, PPid observer | Wall ms | Generator ms | Body encoding ms | Solver ms | KiB |
|---|---:|---:|---:|---:|---:|
| Cold | 1855.743 | 50.599 | 0.0275 | 1084.285 | 102904 |
| Warm | 343.741 | 0.367 | — | — | 67504 |
| Edit | 1944.379 | 41.154 | 0.0202 | 1383.973 | 106260 |
| Edit repeat | 1594.104 | 0.338 | — | 1151.682 | 105592 |
| Rebuild | 2005.483 | 50.833 | 0.0319 | 1145.760 | 102564 |
| Rebuild repeat | 1452.946 | 0.219 | — | 1071.771 | 104304 |

For the 12 stock PPid pairs the median first edit minus rebuild was
−469.261 ms with range −2311.709 to +53.650 ms. Repeat median +14.294 ms
ranged from −156.278 to +209.165 ms. These are descriptive paired ranges.
Fixed order, correlated variants, concurrent workers on different pinned
CPUs and warm OS caches preclude a speedup or population interval claim.

## Decision and remaining tests

The [registered study](../../../research-management/registry/stage-2.json)
retains c1 and c2 unchanged. **c3 remains open.** No independent full
source Why3 route, general recursion, total callback termination or clean
deployment comparison. Next run the same pinned edits through independently
derived source VCs with an explicit rank and missing-role rejection in a
runtime-free deployment image. **c4 remains open.** No common full encoder,
solver-only high water or product checker for split and scalar composition.
Instrument exact serialization, solver and checker boundaries on those
routes under balanced repeated schedules. This is exploratory evidence under
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Reproduction

From this directory on CPython 3.12, run the offline checks below.
[Fresh collection](replay.sh) needs the pinned Linux tools, offline cargo
cache and separate output directory. Raw primary archives are stock.gz and
observer.gz with supplement- counterparts. PPid captures use pp-run- and
pp-extra- prefixes. Native captures use split- prefixes. Detached and
reflect files store the separate arithmetic routes. Compare verdicts and
roles on fresh captures. Timings, workspaces and binary digests can vary.

~~~sh
set -eu
sha256sum -c SHA256SUMS
python3 -B audit_edit.py > /tmp/edit-results.csv
cmp phases.csv /tmp/edit-results.csv
python3 -B totals.py > /tmp/edit-totals.txt
cmp totals.txt /tmp/edit-totals.txt
python3 -B audit_loop.py > /tmp/edit-loops.csv
cmp loop.csv /tmp/edit-loops.csv
~~~
