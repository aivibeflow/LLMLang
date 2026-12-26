# RT-33 SAT-TRAIL-01 prospective protocol

Study `smt-13-19-sat-search`, c1–c3 unchanged in stage-2.json at
`1233bb1dc2c38873df7735e62ec8f39e9300a982` (research/registry-completion-wave-1).
Exploratory Python reference and Lean model only. Publish to work-1098-sat-dec25
and compare ls-remote before collecting. Preserve this commit on integration.

Can decision-clause learning give the same exact dispositions as splitting
and retain only justified results when contexts change? Inputs in order:

* Over signed variables 1..3 enumerate all 256 subsets (ascending bitmask)
  of the eight full clauses in lexicographic sign order (- before +).
* From ../LRAT-CHECKER-BASELINE-01/evidence.json at baseline take positive_inputs
  unit, four, sat, swapped in order. Prefix each clause with +1 and shift
  original variables 1,2 to 3,4 preserving polarity. Leave 2 free.
* On four variables also use [[1,3,4],[1,3,-4]], [[1,4],[1,-4]],
  [], [[]] in order. Require a backjump across an irrelevant level.

For each base solve in sequence with an initially empty learned database.
Query base twice, push [-1], query, assume +1 for one query, query again,
push [2] and query, pop and query, pop and query, assume -1 for one
query, query base. Save parent learned clauses on push, discard local
additions on pop or assumption discharge. Compare every query to fresh
DPLL and fresh CDCL. Use ascending variables, false first, unit propagation,
resolve conflict against propagation reasons to decisions and jump to the
second-highest surviving level (zero for singleton), no periodic restart.
No cutoff for primary runs. For every warm query interrupt before each
transition through one short of completion, demand explicit UNKNOWN with
no committed changes, retry uncapped and compare exact result, also check
exact threshold. Require interruption after learning and actual reuse.

Reject any discrepancy with independent exhaustive valuation, incomplete
or invalid model, invalid DPLL refutation tree, invalid resolution chain,
unentailed lemma, wrong jump, lost assumption or scope leak. Check descent
via increasing assignments between novel learned clauses (at most 3^n
different non-tautological clauses), DPLL depth <= n. Supplement with Lean
proof of semantic search rules and termination measure. Require rejection
of omitted, duplicated, reordered, stale revision, changed subject and flipped
verdict rows, bad model, broken refutation, false lemma and incorrect jump.
Archive ordered raw requests, results and traces, regenerate under Python
hash seeds 37 and 91. No statistical sampling, runtime claim, native code
qualification, optimized propagation or general implementation proof.
Any failed check blocks support. Retain open obligations and disclose reruns.
