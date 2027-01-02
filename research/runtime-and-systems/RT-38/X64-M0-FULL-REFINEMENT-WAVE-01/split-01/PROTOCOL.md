# PC99 CBaseRefine parent-heap split

This is one experimental layout for the pinned seL4 17.0.0 strict X64
PC99 continuation. The [original monolithic CBaseRefine OOM](../continuation-01/RESULT.md)
and all previous proof, witness and refusal records remain separately
preserved. This trial tests whether a real heap boundary can get both
the intermediate session and CBaseRefine through on the same 16 GiB
worker with one job, one proof thread and the original caps.

## Frozen layout and graph

The [overlay generator](make-overlay.py) keeps the pinned l4v ROOTS
directories and absolute on-worker session source paths. Only the
proof ROOT is supplied by an isolated overlay. Its existing session
directories are spelled as the original absolute paths. Its only
semantic session graph changes are a new session and CBaseRefine's
parent edge:

```isabelle
session RT38_PC99_Cut = CSpec +
  sessions AInvs
  theories "AInvs.ArchRetype_AI"

(* Existing CBaseRefine entry, with the same directory and body. *)
session CBaseRefine in "<original proof/crefine/base>" = RT38_PC99_Cut +
  sessions CLib Refine AutoCorres
```

CSpec remains an ancestor. The AInvs reference in the cut makes the
source theory visible. The saved cut heap is the parent of CBaseRefine,
so its completed theories are inherited through the build hierarchy.
Neither the AInvs heap from a different parent chain nor an unchecked
replacement theory is substituted for the cut. No upstream file,
theory header, theorem text or source import is edited.

The [graph audit](graph.scala) uses the pinned Isabelle Scala session
and resource resolver in an isolated settings home without running a
Poly/ML proof. It checks qualified theory identity and source node
equality, exact dependency edges, equal source path/digest inventories,
and active strict options. It selects conditional theory blocks using
the pinned build's environment rule. This distinction is necessary
because the structural dependency traversal also sees the disabled
permissive blocks. The audit checks the unchanged CSpec build content
fingerprint. The [resolved graph](graph.tsv) records the exact phase,
qualified theory name, source SHA-1 and immediate dependencies for
each new theory. The original CBaseRefine closure after CSpec has
338 new theories. Its dependency-closed cut has 120, ending at
`AInvs.ArchRetype_AI`. CBaseRefine has the remaining 218, including
`AInvs.ArchSchedule_AI`, the final unfinished theory in the previous
OOM. CRefine has the same 49 newly resolved theories in both layouts.
The cut precedes the previous failure and may release transient
memory at the saved-heap boundary. That rationale predicts no
particular memory reduction or successful verdict.

## Custody, execution gates and resources

The [launch pins](launch-pins.json) bind the original exact source
trees, workbench and system heaps, compiler/tool manifest, preserved
heaps and databases through CSpec, original absolute paths by
digest, the local overlay, and the prior verified symbolic C
directory. The runner verifies the original inventory and settings
and copies only completed prefix artifacts into its isolated home.
Its additional prefix consists of the successfully built CKernel
and CSpec heaps, session databases and short logs. The original
failed CBaseRefine database is excluded. The preserved architecture,
generated C/UMM bytes, JVM `-Xmx2g`, Poly/ML
`--minheap 500 --maxheap 12200`, one job, `threads=1`,
`parallel_proofs=0`, `skip_proofs=false` and
`quick_and_dirty=false` remain in effect.

One monotonic six-hour maximum runs from driver launch including
verification, preflight, proof and conditional inspection. For each
stage, the command is the pinned workbench
`isabelle build -b -v -j 1 -d <overlay> <target>`. An identical
preflight with `-n` must report exactly the selected target
unfinished and skipped. The finite roster is `RT38_PC99_Cut`,
`CBaseRefine`, `CRefine` and the conditional reporting witness,
serially gated. Stop before proof if another prerequisite needs a
rebuild. Stage progression requires the exact target start and finish,
exit zero and a saved heap plus a successful, readable session
database. The subsequent preflight tests whether that intermediate
heap is current and reusable. A smaller memory sample without both
the intermediate and CBaseRefine verdicts is insufficient.

Sample elapsed time, cgroup memory.current, lifetime memory.peak,
anon/file and available memory.stat fields, cgroup events and
descendant JVM and Poly/ML RSS periodically and across transitions.
The inherited lifetime peak and trial sampled peak are distinct.
Keep exact per-stage theory build traces. Stop at the first new OOM,
time limit, incompatible dependency or other unresolved result.

## Evidence and refusal

Operational completion requires the actual session verdicts. The
original strict witness and its prior zero-oracle refusal stay
intact. Only after successful CRefine, and within the remaining
budget, inspect the four named unchanged-scope theorem objects using
the separate reporting witness. Keep propositions, distinct
retained oracle records and names, skip status, retained initialization
nodes and declared axioms separate. Do not infer invocation counts
from detail-zero oracle records. Report any remaining trust,
theorem, timing or resource uncertainty. Static source and graph
equivalence do not establish checked theorem equivalence or satisfy
c3. Publish only scoped receipts and digests on this research
branch.
