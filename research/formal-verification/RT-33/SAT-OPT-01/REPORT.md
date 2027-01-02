# RT-33 — Checked watched scheduling and progress after clause deletion

**Registry study** `smt-13-19-sat-search` · SAT-OPT-01 · 2026-12-25

**Outcome** The executable reference preserves the answer and termination
under the measured scheduling and deletion policies. Its measured cost
increased on the small-input roster. The study remains partial.
[ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
and production admission remain unchanged.

## Question, scope and publication

Can watched residual rows, a decision on an active variable and removal of
subsumed clauses be used together without losing valid models, progress or
independent refutation checking? The [previous solver](../SAT-CDCL-01/REPORT.md)
proved local watch repair and semantic deletion separately. The new program
uses these transitions during actual search.

Baseline `7da65b2f742081801c4efd51865d980a175b5891` preserves the earlier
c1 verdict. The [protocol](protocol.md) was pushed to work-1098-sat-dec25.
Git ls-remote matched `468841c37bc953d4afc3a7e1686ab821306dd6fc` before
the run. The executable sources and collector are at
`e821be12712056fb6b6dbc373a33cdd9dd50c04e`. Raw evidence and audit are
at `639cca279754195d8469c42071bb9f95cf93747f`. Preserve this ancestry
before integrating a verdict. No protocol amendment or dropped case.

## What Lean checked

[Scheduled.lean](Scheduled.lean) is parameterized by arbitrary n and
arbitrary finite lists of clauses over signed Fin n literals, including
empty and duplicate inputs. It constructs its own cache and search state.

* A cache contains ordered residual clauses with either two distinct
  watched literals or a checked classification. `assign` removes satisfied
  rows and updates surviving rows. It uses the previous [watch repair](../SAT-CDCL-01/Watches.lean)
  to retain an unaffected pair or find replacements. The dependent cache
  type requires projection to the exact [reference residual](../SAT-EXECUTABLE-01/Search.lean).
  `conflictSpec` identifies precisely an empty row. `priority` identifies
  the same first homogeneous unit as scanning. After replaying retained
  decisions, `sweep` takes conflicts before units and otherwise decides
  the first variable of the first open row. Coverage and strict free-index
  descent are proved at every call. This scheduler still traverses active
  rows and filters literals. It has no variable-indexed occurrence queues.
* Each conflict uses [the checked cut procedure](../SAT-CDCL-01/CDCL.lean).
  The new loop constructs the asserting prefix and replays it after
  installation. The previous probe remains the unit-refutation test for
  removing irrelevant decision levels. `certifiedEvents` guarantees that
  every emitted lemma follows from the original query, the decisions
  conflict, and the retained prefix makes the learned clause asserting.
* `install` prepends the new positive clause and removes every old row
  containing it, including older learned rows. `models` proves equivalence
  to keeping all rows. Model equivalence alone would permit infinite
  relearning. `poolPreserved` also proves equality of the rank pools
  before and after subsumption, since any assignment satisfying the new
  clause already satisfies its supersets. `descent` combines this with
  strict progress from learning. This rules out undoing progress by this
  deletion policy. It gives no such guarantee for arbitrary eviction.
* `exactFast`, `dpllAgreement`, `cdclAgreement` and `acceptedFast` prove
  total uncapped correctness, agreement on existence with DPLL and both
  CDCL restart settings, and acceptance by the independent checker.
  Search uses no exhaustive evaluator to choose moves. Capped runs retain
  explicit UNKNOWN. These statements concern the typed Lean program.
* [Certificates.lean](Certificates.lean) exports the learned rows and a
  terminal empty row for UNSAT. A detached checker evaluates a complete
  SAT model directly and checks each lemma by excluding every valuation
  falsifying it under the original formula. `sound` proves that any
  accepted answer is correct. `exported` proves acceptance for every
  answer from the new loop. This checker is exponential. A second,
  independent [signed-list audit](audit.py) instead uses reverse unit
  propagation (RUP) on each recorded clause and the final empty clause,
  rebuilding the active database after deletion. RUP evidence concerns
  the recorded roster. The general checker theorem uses finite semantics.

## Observations and falsifiers

[Main.lean](Main.lean) logged the signed requests, three answers, learned
events, installed rows and detached certificates. [Raw CLI output](receipt/raw.jsonl.gz)
is bound to the exact command, source and module digests through the
[binding](receipt/binding.json) and [proof output](receipt/proof.json).
All five compiled modules replayed with leanchecker. Successful axiom
reports contain only propext, Classical.choice and Quot.sound or a subset.
Earlier development errors in dependent rewriting and pattern matching
were repaired before measurement. The three deliberate bad builds
failed at priority, retention of unsubsumed rows and descent, respectively.
Only failing mutant diagnostics include Lean error-recovery placeholders.

Across the two exhaustive families and five controls, each route gave
353 SAT and 420 UNSAT answers. The audit checked every model, all 420
terminal refutations and all 91 learned events. It reconstructed 17
evictions of previously learned clauses. On input 771 the solver learned
2 or 1, then learned 1 and removed the first lemma. On input 772 it kept
decision 1, skipped decision 2 and asserted 3. A separate zero-phase call
returned UNKNOWN and the uncapped retry returned a checked model.

The audit rejected omitted, duplicated, reordered and changed requests,
flipped answers, a wrong model, a false lemma, a missing refutation, an
incorrect retained prefix, stale installed state and a changed timing
verdict. It also rejected a coordinated event and certificate alteration
and independently confirmed that neither the false unit nor a false
empty clause passes RUP on the jump control. An accepted mutation, missing
proof, unsound result or failure to perform learned deletion would block
the claim.

## Cost comparison

The measured roster contains every subset of the nine canonical
two-variable clauses, every subset of the eight full three-variable
clauses, and the five explicit controls. These observations do not
estimate a speedup over arbitrary finite CNFs. Warm-up and three rotated
passes gave 9,276 timed calls per collection, including 2,319 warm-up calls.
The monotonic interval includes dispatch and forcing the Boolean outcome
into an IO reference. It excludes construction, formatting, independent
checks, the prior correctness pass and compilation. Times are wall time
under Lean --run and include interpreter, allocation and scheduling noise.

| Family | Inputs | DPLL ms | CDCL ms | Watched ms | Mean paired difference µs |
| --- | ---: | ---: | ---: | ---: | ---: |
| Canonical two-variable | 512 | 14.659 | 12.618 | 26.223 | +4.93 |
| Full three-variable | 256 | 12.575 | 26.411 | 61.834 | +24.39 |
| Controls | 5 | 0.153 | 0.531 | 0.615 | +12.29 |
| All | 773 | 27.387 | 39.560 | 88.672 | +11.42 |

Totals sum three measured passes. The last column averages each input's
median of its three watched-minus-CDCL differences. The 2,000 fixed-seed
paired input resamples give a central range of +8.81 to +15.48 µs for that
mean. This is a sensitivity check on input composition, not a confidence
claim for an outside population. The aggregate differences across the
three individual passes were +12.024, +10.026 and +27.062 ms. The complete
[development run](development.jsonl.gz) before packaging the collector
also had a positive mean difference (+9.25 µs). Both runs and all warm-up
totals are in [recomputed costs](costs.json). No timing threshold governed
acceptance. The costs do not isolate the contribution of each optimization.

## Remaining boundaries

C1 and its evidence are unchanged. C2 concerns the proved executable
reference policies. Independent checking covers the typed output and
the recorded signed controls. A compiled production solver, external
certificate format and unchecked deletion policies would require separate
evidence. C3 stays open. The maintained [Boolean witness kernel](../../../../draft/src/server/boolean_certificates.rs)
checks finite queries, and the [solver supervisor](../../../../draft/src/server/z3_solver.rs)
manages an external process. Neither exposes a native CDCL session for
retaining learned clauses across scoped interruption. Test cancellation
during analysis, assumption discharge and pop against fresh solves when
that native path exists.

## Reproduction

Use CPython 3.12.14 and set LEAN to the Linux x86-64 Lean 4.36.0
executable at revision `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`.
[collect.py](collect.py) pins both executable digests and the three
previous sources, builds in a temporary directory and executes the CLI.
From the repository root run the following.

~~~sh
set -eu
cd research/formal-verification/RT-33/SAT-OPT-01
out=$(mktemp -d)
python3 -B audit.py receipt > "$out/archive"
cmp costs.json "$out/archive"
python3 -B collect.py "$out/live"
python3 -B audit.py "$out/live" receipt > "$out/new-costs"
python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["counts"])' "$out/new-costs"
~~~

