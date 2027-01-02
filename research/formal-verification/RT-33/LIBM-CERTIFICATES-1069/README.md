# RT-33 · libm certificate replay in PR #1069

**284 of 388 obligations (73.2%)** had a complete set of independently accepted
query proofs after two SMT transformations, up from 225 (58.0%). Requiring
transitive dependencies reduced those counts to 278 and 223. Allowing a
different proof format for each query changed the conclusion. With dependencies
included, both runs covered **the same 278 obligations**.

This retrospective analysis of [c450449e1828875f117c8c00e85a94f1ed94ca89](https://github.com/aivibeflow/LLMLang/tree/c450449e1828875f117c8c00e85a94f1ed94ca89/draft/packages/libm)
asks whether external proofs can support independent replay of the server's
verification conditions. The experiment had no prior registration. It closes
no registry criterion and changes no acceptance policy under
[ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).
Results apply to this historical corpus. Later server revisions need a fresh extraction.

## What counts as covered

The package contained 668 distinct contract and rule hash pairs across 65 contracts
(15 preconditions and 653 postconditions). The server groups rules into obligations.
Its latest runs reported VERIFIED on all 388 obligations. None of the 765 stored
runs contained a certificate. A successful solver result alone cannot be replayed
by an independent checker. No one-to-one coverage inference for 668 rules follows.

An instrumented debug server with the result cache disabled produced 362 jobs
for 355 floating-point obligations including seven extra callee precondition jobs.
Another 33 SIMD obligations shared 22 jobs and 11 distinct formulas.
We deduplicated SMT-LIB text within each run. Each obligation requires a proof
of unsatisfiability (UNSAT) for **every** counterexample query and successful
domain checks. Witnesses passed for 434 domain satisfiability checks
(206 distinct inputs before, 16 after). Six auxiliary SAT queries used in
simplification were excluded. Dependency coverage additionally requires every
body referenced transitively by direct summaries and summarized bodies.

```mermaid
flowchart TD
    O[388 obligations] --> Q[Counterexample queries]
    O --> S[Check domain witnesses]
    Q --> B[2084 original texts]
    Q --> P[Prune unused definitions and declarations]
    P --> F[Replace remaining FP conversions]
    F --> A[2025 transformed texts]
    B --> C[Generate and check each format separately]
    A --> C
    C --> V[Require every query for the obligation]
    S --> V
    V --> D[Also require all referenced bodies]
```

The two branches use the same obligations. A generated set means every query
has proof output. Acceptance also requires a successful checker verdict on each
output. The main comparison selects one route per obligation. Dependencies may
select their own route. The mixed policy selects a route separately for each query.

![Accepted obligations before and after transformation](coverage.svg)

| Route or policy | Complete outputs before → after | Accepted before → after | Including dependencies before → after |
|---|---:|---:|---:|
| Z3 native | 368 → 370 | 180 → 180 | 179 → 179 |
| cvc5 Alethe | 137 → 292 | 0 → 0 | 0 → 0 |
| cvc5 Alethe with retry | 137 → 292 | 77 → 224 | 77 → 224 |
| cvc5 CPC | 233 → 319 | 128 → 283 | 127 → 278 |
| Any complete route | — | 225 → 284 | 223 → 278 |
| Mixed per query | — | 282 → 284 | 278 → 278 |

The 59 additional obligations comprise 27 public refinements (104 → 131 of 143)
and 32 call checks (80 → 112 of 113). Body coverage stayed at 41 of 132.
No obligation lost coverage under the main policy. Query results can move in
both directions. On original query IDs CPC gained 110 and lost 11.
Shared queries make these observations correlated. Counts describe a census of
this corpus and provide no confidence estimate for other packages.

## Which change helped?

First trace referenced symbols backwards from all assertions. Drop unreachable
definitions and declarations. Then replace each surviving `fp.to_ieee_bv(x)`
by a fresh bit vector b of width e+s for an FP sort with exponent width e and
significand width s. The constraint below is schematic.

```smt2
(assert (=> (not (fp.isNaN x)) (= ((_ to_fp e s) b) x)))
```

SMT equality distinguishes signed zeros. For NaN the vector stays unconstrained.
Every original model extends to a transformed model by choosing the original
conversion result. The weakening preserves the implication from transformed
UNSAT to original UNSAT. A transformed SAT result needs validation against the
original. This argument assumes correct sorts, fresh names and capture-free
substitution. A structural audit counted 85,726 retained assertions, 999,510
removed definitions and declarations and 2,936 replacements. Eight negative
controls were rejected.

| Original texts | Change | CPC accepted before → after, counted by original ID |
|---:|---|---:|
| 401 | Identical text | 384 → 385 |
| 441 | Pruned, operator absent initially | 116 → 145 |
| 151 | Pruning eliminated the operator | 0 → 69 |
| 1,091 | Live conversion required replacement | 0 → 0 |

cvc5 1.4.2 rejected 1,242 original inputs containing the operator. A 1.5.0
spot check on `000e02f3f2a492842f93` hit the same parser error. An earlier
partial experiment only pruned the 151 dead cases and reached 239 obligations
across routes. A full pruning-only arm remains unmeasured.

No checker accepted any of the 1,091 queries requiring replacement, affecting
46 bodies and two public refinements. CPC recorded 784 generation timeouts,
204 proofs with trusted steps, 100 unsupported adapter inputs and three checker
parse failures. Even unchanged inputs showed one different CPC outcome, so
individual gains cannot all be assigned to a transformation.

## Cost and proof size

Times are sums of monotonic per-query seconds, including failed attempts where
timed. Generation includes process launch, solving and proof export. Checks
include only attempts with recorded time. Sizes are decimal MB of emitted proofs
and the accepted subset. Totals use 2,084 → 2,025 unique queries. Parallel work
overlaps, so the sums cannot establish elapsed batch time. UTC phase boundaries,
waits and total elapsed time were unavailable.

| Route | Accepted queries | Generation s | Check s | Emitted MB | Accepted MB |
|---|---:|---:|---:|---:|---:|
| Z3 | 448 → 391 | 2482.71 → 2930.10 | 40.06 → 69.64 | 3628.45 → 2617.99 | 2.89 → 2.88 |
| Alethe | 7 → 7 | 429.09 → 4663.47 | 10.54 → 18.93 | 95.13 → 181.88 | 0.011 → 0.011 |
| Alethe with retry | 390 → 401 | 628.18 → 4965.17 | 27.78 → 37.75 | 95.09 → 181.84 | 15.56 → 15.41 |
| CPC | 500 → 540 | 607.19 → 5121.91 | 341.93 → 742.74 | 254.55 → 836.16 | 96.85 → 80.54 |

Deduplication explains the decline in distinct accepted Z3 queries. The same
448 original IDs remained covered. The retry route includes both attempts in
its times and retains one proof per query. Its cost overlaps the Alethe row.

### Is replay faster than solving again?

Only queries with accepted Z3 proofs participated. We took the median of three
runs per query, then the corpus median. Query order used seed 1069. Within-query
task order was randomized without a fixed seed. The running Python checker read
proofs from disk. Z3 ran ordinary check-sat without export, with either reset
between queries or a fresh process. Input preparation was excluded.

| Corpus | Queries | Check ms | Warm Z3 ms | Fresh Z3 ms | Checks faster than warm Z3 |
|---|---:|---:|---:|---:|---:|
| Original | 448 | 2.47 | 3.13 | 15.56 | 287 |
| Transformed | 391 | 3.25 | 3.10 | 15.79 | 206 |

Summing per-query medians gives 1.522 vs 1.479 seconds before and 1.406 vs
1.250 after for replay vs warm Z3. Replay beat fresh process startup on most
queries. These measurements show no consistent speed advantage over warm Z3.

## Measurement settings and limits

Linux with four CPUs and 16 GiB RAM. One generation measurement per distinct
text and route, with process limits of 5 s, 2 GiB address space and 32 MiB
output. Inputs used `set-logic ALL` and ordinary `check-sat` in place of server
tactics. The recorded generator commands used the following options.

```sh
# Z3 input adds (set-option :produce-proofs true) first and (get-proof) last.
z3 -in < proof-input.smt2
cvc5 --fp-exp --produce-proofs --proof-format-mode=alethe --proof-alethe-res-pivots --dump-proofs input.smt2
cvc5 --fp-exp --produce-proofs --proof-format-mode=alethe --proof-alethe-res-pivots --proof-granularity=dsl-rewrite --dump-proofs input.smt2
cvc5 --fp-exp --produce-proofs --proof-format-mode=cpc --dump-proofs input.smt2
```

* Z3 4.13.3 used an experimental Python checker for assertion binding, selected
  Boolean and bit-vector steps, opaque typed FP terms and closed derivations
  of false. It refused proofs at 2,000,000 characters. Its soundness is unproven.
* cvc5 1.4.2 Alethe used `carcara check proof.alethe input.smt2` with Carcara
  1.2.0. Only valid counted. The adaptive route retried rejected or incomplete
  proofs with DSL rewrites and selected the retry only on acceptance.
* CPC used a warm native Logos checker built from
  `cf18742973861b3718d04c5f25775448098ff474` with Lean 4.36.0, matching
  ordered assumptions and rejecting trusted steps.

Independent acceptance is conditional on the checkers, adapters, query
extraction and transformations. It provides no end-to-end guarantee about
translation or machine code. Prioritize pruning and evaluate mixed replay
before enabling the expensive replacement. A prospective test should isolate
pruning under matched budgets and test the live conversions separately.

## Recompute from the recorded evidence

Run from the repository root with Python 3.9+ and the standard library.

```sh
cd research/formal-verification/RT-33/LIBM-CERTIFICATES-1069
python3 -B verify.py
python3 -B report.py
```

[verify.py](verify.py) joins [subjects](subjects.csv) to [input hashes](inputs.csv)
by the first 20 hex digits, checks the [before](before.csv) and [after](after.csv)
query rosters and recomputes coverage and cost totals against [audit](audit.csv),
[original timings](previous-timings.csv) and [transformed timings](timings.csv).
It takes the recorded domain verdicts and dependency lists as inputs.
[report.py](report.py) checks [groups](groups.csv), coverage and the three
speed series per corpus against their per-query medians and writes
[coverage.svg](coverage.svg). Times in CSV files are seconds and sizes are bytes.

The repository supports analysis of recorded verdicts. Fresh proof replay
requires the separate experiment archives containing SMT inputs, accepted proofs
and experimental checker sources. Their SHA-256 digests identify the historical
snapshots. Unpack separately and run `bash build_cpc.sh` then `python3 replay.py`
in the corresponding experiment directory with Lean and Cpc configured.

| Archive | SHA-256 |
|---|---|
| Baseline experiment.zip | `a163a28fba255b965c7566e66d824430907633af5733a6bb50fc36fa042a253a` |
| Both transformations experiment.zip | `9a6b86919216f4dd2f82e49540defc835c293409ef4f59501b5c1262f0435f25` |
