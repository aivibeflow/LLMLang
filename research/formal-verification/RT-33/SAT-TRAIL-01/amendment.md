# SAT-TRAIL-01 scope discrimination amendment

The first roster produced zero discarded assumption lemmas. The first
control harness also indexed a conflict in the empty formula. Use cold mask
192's fourth event for the false lemma and jump mutations. Keep the protocol
unchanged for the first 264 bases and rerun both seeds in full.

Append a four-variable base [[-1,2,3],[-1,2,-3],[1,-2,3],[1,-2,-3]].
Run the same ten queries, then assume +1, assume -1 and query base.
The opposite assumptions force opposite values of variable 2. Require
a nonempty temporary lemma discarded on discharge, and require fresh
agreement on both opposite assumptions. Also require actual frame-local
learning discarded at pop, and refusal of a stale lemma injected after pop.
Use the amendment commit as the request pin for the combined replay.
No changes to other controls, budgets or decision rule.

## Pop control extension

The first amendment exercised discharge but the negative outer frame
still had zero new clauses to discard. On the same last base append a
push of +1, query, pop, assume -1 and query, then query base. Inject
the stale [2] at the first query after that pop as an additional refusal
control. Keep all previous gates, repeat all cases under both seeds,
and pin this extension instead.
