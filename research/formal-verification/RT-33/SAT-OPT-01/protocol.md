# RT-33 SAT-OPT-01 prospective protocol

Use smt-13-19-sat-search c2 unchanged at
7da65b2f742081801c4efd51865d980a175b5891. Preserve c1 and c3.
Publish and compare ls-remote on work-1098-sat-dec25 before measurement.
Lean 4.36.0, Std, CPython 3.12.14. No production or native session claim.

Can cached watched pairs, conflict-before-unit scheduling, choosing a
literal of an open row, and deleting supersets of newly learned clauses
preserve checked search? Require kernel-checked executable invariants for
every typed finite CNF, including duplicates and empty clauses, no premise
of a correct externally supplied schedule or trace. Prove watch updates
and scheduling against residual semantics, learning and rollback, model
and progress preservation through actual deletion, total verdict
equivalence with prior DPLL and CDCL, and independent model/refutation
acceptance. Reject sorry, native_decide, added axioms and proof by samples.
Require failed builds for a stale watch or wrong priority, invalid
deletion, and broken descent. Replay compiled modules with leanchecker.

Cost and wire controls, in this order, using one-based signed notation:

* All 512 subsets in ascending mask order of clauses generated with
  (0,1,-1) outer and (0,2,-2) inner, dropping zeros.
* All 256 ascending subsets of the eight full clauses over 1,2,3
  in lexicographic sign order (minus before plus).
* Width zero [] and [[]], width one [[1,1],[-1]], width three
  [[1,2,3],[1,2,-3],[1,-2,3],[1,-2,-3]], width four
  [[1,2,-2],[1,3,4],[1,3,-4]]. Require a learned clause actually
  evicted on the penultimate case and level 2 skipped on the last.

Run Lean --run directly. Log inputs, all three verdicts and complete models,
and optimized conflict events. Export learned rows followed on UNSAT by
the empty clause. Independently check original CNF truth, total models,
conflict, assertion, prefix and each addition by reverse unit propagation
with subsumption deletion, including the final empty clause. Require
rejection of omitted, duplicate, reordered, stale and wrong-subject rows,
changed verdict, wrong model, false lemma, missing refutation and bad jump.
Test explicit zero-phase UNKNOWN and uncapped recovery.

Separately time solver calls with Lean monotonic nanoseconds, outside
construction, output and independent checking. Warm each implementation
on the roster, then three matched passes rotating the order DPLL,
non-restarting CDCL, optimized. Force result disposition. Record raw times
and recompute totals and matched differences by family and pass. Report
variation and paired uncertainty across fixed inputs separately from timing
noise. No performance threshold, exclusions or speedup inference. Archive
failures and disclose reruns. Any incorrect result, missing proof, accepted
control or missing observation blocks support. No further c3 simulation.
