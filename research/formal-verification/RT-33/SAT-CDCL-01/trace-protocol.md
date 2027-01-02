# SAT-CDCL-01 further trace and optimization checks

Keep protocol.md fixed. Strengthen c2 with a theorem over all logged
conflicts, including the budgeted path. Require original-database clause
entailment, contradiction of the full decision trail and retention of an
asserting prefix on each non-restart jump. Mutate the event's learned
clause to empty, require proof rejection. Independently reconstruct model,
conflict, clause, prefix and assertion checks on all signed controls in
protocol.md and reject omitted, duplicated, reordered, wrong-subject and
wrong-verdict observations. Repeat all original checks.

Add a two-watch transition refinement over finite residual clauses.
Require proof for arbitrary valuations and assignments that two remaining
distinct literals rule out propagation and conflict, and that a watched
literal loss can be repaired or correctly reported as unit, satisfied
or conflict. Check moving a watch, retaining both under a change elsewhere,
unit, satisfied and conflict. This concerns local transitions. Keep any
unverified end-to-end optimization and cost gates open.
