# SAT-EXECUTABLE-01 · RT-33 prospective proof obligations

Use smt-13-19-sat-search c1 and c2 unchanged at
ab0a2bef1df29719371f890cf6628f82e4f6da55 on work-1098-sat-dec25.
Preserve SAT-TRAIL-01 and c3. Publish and verify the remote hash before
running. No new comparison cohort. Scope is all finite lists of finite
clauses over Fin n and Boolean signs, any n including zero, empty clauses,
duplicates and tautologies. Lean 4.36.0 with Std only.

Require executable DPLL (unit, conflict and split) without an arbitrary
depth bound, kernel-checked descent and both directions of its result
against standard CNF semantics, including any returned complete assignment.
A separately defined exhaustive evaluator must accept exactly correct
results. Require an explicit limited outcome distinct from refutation.
Extend to conflict learning where possible, distinguishing checked
backtrack/learning rules from a verified solver loop. State which executable
the theorem covers. Reject sorry, new axioms, native_decide and proof by
fixture enumeration. No claims for foreign code, optimized transitions,
production admission or interruption.

Exercise Lean --run directly on n=0 empty CNF and empty clause, a positive
unit on variable 0 and the two-variable pair (x or y) and (x or not y)
with its two complementary clauses added for the refutation. Demand SAT,
UNSAT, SAT, SAT, UNSAT in order. Require wrong-model, wrong-refutation and
wrong-subject rejection (unit polarity reversal), zero budget UNKNOWN on
the unit and recovery at sufficient budget. Check theorems via #print axioms
and a deliberate wrong-branch proof mutation. Any unexpected acceptance,
misclassification, cutoff in the exact route or missing proof blocks the
corresponding claim. No time or throughput inference.
