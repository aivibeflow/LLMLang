# RT-33 — Terminating automatic CDCL on finite typed CNFs

**Study** `smt-13-19-sat-search` · SAT-CDCL-01 · 2026-12-25

**Scope** Lean reference programs and local optimization rules. The study
remains partial. [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
and production admission are unchanged.

## Question and protocol

Can an executable choose its own decisions, analyze conflicts and jump
without hints or a cutoff, while returning the same disposition as
[checked DPLL](../SAT-EXECUTABLE-01/REPORT.md)? The previous step needed
a proposed resolution chain and prefix. This solver takes only the typed
formula, optional phase limit and restart policy.

Baseline `cd86cfdfdff50c009b8ed1b84ca9247335786553`. The remote
`work-1098-sat-dec25` tip matched the [protocol](protocol.md) at
`944be025ea8410f39496ab6daf91c31becf9436f` before the automatic
trial. The [additional controls](trace-protocol.md) were published and
verified at `c3547f544871012cf58fc4400b842ad7e22d6f13` before adding
the trace theorem and watched transition. The initial solver and CLI at
`91a0f259fbe3e4d80dd2aa575d5eabc5f5343066` were strengthened to certify
the emitted events and log exact inputs. All cases were repeated using
`9a2622598ca311bfd0fa2ed08952bbf43987f67e` for the final solver and audit.
Serialized replay was
added at `36c2633dabe2092c20a5043dca5cc15b7fe079a1`.
Publication checks concern this isolated remote branch. The integration
branch needs the protocol ancestry in its previous head before the verdict.

## Why the loop is total

[CDCL.lean](CDCL.lean) imports the exact [typed semantics and executable
DPLL](../SAT-EXECUTABLE-01/Search.lean) at the baseline. Variables are
elements of Fin n for arbitrary n. A model is a total Boolean function.
Clauses and CNFs are arbitrary finite lists. No ordering, distinctness,
nonemptiness or satisfiability premise is imposed on the input.

1. Each phase replays retained negative decisions, propagates homogeneous
   clauses (including repeated identical literals) and otherwise assigns
   the least free variable false. Residual simplification has the proved
   assignment semantics of `Sat.restriction`. Every recursive step removes a
   free index. A phase constructs a model or proves that some decision
   variable must be true in every model. This disjunction is the learned
   decision clause. An empty decision conflict proves UNSAT.
2. `Safe` says no nonempty clause is already falsified by decisions alone.
   Unit steps cannot introduce such a clause. A fresh decision is forbidden
   if a homogeneous positive clause already forces the variable. The proof
   transports this invariant through replay and conflict analysis.
3. `minimize` tries dropping successive intervening levels, newest first,
   with the latest decision held fixed. A removal requires a fresh conflict
   with zero additional decisions under that smaller cube. A probe can
   explore further, but a conflict requiring further decisions cannot
   justify pruning. The procedure stops on the first failed removal.
   It retains a prefix and does not guarantee a globally minimal clause.
4. The learned clause is positive because all decisions are negative.
   `assertingCut` and `jumpEquivalent` show it forces the latest variable at
   the retained prefix and preserves all prefix models. The loop prepends
   it to the database and replays the prefix. Restart mode discards the
   whole prefix instead. `traceSound` proves original-formula entailment,
   full decision conflict, prefix retention and the non-restart assertion
   for **every emitted event**, including events before UNKNOWN.
5. The termination measure counts assignments satisfying all nonempty
   all-positive clauses. It intentionally ignores other rows. By `Safe`,
   assigning the learned variables false and all others true survived the
   prior positive clauses. The new clause excludes that assignment. This
   proves strict decrease even on an unsatisfiable input. The measure is
   used in the proof only. Search never uses exhaustive evaluation or DPLL
   to choose a transition.

`exactCDCL` establishes correctness of the actual uncapped output.
`equivalent` proves successful model return iff DPLL succeeds, for either
policy. This compares dispositions, allowing different valid models.
`checked` proves acceptance by the separately defined exhaustive checker
for every result. In particular a negative answer requires absence of any
satisfying valuation. The compiler erases proof terms. No external proof
format is emitted by this reference. A capped call may return UNKNOWN
before a phase. The uncapped answer type makes UNKNOWN impossible.

## Checks and limits by criterion

| Criterion | Evidence and result | Boundary and next test |
| --- | --- | --- |
| c1 · Reference DPLL and conflict-driven search, soundness, completeness, termination and limits | The two total implementations share typed semantics. Kernel replay checked the DPLL and CDCL theorems and all finite-profile premises. The cap counts phases in CDCL and depth in DPLL. | Applies to the Lean reference only. No proof of Python, a signed-input decoder, compiler correctness, physical resource availability or native code. |
| c2 · Learning, jumps, optimizations and evidence | Checked trace entailment, asserting rollback, restart equivalence, semantic deletion of a justified lemma, simplification and [two-watch repair](Watches.lean). Independent checking covers complete models and negative dispositions. | Open. The local watch proof compares a pair of distinct residual literals and its repair with a scan. The main loop still scans. Deletion preserves models but could undo rank progress. Prove scheduler and eviction invariants in an optimized executable, measure their cost separately and check its emitted certificates. |
| c3 · Native scoped recovery | No new native result. Phase budgets test only the pure reference. | Open. The implementation has no native persistent solver session to interrupt. Exercise assumption discharge, pop and mid-analysis cancellation in that session against fresh solves when available. |

[Raw observations](observations.json) include all five terminal
and two jump controls for each policy. The CLI produced eight SAT and six
UNSAT answers. Six learned events were independently replayed. On the last
formula, decisions 1, 2, 3 conflicted. The learned clause was 3 or 1. The
non-restart path kept decision 1, skipped level 2 and asserted 3. Restart
kept none. Budgets zero and one returned UNKNOWN and two returned SAT.
The original unconditional call also returned SAT. Wrong model and false
UNSAT controls failed admission. Three kernel mutations failed at their
intended obligations. The pruned conflict needed the smaller cube, constant
rank required 0 < 0, and an empty logged clause lacked entailment.
Only rejected mutant diagnostics contain error-recovery placeholders.

The [audit](audit.py) uses Cartesian products on separately specified signed
inputs and checks the exact roster, model widths, truth, clause entailment,
conflict and retained prefix. Its six negative controls cover omission,
duplication, order, wrong subject, changed verdict and bad lemma. These
development checks illustrate the proofs. There was no statistical
selection, held-out comparison, performance claim or human trial.

## Reproduction

CPython 3.12.14 and Linux x86-64 Lean 4.36.0, revision
`611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`. Set LEAN to its executable.
The [collector](collect.py) builds fresh modules, runs [Main](Main.lean)
via Lean --run and compiles three deliberately incorrect variants.
[Serialized replay](replay.sh) rebuilds with warnings as errors and
runs leanchecker on each module. The [receipt](kernel.txt) pins the source
and module bytes. This reuses the Lean kernel trust base. The successful
axiom listings contain only propext, Classical.choice and Quot.sound or a
subset. Early development errors in dependent case elimination, measures
and watch equality were repaired before the final collection. An exploratory
leanchecker --help invocation was stopped when it started an untargeted
replay. All three explicit module checks completed.

~~~sh
set -eu
cd research/formal-verification/RT-33/SAT-CDCL-01
out=$(mktemp -d)
python3 -B collect.py > "$out/raw"
cmp observations.json "$out/raw"
python3 -B audit.py < "$out/raw"
sh replay.sh > "$out/kernel"
cmp kernel.txt "$out/kernel"
~~~

The audit prints `14 answers, 6 events, 6 altered logs rejected, 3 kernel mutations rejected`.
Both byte comparisons must be silent. The three captured module exit codes
are zero. Any disagreement, accepted mutation, unexpected axiom or missing
premise blocks support.

## C1 verdict on the isolated research branch

The [registered test](../../../research-management/registry/stage-2.json)
is met for the finite reference profile. The evidence checkpoint
`639fd8fe0179c3444f2f485a77e3a828632e6353` was verified on the remote
before this verdict. Its documented command reproduced the raw observations
and serialized kernel checks byte for byte from a clean worktree. Keep
that checkpoint reachable in the integration branch before applying this
verdict. C2 and c3 remain open.

```research-verdict
{
  "study": "smt-13-19-sat-search",
  "criterion": "c1",
  "protocol": {
    "commit": "944be025ea8410f39496ab6daf91c31becf9436f",
    "path": "research/formal-verification/RT-33/SAT-CDCL-01/protocol.md"
  },
  "observations": [
    "research/formal-verification/RT-33/SAT-CDCL-01/observations.json",
    "research/formal-verification/RT-33/SAT-CDCL-01/kernel.txt"
  ],
  "independent_check": "research/formal-verification/RT-33/SAT-CDCL-01/audit.py",
  "outcome": "Lean checked termination and exactness of executable DPLL and automatic conflict-driven search over arbitrary finite typed CNFs. Both policies agree with the reference, and limited runs preserve UNKNOWN separately from UNSAT.",
  "limitations": "The theorem covers the Lean reference. Native sessions, an optimized propagation scheduler, resource consumption and foreign implementations remain outside this result."
}
```
