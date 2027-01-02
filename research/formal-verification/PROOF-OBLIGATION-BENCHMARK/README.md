# Proof Obligation Benchmark — seed corpus and infrastructure

**Status:** proposed, non-normative experimental corpus; not independently adjudicated. Tracks [LL-029 / #393](https://github.com/aivibeflow/LLMLang/issues/393) and [RT-33 / #390](https://github.com/aivibeflow/LLMLang/issues/390). Design: [taxonomy and evaluation plan](../RT-33/PROOF-OBLIGATION-BENCHMARK.md).

The [ordinary Toolchain routing replay](TOOLCHAIN-ROUTING.md) matches two exact case routes and tests native source-confirmed witnesses and unsupported admission.

The [frozen case and route index](CASE-ROUTE-INDEX.md) independently audits 13 of the 40 case families. The [POB-039 replay](POB-039-FINITE-JOINT-DISTRIBUTION.md) separates pointwise decisions, joint law and marginal counts.

The [POB-025 index replay](POB025-GUARDED-INDEX.md) checks admitted slice accesses and exact verifier refusals. The [POB-026 arithmetic replay](POB026-CONDITIONAL-ARITHMETIC.md) separates range from exact value. The [POB-028 frame replay](POB-028-MANAGED-FRAME/README.md) checks neighboring state and role separation in the managed region. The [POB-033 journal replay](POB033-JOURNAL-RECOVERY.md) checks persisted state after process exit and recovery.

The [POB-036 strict F64 replay](POB-036-STRICT-F64.md) compares identity, two bitcasts and arithmetic on seven special values.

The [POB-037 commit marker](POB-037-COMMIT-MARKER.md) compares committed and prepared observations across exact SQLite restart cuts.
The [POB-038 inert-generation replay](POB-038-INERT-GENERATION.md) compares full and weakened contracts against all 36 pairs of numeric descriptor states.
[POB-040 logical work replay](POB-040-LOGICAL-WORK.md) separates work from outer item count using native observer traces and a checked scalar refusal.
The [40-case route census](CURRENT-ROUTE-CENSUS.md) distinguishes 25 ordinary anchors including the separately checked POB-040 supplement from 15 gaps.
[40-case obligation-level audit](C3-OBLIGATION-AUDIT.md) distinguishes 34 exact and 14 conditional bounded obligations from eight strict projections at the audit checkpoint.
The [residual review](C3-RESIDUAL-REVIEW.md) checks each of the eight strict projections against later exact inputs and leaves three open. The [POB-006 symbolic cleanup replay](POB006-SYMBOLIC-CLEANUP.md) qualifies the one-resource ordinary profile and leaves the original general symbolic order obligation open. The [typed copy address replay](POB025-COPY-ADDRESS.md) exercises separate address and value checks while direct slice obligations remain unsupported. The [emitted MIR replay](POB006-EMITTED-MIR.md) independently reconstructs the exact native cleanup observations from generated control flow while preserving the missing formal O1 role.
[POB-001 bounded sum replay](POB-001-BOUNDED-SUM.md) records scalar proof and refusal across the 40-list cohort and separates native typed behavior from unsupported typed proof.
[POB-002 first-match replay](POB-002-FIRST-MATCH.md) checks the ordinary typed first-match route and distinguishes an explicit modeled failure from the unsupported last-match route.
[POB-003 bounded sort replay](POB-003-BOUNDED-SORT.md) checks ascending ordering and multiplicity separately across the finite roster and retains the unsupported typed proof outcome.
[POB-004 reversal frame replay](POB-004-REVERSAL-FRAME.md) admits the bounded scalar and fixed-state frame and rejects an isolated outside write while preserving native slice observations.
[POB-005 tree rotation replay](POB-005-TREE-ROTATION.md) checks all ten finite typed tree constructions, rejects both structural faults and retains the symbolic proof boundary.
[POB-006 ordered process replay](POB006-ORDERED-PROCESS.md) exercises required process-case admission on real descriptor closure at both boundaries and preserves the symbolic primitive assumption.
[POB-020 sequentially consistent counter replay](POB-020-SC-COUNTER.md) checks both atomic increment placements under their assumptions and matches the split-update counterexample against the independent schedule oracle.
[POB-011 inert public output replay](POB-011-PUBLIC-OUTPUT.md) checks equal public results and distinct fidelity and precondition refusals.
[POB-022 abstract trace replay](POB-022-ABSTRACT-TRACE.md) distinguishes public value from encoded abstract step count across two exact calls.
[POB-023 linked countdown replay](POB-023-LINKED-COUNTDOWN.md) checks all complete six-step traces through ordinary pinned calls and preserves the unsupported original while monitor.
[POB-025 direct-source model](POB025-DIRECT-SOURCE-MODEL.md) checks the guarded direct template and a repeated-byte counterexample with separate modeled O1 and O2.
[POB-025 typed index witnesses](POB-025-TYPED-INDEX-WITNESSES.md) checks the exact shifted selected address and returned byte, including equal bytes at different safe positions.
[POB-027 conditional reassociation replay](POB-027-CONDITIONAL-REASSOCIATION.md) checks grouping and exact result independently and confirms distinct effects of widening body and public domains.
The [POB-029 owned budget replay](POB-029-OWNED-BUDGET.md) checks scalar budget and cleanup obligations alongside real bounded descriptor closure.
[POB-031 periodic progress replay](POB-031-PERIODIC-PROGRESS.md) checks local scheduler transitions and independent bounded completion on all admitted recurring periods.
[POB-032 publication visibility replay](POB-032-PUBLICATION-VISIBILITY.md) checks twelve exact finite rows and records actual initialized publication and earlier-flag controls on the hosted route.
[POB-033 ordinary journal replay](POB-033-ORDINARY-JOURNAL.md) checks prior capture and rollback obligations and joins 30 archived persistent histories.
[POB-034 public tag replay](POB-034-PUBLIC-TAG.md) compares exact finite allow and refusal policy outcomes on inert public labels.
[POB-035 overlapping queue replay](POB-035-OVERLAPPING-QUEUE.md) tests FIFO behavior and admissibility of a proposed order separately in the ordinary scalar proof route.
[POB-039 ordinary joint gate replay](POB-039-ORDINARY-JOINT-GATE.md) checks joint histogram and finite product comparison in actual ordinary source over all 256 rosters.
[POB-040 exact source scanner replay](POB-040-SOURCE-SCANNER.md) binds count and budget proofs to the same executable finite scanner and retains the original unsupported while boundary.

The [POB-030 quorum replay](POB030-QUORUM-AGREEMENT.md) compares exact majority and agreement scope across all 64 three-voter mask pairs.

The [POB-010 arithmetic route](POB010-ARITHMETIC-ROUTING.md) checks the complete bounded reassociation inputs and source-confirmed subtraction refusal.

The [POB-009 bounded progress replay](POB009-BOUNDED-PROGRESS.md) checks both deadline completion and its service event.

The [POB-008 sequential FIFO route](POB008-SEQUENTIAL-FIFO.md) exercises all original queue histories. The [POB-023 countdown trace](POB-023-BOUNDED-COUNTDOWN-TRACE.md) distinguishes verified local step behavior, bounded stutter and unsupported linked proof.

The [POB-012 four-bit route](POB012-FOUR-BIT-ROUTING.md) checks the complete finite signed domain and real wrapped-overflow refusal.

The [POB-014 option route](POB014-OPTION-ROUTING.md) compares ordinary typed presence and a scalar verified tag, including the present-zero mutation.

The [POB-015 rational route](POB015-DEFINED-DIVISION.md) checks the defined division representation, and the [POB-018 rounding route](POB018-NEAREST-EVEN.md) checks nearest-even on its exact half-grid.

The [POB-016 call precondition route](POB016-CALL-PRECONDITION.md) separates legal source calls from equal scalar outcomes after an illegal negative argument.

The [POB-017 durable retry replay](POB017-DURABLE-RETRY.md) separates repeat responses from the effect on persisted credit.

The [POB-019 exact mass route](POB019-EXACT-MASS.md) checks four actual caller occurrences and an explicit uniform measure.

The [POB-021 wire default replay](POB021-WIRE-DEFAULT.md) follows real immutable reader revisions. The [POB-006 ownership replay](POB006-NATIVE-OWNERSHIP-CLEANUP.md) observes owner release before and after the checked scope. The [POB-007 transfer composition replay](POB-007-TRANSFER-COMPOSITION.md) compares exact rollback and frame checks across three proof routes.

## Reproduce

From the repository root, Python 3.11+ (standard library only):

```sh
python research/formal-verification/PROOF-OBLIGATION-BENCHMARK/run.py run > /tmp/pob-smoke.json
python research/formal-verification/PROOF-OBLIGATION-BENCHMARK/test_runner.py
python research/formal-verification/PROOF-OBLIGATION-BENCHMARK/run.py blind > /tmp/pob-stage-b.json
```

The smoke runner enumerates explicit finite input domains, verifies positive reference models and rejects mutations using separate predicate/oracle logic, reports first counterexamples, content hashes, and taxonomy label counts. A successful finite test is **bounded_pass**, never an unbounded proof. A counterexample refutes only the specified abstract claim within its declared scope; the smoke does not establish correspondence to LLMLang. Cases are development examples, not secret evaluation data; public answers and oracles must not be included in model prompts.

## Seed inventory

| Case | Subject | Scope |
|---|---|---|
| [POB-001](cases/POB-001.json) | Sum | All lists of length 0..3 over -1,0,1. |
| [POB-002](cases/POB-002.json) | First match | Lists length 0..3 over -1,0,1; target in -1,0,1. |
| [POB-003](cases/POB-003.json) | Sorting | Lists length 0..3 over -1,0,1. |
| [POB-004](cases/POB-004.json) | Range reversal | Lists length 0..3 over -1,0,1; all legal endpoints. |
| [POB-005](cases/POB-005.json) | Tree rotation | Strictly increasing triples drawn from -2..2; single left rotation at root. |
| [POB-006](cases/POB-006.json) | Ownership cleanup | 0..3 resources with unique IDs; optional failure after acquisition; abstract cleanup trace. |
| [POB-007](cases/POB-007.json) | Atomic transfer | Balances 0..3, amount 0..4, injected failure boolean; mathematical integers. |
| [POB-008](cases/POB-008.json) | FIFO queue | All operation sequences length 0..4 of enqueue 0, enqueue 1, dequeue; sequential histories only, not linearizability. |
| [POB-009](cases/POB-009.json) | Bounded progress | Three ticks, service choice at each tick; continuously pending until service; admitted traces contain service within first two ticks. |
| [POB-010](cases/POB-010.json) | Algebraic reduction | All triples over -2..2; mathematical integers. |
| [POB-011](cases/POB-011.json) | Capability isolation | Public input and secret in 0..2; no read capability; pairwise comparison of secret choices. |
| [POB-012](cases/POB-012.json) | Checked addition | All pairs in -8..7. |

The first twelve cases have a reference and incorrect mutation; the [second cohort](COVERAGE-AND-REVIEW.md) adds twelve cases with a reference, incorrect mutation and alternative valid candidate. Label counts are not a measure of semantic adequacy: sequential FIFO is only a prerequisite for concurrency evaluation, not linearizability; bounded progress is not general fairness; cleanup is not an ownership type system. The initial oracle code is trusted test infrastructure and requires independent review.

## Second cohort

| Case | Subject | Scope |
|---|---|---|
| [POB-013](cases/POB-013.json) | Non-vacuous precondition | Integers -2..4. |
| [POB-014](cases/POB-014.json) | Typed option elimination | None and integers -1,0,1; tagged abstract values only. |
| [POB-015](cases/POB-015.json) | Defined division | Numerator and denominator -2..2; exact rational arithmetic. |
| [POB-016](cases/POB-016.json) | Caller/callee precondition | Finite integers -2..2, one call and no side effects. |
| [POB-017](cases/POB-017.json) | Idempotent retry | All delivery sequences length 0..4 over IDs 0,1; lost acknowledgements modeled only by repeated delivery; single durable atomic receiver. |
| [POB-018](cases/POB-018.json) | Binary rounding boundary | Exact halves n/2 for n=-7..7. |
| [POB-019](cases/POB-019.json) | Finite probabilistic guarantee | Exactly four equally likely outcomes, all enumerated; no PRNG independence claim. |
| [POB-020](cases/POB-020.json) | Concurrent lost update | All six interleavings of two threads, each with read then write; initial zero; atomic reference linearizes at write; sequential consistency only. |
| [POB-021](cases/POB-021.json) | Wire migration default | IDs 0,1; enabled absent,true,false; no unknown fields in model. |
| [POB-022](cases/POB-022.json) | Trace non-interference | Public and secret bits, explicit abstract observation (value, steps); no wall-clock claim. |
| [POB-023](cases/POB-023.json) | Termination measure | Starting n=0..5; examine up to six transitions; no unbounded theorem. |
| [POB-024](cases/POB-024.json) | Dropped translation constraint | Integers -2..4; predicate-level correspondence only. |

See [coverage and review](COVERAGE-AND-REVIEW.md) for hand-derived witnesses, exact source crosswalk, remaining gaps and independent review gate.

## Third cohort: executable coverage target

See [finite coverage matrix](COVERAGE-MATRIX.md) for POB-025–040 and the explicit 80-cell target. Run `python research/formal-verification/PROOF-OBLIGATION-BENCHMARK/run.py coverage` to check the witnesses. All cases remain public development fixtures; coverage is bounded and proposed.

## Extended coverage and generation

See [coverage v2 and the deterministic generator](COVERAGE-V2.md): a multi-axis gap inventory, candidate 300-cell interaction matrix, and an executable finite formula generator with separate direct oracle. The original 80-cell gate remains unchanged. See also the [finite transition generator](TRANSITION-GENERATOR.md) for state, memory, resource, effect and trace profiles, and the [structural and system generator](SYSTEM-GENERATOR.md) for bounded heap graphs, protocol failures, multi-component guarantees and foreign-buffer models.

## Recursive and higher-order profile

See [recursive and higher-order contract generator](RECURSIVE-GENERATOR.md) for inductive data, finite function tables, fixed points and regular infinite traces.

## Format and contribution

[Case schema](case.schema.json), [taxonomy](taxonomy.json), [experiment protocol](EXPERIMENT-PROTOCOL.md), and [human case template](../RT-33/PROOF-OBLIGATION-BENCHMARK-TEMPLATE.md). Each case has a stable ID/revision, contract, assumptions, scope, obligation IDs/dependencies, variants and independent expected outcomes. Preserve old revisions and change logs before replacing an accepted oracle. The current Python runner checks the v1 finite-seed subset and dependency closure; the JSON schema documents the interchange shape, not a normative Contract IR. New oracle implementations require independent review of contract and mutant, at least one distinguishing counterexample, alternative valid implementations where meaningful, and explicit bound/assumption reporting. Do not silently expand a model's claimed scope.

## Native VCG migration cohort (planned)

Add the required [native VCG evaluation families](../RT-33/NATIVE-VCG-RESEARCH.md#paired-benchmark-requirements) under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md). Existing corpus counts and results remain scoped historical observations. The new cohort compares native generation and direct SMT against optional Boogie/Why3 with an independent source oracle, exact proof binding, cache invalidation and dependency-free core admission. No new measurements or implemented cases are claimed.

## Native SAT/SMT and certified checker cohort (planned)

[ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) requires a [solver/checker evaluation cohort](../RT-33/SELF-HOSTED-SMT-RESEARCH.md#required-solver-and-checker-benchmark-cohort) spanning search, mathematical theories, independent certificates/models, mutated evidence and incremental/cache controls. Preserve existing corpus counts and historical observations; no new executable cases or measurements are claimed.

## Kernel binary/security cohort (planned)

The [SEL4-X64-B01–B12 requirements](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-END-TO-END.md#5-required-benchmark-cohort-sel4-x64-planned) extend this corpus with privileged ISA, linked correspondence, policy, concurrency, virtualization and DMA assumptions and mutations. Reuse case identity, reference oracle and evidence composition rules; no new executable fixtures or coverage totals are claimed.

## Remaining work

- [#394: corpus expansion and independent oracle adjudication](https://github.com/aivibeflow/LLMLang/issues/394).
- [#395: pinned Lean, SMT, TLA+ adapters and comparison](https://github.com/aivibeflow/LLMLang/issues/395).
- [#396: controlled LLM experiments and baselines](https://github.com/aivibeflow/LLMLang/issues/396).
- [#397: evidence graph, composition and invalidation](https://github.com/aivibeflow/LLMLang/issues/397).

The initial fixture runner is not a solver, proof checker, semantic obligation matcher or full experiment harness. Do not close RT-33 or declare the corpus complete on smoke success.
