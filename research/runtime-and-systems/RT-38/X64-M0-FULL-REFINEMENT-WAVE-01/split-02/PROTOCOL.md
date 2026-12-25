# RT-38 PC99 strict multi-parent replay

For x64-m0-upstream-refinement/c3 at 1233bb1dc2c38873df7735e62ec8f39e9300a982,
test whether additional saved heaps can isolate the first unfinished
[prior theory](../split-01/RESULT.md) from its predecessors on a cold 16 GiB
worker. Use [the release and tool setup](../REPRODUCE.md), the exact
[release pins and strict options](../split-01/launch-pins.json), freshly
generated X64 inputs and a new private home. No previous user heaps or
private custody files are available. Preserve the prior 120-theory cut.
In separate session directories add successive parents requesting
AInvs.ArchDetSchedSchedule_AI, Refine.LevityCatch and Refine.ArchRefine
respectively, importing AInvs or Refine as required. Only change the proof
ROOT layout. Keep all theories, session bodies and upstream files intact.

Before building, compare the pinned Isabelle resolver against the unsplit
tree using [these invariants](../split-01/graph.scala) extended to every
shard. Independently reconstruct each incremental closure from the
[frozen edge list](../split-01/graph.tsv), subtracting inherited nodes.
Require exact phase, qualified name, source digest and immediate edges,
once per theory, including all 49 CRefine nodes. Reject deletion, duplication,
source drift, changed edge or wrong stage. Check whether InvariantsPre_H
remains after the LevityCatch boundary with all its imports inherited.
Reject an incomplete partition or enabled permissive flags. Retain failed
probes separately and repeat after setup corrections.

Run the real isabelle build -b -v -j 1 -d OVERLAY CRefine entry point
after a dry run, one thread, parallel_proofs=0, skip_proofs=false,
quick_and_dirty=false, JVM 2 GiB, ML min/max 500/12200. Use the original
HOL positive/negative controls. Allow up to six hours of proof time,
stopping earlier on quota, new OOM or failure. Record elapsed time,
memory events and sampled use, actual starts, finishes and unfinished
work. Only count successful session verdicts backed by saved heaps and
database return codes. A truncated prefix cannot show memory improvement.
A terminal OOM refutes sufficiency for that run. Even on success require
the original independent design checks and the [four-object inspection](../split-01/witness)
with dependencies, oracle, initialization and skip review before considering
c3. Never accept a layout check, missing verdict or unresolved admission.
