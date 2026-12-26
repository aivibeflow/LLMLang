# SAT-CDCL-01 · RT-33 prospective automatic loop proof

Study smt-13-19-sat-search c1 and c2 unchanged at
cd86cfdfdff50c009b8ed1b84ca9247335786553, work-1098-sat-dec25.
Preserve SAT-EXECUTABLE-01/Search.lean as the reference. Publish this
protocol first and compare ls-remote. Integrate it before any verdict.

For all finite typed CNFs (including n=0, duplicate rows and literals,
tautologies, empty formula and empty clause), does a self-directed Lean
conflict-driven solver terminate without fuel and return exactly a complete
model or UNSAT? Use unit propagation, negative decisions, a conflict clause
over decisions with optional pruning by unit refutation, and automatic
rollback to a prefix on which the learned clause asserts. Require kernel
proofs of descent, validity of learning, agreement with exact DPLL on
satisfiability and acceptance by its independent exhaustive checker. No
calls to reference search or exhaustive solving to choose moves. A cap
must distinguish UNKNOWN from UNSAT and allow uncapped recovery. Test
that retained assignments and learning handle irrelevant levels. Prove
the semantic effect of implemented simplifications and compare a restart
variant if implemented. No native session, optimized backend or general
trace claims. Preserve unverified optimization obligations under c2.

Run Lean 4.36.0 --run on these signed one-based controls in order:
0 variables [] SAT and [[]] UNSAT, one variable [[1,1]] SAT and
[[1],[-1]] UNSAT, two variables [[1,2],[1,-2],[-1,2],[-1,-2]]
UNSAT, three variables [[1,3],[1,-3],[2,-2]] SAT, four variables
[[1,3,4],[1,3,-4],[2,-2]] SAT. Choose the least free variable.
The last control must learn [1,3] or an equivalent assertion with a
jump over level 2, retaining 1. Require zero budget UNKNOWN on a
nontrivial control and recovery. Require independent rejection of a
wrong model and a false UNSAT. Mutate a learning premise and a descent
proof and require kernel refusal at the intended obligations. Reject
sorry, native_decide, new axioms and any unsupported positive result.
No exclusions, fresh sampling, throughput or human participation.