The audit requires byte-identical proof receipts, the same complete
non-clock observations and independently valid fresh costs. The final
line prints `{'evicted_learned': 17, 'learned': 91, 'sat': 353, 'unsat': 420}`.

## C2 verdict for the executable reference

The [registered criterion](../../../research-management/registry/stage-2.json)
is met for the proved optimization policies. The previous remote checkpoint
`dea2bb36f04674db064e20008e491e16a61c008f` contains the evidence with
c2 still open. The documented command from that clean checkout reproduced
all five module receipts and all non-clock observations. Incorporate
the evidence checkpoint in the integration branch before this verdict.
C1 remains unchanged and c3 remains open.

```research-verdict
{
  "study": "smt-13-19-sat-search",
  "criterion": "c2",
  "protocol": {
    "commit": "468841c37bc953d4afc3a7e1686ab821306dd6fc",
    "path": "research/formal-verification/RT-33/SAT-OPT-01/protocol.md"
  },
  "observations": [
    "research/formal-verification/RT-33/SAT-OPT-01/receipt/raw.jsonl.gz",
    "research/formal-verification/RT-33/SAT-OPT-01/receipt/binding.json",
    "research/formal-verification/RT-33/SAT-OPT-01/receipt/proof.json",
    "research/formal-verification/RT-33/SAT-OPT-01/development.jsonl.gz",
    "research/formal-verification/RT-33/SAT-OPT-01/costs.json"
  ],
  "independent_check": "research/formal-verification/RT-33/SAT-OPT-01/audit.py",
  "controls": "All signed requests ran through all three routes. Kernel checks rejected incorrect priority, deletion and descent. The independent replay rejected altered requests, models, learned clauses, refutations, prefixes and installed state.",
  "paired_analysis": "One median of three paired timing differences per formula. The reported resampling range describes sensitivity to input composition. Correctness is proved independently of timings.",
  "cost": "Each collection includes 9276 timed calls including warm-up. Measured watched cost was 88.672 ms versus 39.560 ms for CDCL and 27.387 ms for DPLL.",
  "outcome": "The optimized Lean solver preserves model semantics and strict progress across learned subsumption, certifies its jumps and agrees with both references. Independent validation accepted complete models and refutations.",
  "limitations": "This covers the typed Lean reference, watched residual row scheduling and subsumption deletion. Native incremental cancellation, other eviction policies and production compilation remain outside the proof."
}
```
